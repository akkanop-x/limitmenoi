//! Duration strings such as `"7d"` or `"30s"`.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use serde::{Deserialize, Deserializer, de};

/// A duration written in configuration as an integer with an explicit unit.
///
/// Units: `ms` (milliseconds), `s` (seconds), `h` (hours), `d` (days).
/// Minutes and months are deliberately not accepted: `m` is ambiguous between
/// the two, so a value such as `"1m"` is rejected rather than guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ConfigDuration(Duration);

impl ConfigDuration {
    /// A duration of `days` days. Takes `u32` so the conversion to seconds
    /// cannot overflow.
    pub const fn from_days(days: u32) -> Self {
        Self(Duration::from_secs(days as u64 * 24 * 60 * 60))
    }

    /// The duration as a [`Duration`].
    pub const fn as_duration(self) -> Duration {
        self.0
    }

    /// Whether the duration is zero.
    pub const fn is_zero(self) -> bool {
        self.0.is_zero()
    }
}

/// Why a duration string was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationParseError(String);

impl fmt::Display for DurationParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DurationParseError {}

impl FromStr for ConfigDuration {
    type Err = DurationParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || {
            DurationParseError(format!(
                "invalid duration {s:?}: expected an integer followed by one of \
                 the units ms, s, h, d (for example \"7d\")"
            ))
        };
        let split = s.find(|c: char| !c.is_ascii_digit()).ok_or_else(err)?;
        let (number, unit) = s.split_at(split);
        if number.is_empty() {
            return Err(err());
        }
        let n: u64 = number.parse().map_err(|_| err())?;
        let duration = match unit {
            "ms" => Some(Duration::from_millis(n)),
            "s" => Some(Duration::from_secs(n)),
            "h" => n.checked_mul(60 * 60).map(Duration::from_secs),
            "d" => n.checked_mul(24 * 60 * 60).map(Duration::from_secs),
            _ => return Err(err()),
        };
        duration.map(Self).ok_or_else(err)
    }
}

impl<'de> Deserialize<'de> for ConfigDuration {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Duration, DurationParseError> {
        s.parse::<ConfigDuration>().map(ConfigDuration::as_duration)
    }

    #[test]
    fn parses_every_supported_unit() {
        assert_eq!(parse("250ms").unwrap(), Duration::from_millis(250));
        assert_eq!(parse("30s").unwrap(), Duration::from_secs(30));
        assert_eq!(parse("2h").unwrap(), Duration::from_secs(2 * 3600));
        assert_eq!(parse("7d").unwrap(), Duration::from_secs(7 * 86_400));
        assert_eq!(ConfigDuration::from_days(30), "30d".parse().unwrap());
    }

    #[test]
    fn rejects_ambiguous_minute_or_month_unit() {
        assert!(parse("1m").is_err());
    }

    #[test]
    fn rejects_malformed_values() {
        for bad in ["", "d", "7", "7 d", "-1d", "1.5d", "7D", "7days", " 7d"] {
            assert!(parse(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn rejects_overflow() {
        assert!(parse("18446744073709551615d").is_err());
        assert!(parse("99999999999999999999s").is_err());
    }

    #[test]
    fn zero_is_parsed_and_reported() {
        assert!("0s".parse::<ConfigDuration>().unwrap().is_zero());
    }
}
