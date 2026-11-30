// Copyright 2026 Internet2
// SPDX-License-Identifier: Apache-2.0

//! Instants and the one way the catalog writes them.
//!
//! Every instant is a [`Timestamp`], always UTC, and every span between two is a
//! [`SignedDuration`]: the catalog never needs a calendar time zone, so `jiff` is
//! built without its time zone database. Times written into the snapshot and caches
//! use [`rfc3339_secs`], `2026-11-30T12:34:56Z`, which is the format chrono wrote
//! before (`SecondsFormat::Secs` with `Z`), so caches written by older versions
//! still compare and sort the same.

pub use jiff::civil::Date;
pub use jiff::{SignedDuration, Timestamp};

/// `2026-11-30T12:34:56Z`: RFC 3339 in UTC, whole seconds. A fraction of a second
/// is dropped, not rounded, so a time never moves into the next second.
pub fn rfc3339_secs(t: Timestamp) -> String {
    t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// An RFC 3339 instant with any offset (`Z`, `+00:00`, `-05:00`), as UTC.
pub fn parse_rfc3339(s: &str) -> Result<Timestamp, jiff::Error> {
    s.parse()
}

/// Today's date in UTC.
pub fn today() -> Date {
    jiff::tz::Offset::UTC.to_datetime(Timestamp::now()).date()
}

/// `n` days of 24 hours.
pub const fn days(n: i64) -> SignedDuration {
    SignedDuration::from_hours(n * 24)
}

/// `n` hours.
pub const fn hours(n: i64) -> SignedDuration {
    SignedDuration::from_hours(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_whole_seconds_in_utc_and_truncates_the_fraction() {
        let t: Timestamp = "2026-11-30T12:34:56.999999999Z".parse().unwrap();
        assert_eq!(rfc3339_secs(t), "2026-11-30T12:34:56Z");
        let t: Timestamp = "2026-11-30T07:34:56-05:00".parse().unwrap();
        assert_eq!(rfc3339_secs(t), "2026-11-30T12:34:56Z");
    }

    /// What chrono wrote for `DateTime<Utc>` fields (nanoseconds, `Z`) and for
    /// `to_rfc3339_opts(Secs, true)` must still read, or caches would reset.
    #[test]
    fn reads_what_chrono_wrote() {
        for (s, secs) in [
            ("2026-11-30T12:34:56Z", "2026-11-30T12:34:56Z"),
            ("2026-11-30T12:34:56.123456789Z", "2026-11-30T12:34:56Z"),
            ("2026-11-30T12:34:56.123Z", "2026-11-30T12:34:56Z"),
            ("2026-11-30T12:34:56+00:00", "2026-11-30T12:34:56Z"),
        ] {
            assert_eq!(rfc3339_secs(parse_rfc3339(s).unwrap()), secs, "{s}");
        }
        let cached: Timestamp =
            serde_json::from_str(r#""2026-11-30T12:34:56.123456789Z""#).unwrap();
        assert_eq!(
            cached,
            parse_rfc3339("2026-11-30T12:34:56.123456789Z").unwrap()
        );
    }

    #[test]
    fn rejects_a_time_without_an_offset() {
        assert!(parse_rfc3339("2026-11-30T12:34:56").is_err());
        assert!(parse_rfc3339("not a time").is_err());
    }

    #[test]
    fn days_are_24_hours() {
        assert_eq!(days(2), SignedDuration::from_hours(48));
        assert_eq!(hours(3), SignedDuration::from_secs(3 * 3600));
    }
}
