//! Service lifecycle (core.md → Service Lifecycle) and the async boundary
//! around the synchronous pipeline (OQ-04): timeout, panic isolation and the
//! input-size limit, all failing open.
//!
//! States: `Starting → Ready ⇄ Reloading`, then `Draining → Stopped` on
//! shutdown. A startup failure (invalid configuration) never produces a
//! `Service`; the caller reports it and exits.

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use limitmenoi_core::config::{Config, ConfigError};
use limitmenoi_core::{
    ContentItem, CoreEvent, EventSink, ItemId, OptimizationResult, PassThroughReason,
    StagedPipeline,
};

/// Lifecycle state of a [`Service`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    /// Building the first pipeline.
    Starting,
    /// Accepting items.
    Ready,
    /// Applying a new configuration; items keep using the previous one.
    Reloading,
    /// Shutdown requested: new items pass through, in-flight items finish.
    Draining,
    /// All in-flight items finished; every new item passes through.
    Stopped,
}

/// Why a reload was not applied. The previous configuration stays active.
#[derive(Debug)]
pub enum ReloadError {
    /// The new configuration is invalid.
    Invalid(ConfigError),
    /// The service is not `Ready` (for example, it is draining).
    NotReady(ServiceState),
}

impl fmt::Display for ReloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(e) => write!(f, "invalid configuration, keeping the previous one: {e}"),
            Self::NotReady(state) => write!(f, "cannot reload while {state:?}"),
        }
    }
}

impl std::error::Error for ReloadError {}

/// Builds the pipeline for a configuration. Receives the event sink the
/// pipeline must publish to.
pub type PipelineBuilder = dyn Fn(&Config, Box<dyn EventSink>) -> StagedPipeline + Send + Sync;

/// An [`EventSink`] that logs events at debug level (identifiers only).
#[derive(Debug, Default, Clone, Copy)]
pub struct LogEvents;

impl EventSink for LogEvents {
    fn emit(&self, event: CoreEvent) {
        tracing::debug!(event = ?event, "core event");
    }
}

/// The sink each pipeline publishes to. Forwards to the service's sink,
/// except the late outcome of an item the service already reported as
/// timed out: a pipeline abandoned on its blocking thread may still finish
/// and emit `ItemOptimized`, which would contradict the `Timeout` the agent
/// actually got.
struct PipelineSink {
    events: Arc<dyn EventSink>,
    abandoned: Arc<Mutex<HashSet<ItemId>>>,
}

impl EventSink for PipelineSink {
    fn emit(&self, event: CoreEvent) {
        let outcome_of = match &event {
            CoreEvent::ItemOptimized { item } | CoreEvent::ItemPassedThrough { item, .. } => {
                Some(item)
            }
            _ => None,
        };
        if let Some(item) = outcome_of {
            let was_abandoned = self
                .abandoned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(item);
            if was_abandoned {
                return;
            }
        }
        self.events.emit(event);
    }
}

/// The configuration and pipeline currently in use.
struct Active {
    config: Config,
    pipeline: Arc<StagedPipeline>,
}

struct Inner {
    state: Mutex<ServiceState>,
    active: RwLock<Arc<Active>>,
    build: Box<PipelineBuilder>,
    events: Arc<dyn EventSink>,
    /// Held for reading by every in-flight item; shutdown takes it for
    /// writing, so it waits until they have all finished.
    in_flight: tokio::sync::RwLock<()>,
    /// Items that timed out while their pipeline kept running.
    abandoned: Arc<Mutex<HashSet<ItemId>>>,
}

/// The running LimitMeNoi service. Cheap to clone.
#[derive(Clone)]
pub struct Service {
    inner: Arc<Inner>,
}

impl Service {
    /// Starts the service with an already validated `config`
    /// (`Config::from_layers` validates). Returns in `Ready`.
    pub fn start(
        config: Config,
        build: impl Fn(&Config, Box<dyn EventSink>) -> StagedPipeline + Send + Sync + 'static,
        events: Arc<dyn EventSink>,
    ) -> Self {
        let abandoned = Arc::new(Mutex::new(HashSet::new()));
        let sink = PipelineSink {
            events: Arc::clone(&events),
            abandoned: Arc::clone(&abandoned),
        };
        let pipeline = build(&config, Box::new(sink));
        let service = Self {
            inner: Arc::new(Inner {
                state: Mutex::new(ServiceState::Starting),
                active: RwLock::new(Arc::new(Active {
                    config,
                    pipeline: Arc::new(pipeline),
                })),
                build: Box::new(build),
                events,
                in_flight: tokio::sync::RwLock::new(()),
                abandoned,
            }),
        };
        service.set_state(ServiceState::Ready);
        tracing::info!("service ready");
        service
    }

