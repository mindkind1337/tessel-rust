use chrono::{
    DateTime, Datelike, Days, Duration, Local, NaiveDate, NaiveTime, Offset, TimeZone, Utc,
};
use regex::Regex;
use std::sync::LazyLock;

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

fn clock(s: &str) -> Option<NaiveTime> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(\d{1,2})(?::(\d{2}))?\s*(?:([ap])\.?\s?m\.?)?$").unwrap()
    });
    let m = RE.captures(s.trim())?;
    let mut hour = m[1].parse::<u32>().ok()?;
    if let Some(ap) = m.get(3) {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12
            + if ap.as_str().eq_ignore_ascii_case("p") {
                12
            } else {
                0
            };
    } else if m.get(2).is_none() {
        return None;
    }
    NaiveTime::from_hms_opt(
        hour,
        m.get(2).map_or(Some(0), |v| v.as_str().parse().ok())?,
        0,
    )
}

fn duration(s: &str) -> Option<Duration> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(\d+)\s*(days?|d|hours?|hrs?|h|minutes?|mins?|m|seconds?|secs?|s)\b\s*,?\s*(?:and\s+)?").unwrap()
    });
    let mut rest = s.strip_prefix("in ").unwrap_or(s);
    let mut total = 0i64;
    for _ in 0..6 {
        let m = RE.captures(rest)?;
        let unit = match m[2].as_bytes()[0].to_ascii_lowercase() {
            b'd' => 86400,
            b'h' => 3600,
            b'm' => 60,
            _ => 1,
        };
        total = total.checked_add(m[1].parse::<i64>().ok()?.checked_mul(unit)?)?;
        rest = &rest[m.get(0)?.end()..];
        if rest.is_empty() {
            return Duration::try_seconds(total);
        }
    }
    None
}

fn wall_time<T: TimeZone>(
    s: &str,
    now: DateTime<Utc>,
    zone: T,
    named: bool,
) -> Option<DateTime<Utc>> {
    static DATED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:on\s+)?([a-z]{3,9})\.?\s+(\d{1,2})(?:(?:,|\s+at)?\s+(.+))?$").unwrap()
    });
    let today = now.with_timezone(&zone).date_naive();
    let moment = |date: NaiveDate, time: NaiveTime| {
        let wall = date.and_time(time);
        if !named && let Some(local) = zone.from_local_datetime(&wall).earliest() {
            return Some(local.to_utc());
        }
        let offset = |t: DateTime<Utc>| {
            Duration::seconds(i64::from(
                zone.offset_from_utc_datetime(&t.naive_utc())
                    .fix()
                    .local_minus_utc(),
            ))
        };
        let guess = wall.and_utc();
        if !named {
            // A missing local hour is advanced across the daylight-saving gap.
            return guess.checked_sub_signed(offset(guess.checked_sub_signed(Duration::days(1))?));
        }
        let first = guess.checked_sub_signed(offset(guess))?;
        guess.checked_sub_signed(offset(first))
    };
    if let Some(m) = DATED.captures(s) {
        let abbreviation = m[1].get(..3)?;
        let month = MONTHS
            .iter()
            .position(|mo| mo.eq_ignore_ascii_case(abbreviation))? as u32
            + 1;
        let day: u32 = m[2].parse().ok()?;
        if !(1..=31).contains(&day) {
            return None;
        }
        let time = m
            .get(3)
            .map_or(Some(NaiveTime::MIN), |v| clock(v.as_str()))?;
        let at_year = |year| {
            moment(
                NaiveDate::from_ymd_opt(year, month, 1)?
                    .checked_add_days(Days::new(u64::from(day - 1)))?,
                time,
            )
        };
        let at = at_year(today.year())?;
        if at < now - Duration::days(2) {
            at_year(today.year() + 1)
        } else {
            Some(at)
        }
    } else {
        let time = clock(s.strip_prefix("at ").unwrap_or(s))?;
        let at = moment(today, time)?;
        if at < now - Duration::minutes(1) {
            moment(today.succ_opt()?, time)
        } else {
            Some(at)
        }
    }
}

/// Compute an absolute deadline once when the terminal first reports a reset.
pub(super) fn deadline(
    s: &str,
    zone: Option<chrono_tz::Tz>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    if s.is_empty() || s.len() > 160 {
        return None;
    }
    let at = if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        dt.to_utc()
    } else if let Some(delta) = duration(s) {
        now.checked_add_signed(delta)?
    } else if let Some(tz) = zone {
        wall_time(s, now, tz, true)?
    } else {
        wall_time(s, now, Local, false)?
    };
    ((now - Duration::days(2)..=now + Duration::days(40)).contains(&at)).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(serde::Deserialize)]
    struct Case {
        label: String,
        now: String,
        zone: String,
        expected: Option<i64>,
    }

    #[test]
    fn terminal_reset_matches_vue_clock_cases() {
        let cases: Vec<Case> = serde_json::from_str(include_str!(
            "../tests/fixtures/terminal_reset_reference.json"
        ))
        .unwrap();
        for c in cases {
            let observed = deadline(
                &c.label,
                Some(c.zone.parse().unwrap()),
                c.now.parse().unwrap(),
            );
            assert_eq!(
                observed.map(|d| d.timestamp_millis()),
                c.expected,
                "{} {} {}",
                c.now,
                c.zone,
                c.label
            );
        }
    }
}
