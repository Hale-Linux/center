//! Days and times the way people say them, in the time zone of this computer.

use hale_ui::{Words, lang, t};

const DAY: i64 = 86_400;

/// A point in time, taken apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    /// The year, with the century.
    pub year: i64,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// 0 to 60.
    pub second: u8,
    /// 0 is Sunday.
    pub weekday: u8,
}

impl Moment {
    /// Takes milliseconds since 1970 apart. A number that is no date at all becomes 1970.
    pub fn of(ms: i64) -> Self {
        split(ms.div_euclid(1000)).or_else(|| split(0)).unwrap_or(Moment {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            weekday: 4,
        })
    }

    /// Counts the days since 1970, for comparing two days.
    fn number(&self) -> i64 {
        days(self.year, self.month, self.day)
    }

    /// `2026-12-24 23.47`: sorts by itself and can be the name of a file.
    pub fn file_name(&self) -> String {
        format!("{:04}-{:02}-{:02} {:02}.{:02}", self.year, self.month, self.day, self.hour, self.minute)
    }
}

#[allow(unsafe_code)]
fn split(seconds: i64) -> Option<Moment> {
    // SAFETY: `tm` is plain numbers and a pointer that may be null, so zeros are a valid value.
    // Both arguments point to live values for the whole call, and the result is only read when the
    // C library says that it filled it.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&seconds, &mut tm).is_null() {
            return None;
        }
        tm
    };
    Some(Moment {
        year: i64::from(tm.tm_year) + 1900,
        month: tm.tm_mon as u8 + 1,
        day: tm.tm_mday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
        weekday: tm.tm_wday as u8,
    })
}

/// Days from 1970 to a date, after Howard Hinnant's `days_from_civil`.
fn days(year: i64, month: u8, day: u8) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((i64::from(month) + 9) % 12) + 2) / 5 + i64::from(day) - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Reads a time such as `2026-12-23T18:04:11.25Z` or `2026-12-23T21:04:11+03:00`, in milliseconds
/// since 1970.
pub fn parse(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| {
        let part = text.get(from..to)?;
        part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse::<i64>().ok())?
    };
    let sign = |at: usize| text.as_bytes().get(at).copied();
    if (sign(4), sign(7), sign(13), sign(16)) != (Some(b'-'), Some(b'-'), Some(b':'), Some(b':')) {
        return None;
    }
    if !matches!(sign(10)?, b'T' | b't' | b' ') {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let rest = text.get(19..)?;
    let zone = rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let east = match zone.as_bytes() {
        [b'Z' | b'z'] => 0,
        [way @ (b'+' | b'-'), h1, h2, b':', m1, m2] if [h1, h2, m1, m2].iter().all(|b| b.is_ascii_digit()) => {
            let two = |a: &u8, b: &u8| i64::from(a - b'0') * 10 + i64::from(b - b'0');
            let seconds = two(h1, h2) * 3600 + two(m1, m2) * 60;
            if *way == b'-' { -seconds } else { seconds }
        }
        _ => return None,
    };
    let seconds = days(year, month as u8, day as u8) * DAY + hour * 3600 + minute * 60 + second - east;
    Some(seconds * 1000)
}

const MONTHS: [(&str, &str); 12] = [
    ("Ocak", "January"),
    ("Şubat", "February"),
    ("Mart", "March"),
    ("Nisan", "April"),
    ("Mayıs", "May"),
    ("Haziran", "June"),
    ("Temmuz", "July"),
    ("Ağustos", "August"),
    ("Eylül", "September"),
    ("Ekim", "October"),
    ("Kasım", "November"),
    ("Aralık", "December"),
];

/// The time of day: `23:47`.
pub fn clock(ms: i64) -> Words {
    let m = Moment::of(ms);
    lang::clock(m.hour, m.minute)
}

/// The time of day in a log: `23:47:02.123`.
pub fn exact(ms: i64) -> String {
    let m = Moment::of(ms);
    format!("{:02}:{:02}:{:02}.{:03}", m.hour, m.minute, m.second, ms.rem_euclid(1000))
}

/// A date with its year: `24 Aralık 2026`.
pub fn date(ms: i64) -> Words {
    let m = Moment::of(ms);
    let month = MONTHS[usize::from(m.month.clamp(1, 12)) - 1];
    t(format!("{} {} {}", m.day, month.0, m.year), format!("{} {} {}", m.day, month.1, m.year))
}

/// The name of a day: today, yesterday, `22 Aralık Salı`, or `22 Aralık 2025` in another year.
pub fn day(ms: i64, now: i64) -> Words {
    let (m, n) = (Moment::of(ms), Moment::of(now));
    match n.number() - m.number() {
        0 => t("Bugün", "Today"),
        1 => t("Dün", "Yesterday"),
        _ if m.year == n.year => lang::date(m.day, m.month, m.weekday),
        _ => date(ms),
    }
}

/// Whether two times are on the same day.
pub fn same_day(a: i64, b: i64) -> bool {
    Moment::of(a).number() == Moment::of(b).number()
}

/// A day with its time: `Dün 21:04`.
pub fn when(ms: i64, now: i64) -> Words {
    let (d, c) = (day(ms, now), clock(ms));
    t(format!("{} {}", d.tr, c.tr), format!("{} {}", d.en, c.en))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_in_every_usual_spelling() {
        let noon = 1_766_534_400_000; // 2025-12-24T00:00:00Z
        assert_eq!(parse("2025-12-24T00:00:00Z"), Some(noon));
        assert_eq!(parse("2025-12-24T03:00:00+03:00"), Some(noon));
        assert_eq!(parse("2025-12-23T19:30:00.123456789-04:30"), Some(noon));
        assert_eq!(parse("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
        for bad in
            ["", "yesterday", "2025-13-01T00:00:00Z", "2025-12-24", "2025-12-24T00:00:00", "2025-12-24T0ı:00:00Z"]
        {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn days_are_counted_across_months_and_years() {
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(days(2000, 3, 1), 11_017);
        assert_eq!(days(2027, 1, 1) - days(2026, 12, 31), 1);
    }

    #[test]
    fn a_day_is_named_the_way_people_say_it() {
        // Noon here, whatever the time zone of the machine that runs this.
        let now = {
            let some = 1_798_102_800_000;
            some - i64::from(Moment::of(some).hour) * 3_600_000 + 12 * 3_600_000
        };
        let ago = |days: i64| now - days * DAY * 1000;
        assert_eq!(day(ago(0), now), t("Bugün", "Today"));
        assert_eq!(day(ago(1), now), t("Dün", "Yesterday"));
        assert!(day(ago(3), now).tr.contains("Aralık "), "{:?}", day(ago(3), now));
        assert!(day(ago(400), now).tr.ends_with("2025"), "{:?}", day(ago(400), now));
        assert!(when(ago(1), now).en.starts_with("Yesterday 1"));
        assert!(same_day(now, now + 60_000) && !same_day(now, ago(1)));
    }

    #[test]
    fn a_time_can_be_the_name_of_a_file() {
        let m = Moment { year: 2026, month: 1, day: 2, hour: 3, minute: 4, second: 5, weekday: 5 };
        assert_eq!(m.file_name(), "2026-01-02 03.04");
        assert!(Moment::of(i64::MAX).year >= 1970);
    }
}