    /// The current lifecycle state.
    pub fn state(&self) -> ServiceState {
        *self
            .inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A copy of the configuration currently in use.
    pub fn config(&self) -> Config {
        self.active().config.clone()
    }

    /// Applies a new configuration (`Ready → Reloading → Ready`). An invalid
    /// configuration is logged and the previous one stays active. The log
    /// level and format are fixed at startup and are not changed by reload.
    pub fn reload(&self, next: Result<Config, ConfigError>) -> Result<(), ReloadError> {
        {
            let mut state = self
                .inner
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if *state != ServiceState::Ready {
                return Err(ReloadError::NotReady(*state));
            }
            *state = ServiceState::Reloading;
        }
        // Restores Ready even if the pipeline builder panics.
        let _restore = RestoreReady(self);
        match next {
            Ok(config) => {
                let events = Box::new(PipelineSink {
                    events: Arc::clone(&self.inner.events),
                    abandoned: Arc::clone(&self.inner.abandoned),
                });
                let pipeline = Arc::new((self.inner.build)(&config, events));
                *self
                    .inner
                    .active
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) =
                    Arc::new(Active { config, pipeline });
                tracing::info!("configuration reloaded");
                Ok(())
            }
            Err(error) => {
                tracing::error!(%error, "invalid configuration; keeping the previous one");
                Err(ReloadError::Invalid(error))
            }
        }
    }

    /// Optimizes one item. Never fails: on timeout, panic, oversize input or
    /// shutdown, the original content is returned unchanged.
    ///
    /// On timeout the pipeline keeps running on its blocking thread until it
    /// finishes; its result is discarded.
    pub async fn optimize(&self, item: ContentItem) -> OptimizationResult {
        // Taken before the state check: shutdown waits for this guard, and a
        // reader queued behind a pending shutdown sees Draining/Stopped.
        let _in_flight = self.inner.in_flight.read().await;
        if matches!(self.state(), ServiceState::Draining | ServiceState::Stopped) {
            return self.pass_through(item, PassThroughReason::ShuttingDown);
        }
        let active = self.active();
        let too_large = active
            .config
            .security
            .max_input_bytes
            .is_some_and(|max| item.body.len() as u64 > max);
        if too_large {
            return self.pass_through(item, PassThroughReason::InputTooLarge);
        }
        self.run_pipeline(&active, item).await
    }

    /// Runs the pipeline off the async runtime with the configured timeout,
    /// turning a panic or timeout into a pass-through.
    async fn run_pipeline(&self, active: &Active, item: ContentItem) -> OptimizationResult {
        let fallback = item.clone();
        let pipeline = Arc::clone(&active.pipeline);
        let task = tokio::task::spawn_blocking(move || pipeline.optimize(item));
        let joined = match active.config.service.optimization_timeout {
            Some(limit) => match tokio::time::timeout(limit.as_duration(), task).await {
                Ok(joined) => joined,
                Err(_elapsed) => {
                    self.inner
                        .abandoned
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(fallback.id.clone());
                    return self.pass_through(fallback, PassThroughReason::Timeout);
                }
            },
            None => task.await,
        };
        match joined {
            Ok(result) => result,
            // The stage that panicked is unknown at this boundary.
            Err(_panic) => {
                self.pass_through(fallback, PassThroughReason::StageError { stage: None })
            }
        }
    }

    /// Logs and records a pass-through and returns the original content.
    fn pass_through(&self, item: ContentItem, reason: PassThroughReason) -> OptimizationResult {
        tracing::warn!(
            item_id = %item.id,
            session_id = %item.session_id,
            reason = ?reason,
            "passing original content through"
        );
        self.inner.events.emit(CoreEvent::ItemPassedThrough {
            item: item.id,
            reason: reason.clone(),
        });
        OptimizationResult::pass_through(item.body, reason)
    }

    /// `Draining → Stopped`: new items pass through, and this returns once
    /// every in-flight item has finished (each bounded by
    /// `service.optimization_timeout` when it is set).
    pub async fn shutdown(&self) {
        {
            let mut state = self
                .inner
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if *state == ServiceState::Stopped {
                return;
            }
            *state = ServiceState::Draining;
        }
        tracing::info!("draining in-flight items");
        let _all = self.inner.in_flight.write().await;
        self.set_state(ServiceState::Stopped);
        tracing::info!("service stopped");
    }

    fn active(&self) -> Arc<Active> {
        Arc::clone(
            &self
                .inner
                .active
                .read()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    fn set_state(&self, state: ServiceState) {
        *self
            .inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = state;
    }
}

/// Sets the state back to `Ready` when a reload ends, unless shutdown
/// started meanwhile (never overwrite `Draining`).
struct RestoreReady<'a>(&'a Service);

impl Drop for RestoreReady<'_> {
    fn drop(&mut self) {
        let mut state = self
            .0
            .inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *state == ServiceState::Reloading {
            *state = ServiceState::Ready;
        }
    }
}

#[cfg(test)]
mod tests;
