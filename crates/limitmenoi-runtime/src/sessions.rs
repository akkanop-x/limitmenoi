//! Session recording off the async executor.
//!
//! A dedicated writer thread owns the database connection and the core
//! [`SessionManager`] (OQ-02). The service hands it one [`ItemRecord`] per
//! item over a channel and never waits for it, so optimization does not
//! depend on storage. The thread opens the database, recovers sessions
//! (purging expired ones) and then records items until the
//! [`SessionRecorder`] is dropped.
//!
//! Fail-open: when there is no data directory, or the database cannot be
//! opened, session state is kept in memory and a warning is logged.

use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use limitmenoi_core::config::Config;
use limitmenoi_core::session::{ItemRecord, SessionManager, SessionStore, Timestamp};
use limitmenoi_storage::database::{DATABASE_FILE, Database};

/// The database path for `config`: `storage.data_dir`, else
/// `default_data_dir`, joined with `limitmenoi.db`. `None` when neither is
/// known.
pub fn database_path(config: &Config, default_data_dir: Option<PathBuf>) -> Option<PathBuf> {
    config
        .storage
        .data_dir
        .clone()
        .or(default_data_dir)
        .map(|dir| dir.join(DATABASE_FILE))
}

/// Owns the writer thread. [`SessionRecorder::stop`] (or dropping it) stops
/// the thread after the records already queued are written, and **blocks**
/// until then: call it outside async code, or through `spawn_blocking`.
pub struct SessionRecorder {
    sink: SessionSink,
    worker: Option<JoinHandle<()>>,
}

/// Sends item records to the writer thread. Cheap to clone; never blocks.
#[derive(Clone)]
pub struct SessionSink(mpsc::Sender<Message>);

/// What the writer thread receives.
enum Message {
    Record(ItemRecord),
    /// Stop after the records queued before this message.
    Stop,
}

impl SessionRecorder {
    /// Starts the writer thread for the database at `database` (memory only
    /// when `None`), keeping sessions for `retention` after their last
    /// activity.
    ///
    /// The channel is unbounded: a bound is a resource limit, which waits for
    /// measured values (OQ-14).
    pub fn start(database: Option<PathBuf>, retention: Duration) -> Self {
        let (sender, receiver) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("limitmenoi-sessions".to_string())
            .spawn(move || run(database, retention, &receiver));
        let worker = match worker {
            Ok(handle) => Some(handle),
            Err(error) => {
                tracing::warn!(%error, "cannot start the session writer; sessions are not recorded");
                None
            }
        };
        Self {
            sink: SessionSink(sender),
            worker,
        }
    }

    /// A handle the service uses to record items.
    pub fn sink(&self) -> SessionSink {
        self.sink.clone()
    }

    /// Writes the records already queued, then stops the writer thread.
    /// Blocks until it has; records sent afterwards are dropped. The same as
    /// dropping the recorder, but explicit.
    pub fn stop(self) {
        drop(self);
    }
}

impl Drop for SessionRecorder {
    fn drop(&mut self) {
        // An explicit stop message, because sinks held elsewhere (the
        // service) keep the channel open.
        let _ = self.sink.0.send(Message::Stop);
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                tracing::warn!("the session writer stopped unexpectedly");
            }
        }
    }
}

impl SessionSink {
    /// Queues one record. If the writer has stopped, the record is dropped:
    /// recording never affects optimization.
    pub fn record(&self, item: ItemRecord) {
        if self.0.send(Message::Record(item)).is_err() {
            tracing::debug!("session writer stopped; item record dropped");
        }
    }
}

/// The writer thread: open, recover, then record until told to stop (or
/// every sender is gone).
fn run(database: Option<PathBuf>, retention: Duration, receiver: &mpsc::Receiver<Message>) {
    let store = open_store(database);
    let mut sessions = SessionManager::new(store, retention);
    let recovered = sessions.recover(Timestamp::now());
    tracing::info!(
        recovered,
        persistent = sessions.is_persistent(),
        "session manager ready"
    );
    for message in receiver {
        match message {
            Message::Record(item) => sessions.record(&item),
            Message::Stop => break,
        }
    }
}

fn open_store(database: Option<PathBuf>) -> Option<Box<dyn SessionStore>> {
    let Some(path) = database else {
        tracing::warn!("no data directory (set storage.data_dir); session state is kept in memory");
        return None;
    };
    match Database::open(&path) {
        Ok(db) => Some(Box::new(db)),
        Err(error) => {
            tracing::warn!(%error, "session storage unavailable; session state is kept in memory");
            None
        }
    }
}

#[cfg(test)]
mod tests;
