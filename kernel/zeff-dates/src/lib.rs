//! Engine kernel: the calendar, and the parsing and printing of dates and times (Language
//! Reference, section 3.8, "Time"; section 4.1, "Import").
//!
//! * The calendar is the proleptic Gregorian calendar, years 1 to 9999, with no leap seconds.
//! * A `Date` is a count of days since 1970-01-01 (Arrow's Date32); a `DateTime` is a count of
//!   microseconds since 1970-01-01 00:00:00 UTC (Arrow's Timestamp in microseconds).
//! * Text is read only when its form is unambiguous (ISO 8601) or when a format names the form;
//!   a format is never guessed.
//!
//! Everything here is integer arithmetic, so it gives the same answer on every target.

use std::fmt::Write;

const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SECOND;

/// Whether `year` is a leap year in the Gregorian calendar.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// The number of days in a month; `None` for a month outside 1 to 12.
pub fn days_in_month(year: i32, month: u32) -> Option<u32> {
    Some(match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => return None,
    })
}

/// Whether `year-month-day` is a day of the calendar (years 1 to 9999).
pub fn is_valid_date(year: i32, month: u32, day: u32) -> bool {
    (1..=9999).contains(&year) && day >= 1 && days_in_month(year, month).is_some_and(|n| day <= n)
}

/// The days since 1970-01-01 of a calendar day, or `None` if it is not a day of the calendar.
pub fn days_from_civil(year: i32, month: u32, day: u32) -> Option<i32> {
    if !is_valid_date(year, month, day) {
        return None;
    }
    // Howard Hinnant's algorithm, in integers.
    let y = i64::from(year) - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = u64::from(if month > 2 { month - 3 } else { month + 9 });
    let doy = (153 * mp + 2) / 5 + u64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    i32::try_from(era * 146_097 + doe as i64 - 719_468).ok()
}

/// The calendar day of a count of days since 1970-01-01, as (year, month, day). Defined for every
/// count that [`days_from_civil`] can produce; outside years 1 to 9999 the result follows the
/// same arithmetic but is not a day Zeff accepts.
pub fn civil_from_days(days: i32) -> (i32, u32, u32) {
    let z = i64::from(days) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year as i32, month, day)
}

/// The smallest and largest day counts of the calendar Zeff accepts: 0001-01-01 and 9999-12-31.
pub const MIN_DAYS: i32 = -719_162;
pub const MAX_DAYS: i32 = 2_932_896;

/// A wall-clock time to the microsecond.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Time {
    hour: u32,
    minute: u32,
    second: u32,
    micro: u32,
}

impl Time {
    fn micros_of_day(self) -> i64 {
        (i64::from(self.hour) * 3600 + i64::from(self.minute) * 60 + i64::from(self.second))
            * MICROS_PER_SECOND
            + i64::from(self.micro)
    }
}

fn is_valid_time(hour: u32, minute: u32, second: u32) -> bool {
    hour < 24 && minute < 60 && second < 60 // no leap seconds
}

/// The microseconds since 1970-01-01 00:00:00 UTC of a day and a time.
fn micros_from(days: i32, time: Time) -> i64 {
    i64::from(days) * MICROS_PER_DAY + time.micros_of_day()
}

/// The day of the week of a day, 1 (Monday) to 7 (Sunday), as ISO 8601 numbers them;
/// 1970-01-01 was a Thursday.
pub fn weekday_of(days: i32) -> u32 {
    (i64::from(days) + 3).rem_euclid(7) as u32 + 1
}

/// The quarter of a month, 1 to 4.
pub fn quarter_of(month: u32) -> u32 {
    (month - 1) / 3 + 1
}

/// The ISO 8601 week of a day: the week-numbering year and the week, 1 to 53. A week runs from
/// Monday to Sunday and belongs to the year that holds its Thursday, so the first days of
/// January may fall in the last week of the year before and the last days of December in week 1
/// of the year after.
pub fn iso_week(days: i32) -> (i32, u32) {
    let thursday = days - weekday_of(days) as i32 + 4;
    let (year, _, _) = civil_from_days(thursday);
    let first = days_from_civil(year, 1, 1).expect("the Thursday's year is in the calendar");
    (year, ((thursday - first) / 7) as u32 + 1)
}

/// The day `n` days after `days`, or `None` outside the calendar.
pub fn add_days(days: i32, n: i64) -> Option<i32> {
    let moved = i64::from(days).checked_add(n)?;
    (i64::from(MIN_DAYS)..=i64::from(MAX_DAYS))
        .contains(&moved)
        .then_some(moved as i32)
}

/// The day `n` months after `days`, clamped to the last day of the target month (31 January plus
/// one month is 28 or 29 February, as Stata and SQL do; Language Reference, section 3.8, "Month
/// arithmetic"), or `None` outside the calendar.
pub fn add_months(days: i32, n: i64) -> Option<i32> {
    let (year, month, day) = civil_from_days(days);
    let months = i64::from(year) * 12 + i64::from(month) - 1 + n;
    let year = i32::try_from(months.div_euclid(12)).ok()?;
    let month = months.rem_euclid(12) as u32 + 1;
    let last = days_in_month(year, month)?;
    days_from_civil(year, month, day.min(last))
}

/// Whole months from `start` to `end` under the clamping of `add_months`: the largest `m` such
/// that `add_months(start, m)` is at or before `end` when `end` is later, and the negative of
/// the largest `m` such that `add_months(start, -m)` is at or after `end` when it is earlier.
pub fn months_between(start: i32, end: i32) -> i64 {
    let (sy, sm, _) = civil_from_days(start);
    let (ey, em, _) = civil_from_days(end);
    let guess = (i64::from(ey) - i64::from(sy)) * 12 + i64::from(em) - i64::from(sm);
    if end >= start {
        let mut m = guess.max(0);
        while m > 0 && add_months(start, m).is_none_or(|d| d > end) {
            m -= 1;
        }
        m
    } else {
        let mut m = (-guess).max(0);
        while m > 0 && add_months(start, -m).is_none_or(|d| d < end) {
            m -= 1;
        }
        -m
    }
}

/// Whole days from one timestamp to another, truncated towards zero (Language Reference,
/// section 3.8, "Differences").
pub fn whole_days_between(start: i64, end: i64) -> i64 {
    (end - start) / MICROS_PER_DAY
}

/// A stretch of the calendar or of the clock that a date or a time can be moved back to the
/// start of: `start_of` in the language (open decision #96).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Hour,
    Day,
    /// From Monday, as `weekday_of` counts.
    Week,
    Month,
    Quarter,
    Year,
}

/// The first day of the period a day lies in: the day itself, the Monday of its week, the first
/// of its month, of its quarter or of its year. `Hour` has no meaning for a day and gives the
/// day. The calendar starts on a Monday, so no start falls before it.
pub fn start_of_day(days: i32, period: Period) -> i32 {
    let (year, month, _) = civil_from_days(days);
    let first = |month: u32| days_from_civil(year, month, 1).unwrap_or(days);
    match period {
        Period::Hour | Period::Day => days,
        Period::Week => days - (weekday_of(days) as i32 - 1),
        Period::Month => first(month),
        Period::Quarter => first((month - 1) / 3 * 3 + 1),
        Period::Year => first(1),
    }
}

/// The first instant of the period a timestamp lies in: the start of its hour, midnight of its
/// day, or midnight of the first day of its week, month, quarter or year.
pub fn start_of_micros(micros: i64, period: Period) -> i64 {
    let (day, within) = split_micros(micros);
    match period {
        Period::Hour => micros - within % (3_600 * MICROS_PER_SECOND),
        other => micros_of_days(start_of_day(day, other)),
    }
}

/// The hour (0 to 23), the minute and the whole second (0 to 59 each) of a timestamp's time of
/// day; a fraction of a second is dropped.
pub fn clock_of_micros(micros: i64) -> (u32, u32, u32) {
    let seconds = split_micros(micros).1 / MICROS_PER_SECOND;
    (
        (seconds / 3_600) as u32,
        (seconds / 60 % 60) as u32,
        (seconds % 60) as u32,
    )
}

/// Whether a timestamp lies in the calendar, years 1 to 9999.
fn in_the_calendar(micros: i64) -> bool {
    (micros_of_days(MIN_DAYS)..micros_of_days(MAX_DAYS) + MICROS_PER_DAY).contains(&micros)
}

/// What a number of Unix time counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpochUnit {
    Seconds,
    Milliseconds,
}

impl EpochUnit {
    fn micros(self) -> i64 {
        match self {
            EpochUnit::Seconds => MICROS_PER_SECOND,
            EpochUnit::Milliseconds => 1_000,
        }
    }
}

/// The timestamp a whole number of Unix time names: seconds or milliseconds since
/// 1970-01-01 00:00:00 UTC, negative before it; `None` outside the calendar.
pub fn micros_of_epoch(value: i64, unit: EpochUnit) -> Option<i64> {
    value
        .checked_mul(unit.micros())
        .filter(|m| in_the_calendar(*m))
}

/// The timestamp a number of Unix time with a fraction names, to the nearest microsecond, a
/// half away from zero; `None` for a number that is not finite or lies outside the calendar.
pub fn micros_of_epoch_float(value: f64, unit: EpochUnit) -> Option<i64> {
    if !value.is_finite() {
        return None;
    }
    let micros = (value * unit.micros() as f64).round();
    // Beyond the calendar's microseconds no conversion is made: the largest is under 2.6e17.
    if micros.abs() > 3.0e17 {
        return None;
    }
    Some(micros as i64).filter(|m| in_the_calendar(*m))
}

/// A unit of elapsed time with a fixed length: what a difference of two timestamps is counted
/// in when it is not counted in months or years, whose length depends on the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
}

impl FixedUnit {
    /// The length of the unit in microseconds.
    pub fn micros(self) -> i64 {
        match self {
            FixedUnit::Second => MICROS_PER_SECOND,
            FixedUnit::Minute => 60 * MICROS_PER_SECOND,
            FixedUnit::Hour => 3_600 * MICROS_PER_SECOND,
            FixedUnit::Day => MICROS_PER_DAY,
            FixedUnit::Week => 7 * MICROS_PER_DAY,
        }
    }
}

/// Whole units from one timestamp to another, truncated towards zero: 90 seconds is one minute
/// and 23 hours no day, in either direction (Language Reference, section 3.8, "Differences").
pub fn whole_units_between(start: i64, end: i64, unit: FixedUnit) -> i64 {
    (end - start) / unit.micros()
}

/// The timestamp `n` months after `micros`, the day clamped as `add_months` clamps it and the
/// time of day kept, or `None` outside the calendar.
pub fn add_months_to_micros(micros: i64, n: i64) -> Option<i64> {
    let (day, within) = split_micros(micros);
    Some(micros_of_days(add_months(day, n)?) + within)
}

/// Whole months from one timestamp to another under the clamping of `add_months`, the time of
/// day counted: the largest `m` such that `start` moved by `m` months is at or before `end`
/// when `end` is later, and the negative of the largest `m` such that `start` moved back by `m`
/// months is at or after `end` when it is earlier. A month less an hour is no month.
pub fn months_between_micros(start: i64, end: i64) -> i64 {
    let (start_day, start_within) = split_micros(start);
    let (end_day, end_within) = split_micros(end);
    let m = months_between(start_day, end_day);
    // The count by days is right unless the last month ends on the very day of `end` and the
    // time of day falls short of it.
    if m > 0 && add_months(start_day, m) == Some(end_day) && start_within > end_within {
        m - 1
    } else if m < 0 && add_months(start_day, m) == Some(end_day) && start_within < end_within {
        m + 1
    } else {
        m
    }
}

/// Whole years from one day to another: twelve whole months each, so 29 February to 28 February
/// of the next year is one year, as it is twelve months.
pub fn years_between(start: i32, end: i32) -> i64 {
    months_between(start, end) / 12
}

/// Whole years from one timestamp to another, the time of day counted as `months_between_micros`
/// counts it.
pub fn years_between_micros(start: i64, end: i64) -> i64 {
    months_between_micros(start, end) / 12
}

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// A month's English name, capitalised: `October`.
fn month_name(month: u32) -> String {
    let lower = MONTHS[(month - 1) as usize];
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// A day printed by a pattern in `strftime` notation (`format` of the `text` package): `%Y` the
/// four-digit year, `%y` its last two digits, `%m` the month as two digits, `%b` and `%B` its
/// English name as three letters or in full, `%d` the day as two digits, `%a` and `%A` the
/// weekday's English name as three letters or in full, `%j` the day of the year as three digits,
/// `%H`, `%M` and `%S` the time as two digits each (zero on a day), and `%%` a percent sign;
/// anything else is written as it stands. A directive the notation lacks is an error.
pub fn format_with(pattern: &str, days: i32, micros_of_day: i64) -> Result<String, FormatError> {
    if pattern.is_empty() {
        return Err(FormatError::Empty);
    }
    let (year, month, day) = civil_from_days(days);
    let seconds = micros_of_day / MICROS_PER_SECOND;
    let mut out = String::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let Some(d) = chars.next() else {
            return Err(FormatError::TrailingPercent);
        };
        match d {
            'Y' => write!(out, "{year:04}"),
            'y' => write!(out, "{:02}", year.rem_euclid(100)),
            'm' => write!(out, "{month:02}"),
            'b' => write!(out, "{}", &month_name(month)[..3]),
            'B' => write!(out, "{}", month_name(month)),
            'd' => write!(out, "{day:02}"),
            'a' => write!(out, "{}", &WEEKDAYS[(weekday_of(days) - 1) as usize][..3]),
            'A' => write!(out, "{}", WEEKDAYS[(weekday_of(days) - 1) as usize]),
            'j' => write!(
                out,
                "{:03}",
                days - days_from_civil(year, 1, 1).expect("the year is in the calendar") + 1
            ),
            'H' => write!(out, "{:02}", seconds / 3600),
            'M' => write!(out, "{:02}", (seconds / 60) % 60),
            'S' => write!(out, "{:02}", seconds % 60),
            '%' => write!(out, "%"),
            other => return Err(FormatError::UnknownDirective(format!("%{other}"))),
        }
        .expect("writing to a string");
    }
    Ok(out)
}

/// A day printed by a pattern; the time directives print zeros.
pub fn format_date_with(pattern: &str, days: i32) -> Result<String, FormatError> {
    format_with(pattern, days, 0)
}

/// A timestamp printed by a pattern.
pub fn format_datetime_with(pattern: &str, micros: i64) -> Result<String, FormatError> {
    let (days, within) = split_micros(micros);
    format_with(pattern, days, within)
}

/// The calendar day a timestamp falls on, as days since 1970-01-01 (`DateTime` to `Date` drops
/// the time, Language Reference section 3.7, "Conversions").
pub fn days_of_micros(micros: i64) -> i32 {
    split_micros(micros).0
}

/// Midnight at the start of a day, as microseconds since 1970-01-01 00:00:00 UTC (`Date` to
/// `DateTime`).
pub fn micros_of_days(days: i32) -> i64 {
    i64::from(days) * MICROS_PER_DAY
}

/// The day and the microseconds within it of a timestamp.
fn split_micros(micros: i64) -> (i32, i64) {
    let days = micros.div_euclid(MICROS_PER_DAY);
    (days as i32, micros.rem_euclid(MICROS_PER_DAY))
}

// ----- reading digits -----

/// The ASCII digits at the start of `text`, at most `max`; the value and how many were read.
fn digits(text: &str, max: usize) -> Option<(u32, usize)> {
    let bytes = text.as_bytes();
    let mut value: u32 = 0;
    let mut n = 0;
    while n < max && n < bytes.len() && bytes[n].is_ascii_digit() {
        value = value
            .checked_mul(10)?
            .checked_add(u32::from(bytes[n] - b'0'))?;
        n += 1;
    }
    (n > 0).then_some((value, n))
}

/// Exactly `n` ASCII digits.
fn fixed_digits(text: &str, n: usize) -> Option<u32> {
    let (value, read) = digits(text, n)?;
    (read == n).then_some(value)
}

// ----- ISO 8601 -----

/// `YYYY-MM-DD`, exactly, as days since 1970-01-01.
pub fn parse_iso_date(text: &str) -> Option<i32> {
    let (days, rest) = iso_date_prefix(text)?;
    rest.is_empty().then_some(days)
}

fn iso_date_prefix(text: &str) -> Option<(i32, &str)> {
    let year = fixed_digits(text, 4)?;
    let rest = text.get(4..)?.strip_prefix('-')?;
    let month = fixed_digits(rest, 2)?;
    let rest = rest.get(2..)?.strip_prefix('-')?;
    let day = fixed_digits(rest, 2)?;
    let rest = rest.get(2..)?;
    let days = days_from_civil(i32::try_from(year).ok()?, month, day)?;
    Some((days, rest))
}

/// A parsed ISO 8601 date and time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedDateTime {
    /// Microseconds since 1970-01-01 00:00:00 UTC.
    pub micros: i64,
    /// Whether the text carried `Z` or an offset, which was applied to reach UTC.
    pub had_offset: bool,
    /// Whether that offset was other than zero, so that the clock reads otherwise than the
    /// text wrote it (W0702). `Z`, `+00:00` and `-00:00` are UTC already and move nothing
    /// (open decision #459).
    pub moved: bool,
}

/// `HH:MM`, `HH:MM:SS` or `HH:MM:SS.ffffff` (one to nine fraction digits, kept to the
/// microsecond); the time and the rest of the text.
fn time_prefix(text: &str) -> Option<(Time, &str)> {
    let hour = fixed_digits(text, 2)?;
    let rest = text.get(2..)?.strip_prefix(':')?;
    let minute = fixed_digits(rest, 2)?;
    let mut rest = rest.get(2..)?;
    let mut second = 0;
    let mut micro = 0;
    if let Some(after) = rest.strip_prefix(':') {
        second = fixed_digits(after, 2)?;
        rest = after.get(2..)?;
        if let Some(fraction) = rest.strip_prefix('.') {
            let (value, read) = digits(fraction, 9)?;
            // Scale to six places: pad short fractions, truncate long ones.
            micro = if read <= 6 {
                value * 10u32.pow((6 - read) as u32)
            } else {
                value / 10u32.pow((read - 6) as u32)
            };
            rest = fraction.get(read..)?;
        }
    }
    is_valid_time(hour, minute, second).then_some((
        Time {
            hour,
            minute,
            second,
            micro,
        },
        rest,
    ))
}

/// `Z`, `+HH:MM`, `-HH:MM`, `+HHMM` or `+HH`: the offset in minutes east of UTC.
fn offset(text: &str) -> Option<i64> {
    if text == "Z" || text == "z" {
        return Some(0);
    }
    let sign = match text.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let rest = &text[1..];
    let hours = fixed_digits(rest, 2)?;
    let rest = &rest[2..];
    let minutes = if rest.is_empty() {
        0
    } else {
        let rest = rest.strip_prefix(':').unwrap_or(rest);
        let m = fixed_digits(rest, 2)?;
        if rest.len() != 2 {
            return None;
        }
        m
    };
    (hours < 24 && minutes < 60).then_some(sign * (i64::from(hours) * 60 + i64::from(minutes)))
}

/// ISO 8601 date and time: `YYYY-MM-DDTHH:MM[:SS[.f]]`, with `T` or a space between date and
/// time and an optional `Z` or offset, which is applied to give UTC.
pub fn parse_iso_datetime(text: &str) -> Option<ParsedDateTime> {
    let (days, rest) = iso_date_prefix(text)?;
    let rest = rest
        .strip_prefix('T')
        .or_else(|| rest.strip_prefix(' '))
        .or_else(|| rest.strip_prefix('t'))?;
    let (time, rest) = time_prefix(rest)?;
    let mut micros = micros_from(days, time);
    let had_offset = !rest.is_empty();
    let mut moved = false;
    if had_offset {
        let minutes_east = offset(rest)?;
        micros -= minutes_east * 60 * MICROS_PER_SECOND;
        moved = minutes_east != 0;
    }
    Some(ParsedDateTime {
        micros,
        had_offset,
        moved,
    })
}

// ----- printing -----

/// `YYYY-MM-DD`.
pub fn format_iso_date(days: i32) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYY-MM-DDTHH:MM:SS`, with `.ffffff` when the microseconds are not zero.
pub fn format_iso_datetime(micros: i64) -> String {
    let (days, within) = split_micros(micros);
    let seconds = within / MICROS_PER_SECOND;
    let micro = within % MICROS_PER_SECOND;
    let mut out = format_iso_date(days);
    let _ = write!(
        out,
        "T{:02}:{:02}:{:02}",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60
    );
    if micro != 0 {
        let _ = write!(out, ".{micro:06}");
    }
    out
}

// ----- formats -----

/// One piece of a format.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    /// `%Y`: a four-digit year.
    Year,
    /// `%y`: a two-digit year, 69–99 as 1969–1999 and 00–68 as 2000–2068.
    ShortYear,
    /// `%m`: the month as one or two digits.
    Month,
    /// `%b` or `%B`: the month by its English name or three-letter abbreviation, in any case.
    MonthName,
    /// `%d`: the day as one or two digits.
    Day,
    /// `%H`: the hour as one or two digits.
    Hour,
    /// `%M`: the minute as one or two digits.
    Minute,
    /// `%S`: the second as one or two digits, with an optional fraction `.f`.
    Second,
    /// A run of white space in the format matches a run of white space in the text.
    Space,
    /// Text that must appear as written.
    Literal(String),
}

/// Why a format cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    Empty,
    /// `%` followed by a letter the formats do not have.
    UnknownDirective(String),
    /// A `%` at the very end.
    TrailingPercent,
    /// A directive given twice, or both `%Y` and `%y`.
    Repeated(String),
    /// No year, month or day.
    NoDate,
    /// A minute or second without an hour.
    TimeWithoutHour,
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::Empty => write!(f, "the format is empty"),
            FormatError::UnknownDirective(d) => {
                write!(f, "`{d}` is not a directive of a date format")
            }
            FormatError::TrailingPercent => write!(f, "the format ends with a `%`"),
            FormatError::Repeated(d) => write!(f, "`{d}` appears twice"),
            FormatError::NoDate => write!(f, "the format has no year, month or day"),
            FormatError::TimeWithoutHour => {
                write!(f, "the format has a minute or second but no hour")
            }
        }
    }
}

impl std::error::Error for FormatError {}

/// A date or date-and-time format, written as `strftime` writes it: `"%d/%m/%Y"`,
/// `"%Y-%m-%d %H:%M"`, `"%b %d, %Y"`. The directives are `%Y`, `%y`, `%m`, `%b`, `%B`, `%d`,
/// `%H`, `%M`, `%S` and `%%`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateFormat {
    pattern: String,
    pieces: Vec<Piece>,
    has_time: bool,
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

impl DateFormat {
    pub fn new(pattern: &str) -> Result<DateFormat, FormatError> {
        if pattern.is_empty() {
            return Err(FormatError::Empty);
        }
        let mut pieces: Vec<Piece> = Vec::new();
        let mut chars = pattern.chars().peekable();
        let mut literal = String::new();
        let mut seen: Vec<&str> = Vec::new();
        let flush = |literal: &mut String, pieces: &mut Vec<Piece>| {
            if !literal.is_empty() {
                pieces.push(Piece::Literal(std::mem::take(literal)));
            }
        };
        while let Some(c) = chars.next() {
            if c == '%' {
                let Some(d) = chars.next() else {
                    return Err(FormatError::TrailingPercent);
                };
                if d == '%' {
                    literal.push('%');
                    continue;
                }
                let (piece, key) = match d {
                    'Y' => (Piece::Year, "year"),
                    'y' => (Piece::ShortYear, "year"),
                    'm' => (Piece::Month, "month"),
                    'b' | 'B' => (Piece::MonthName, "month"),
                    'd' => (Piece::Day, "day"),
                    'H' => (Piece::Hour, "hour"),
                    'M' => (Piece::Minute, "minute"),
                    'S' => (Piece::Second, "second"),
                    other => return Err(FormatError::UnknownDirective(format!("%{other}"))),
                };
                if seen.contains(&key) {
                    return Err(FormatError::Repeated(format!("%{d}")));
                }
                seen.push(key);
                flush(&mut literal, &mut pieces);
                pieces.push(piece);
            } else if c.is_whitespace() {
                flush(&mut literal, &mut pieces);
                if pieces.last() != Some(&Piece::Space) {
                    pieces.push(Piece::Space);
                }
            } else {
                literal.push(c);
            }
        }
        flush(&mut literal, &mut pieces);
        if !(seen.contains(&"year") && seen.contains(&"month") && seen.contains(&"day")) {
            return Err(FormatError::NoDate);
        }
        let has_time = seen.contains(&"hour");
        if !has_time && (seen.contains(&"minute") || seen.contains(&"second")) {
            return Err(FormatError::TimeWithoutHour);
        }
        Ok(DateFormat {
            pattern: pattern.to_string(),
            pieces,
            has_time,
        })
    }

    /// The format as written.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Whether the format has an hour, so that it reads a `DateTime` and not a `Date`.
    pub fn has_time(&self) -> bool {
        self.has_time
    }

    /// Read `text` in full against the format: the day, and the time (midnight when the format
    /// has none).
    fn read(&self, text: &str) -> Option<(i32, Time)> {
        let mut rest = text;
        let (mut year, mut month, mut day) = (None, None, None);
        let (mut hour, mut minute, mut second, mut micro) = (0, 0, 0, 0);
        for piece in &self.pieces {
            match piece {
                Piece::Year => {
                    year = Some(i32::try_from(fixed_digits(rest, 4)?).ok()?);
                    rest = &rest[4..];
                }
                Piece::ShortYear => {
                    let short = fixed_digits(rest, 2)?;
                    year = Some(if short >= 69 {
                        1900 + short as i32
                    } else {
                        2000 + short as i32
                    });
                    rest = &rest[2..];
                }
                Piece::Month => {
                    let (value, n) = digits(rest, 2)?;
                    month = Some(value);
                    rest = &rest[n..];
                }
                Piece::MonthName => {
                    let lower: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();
                    let folded = lower.to_ascii_lowercase();
                    let index = MONTHS.iter().position(|m| {
                        *m == folded || (folded.len() == 3 && m.starts_with(folded.as_str()))
                    })?;
                    month = Some(index as u32 + 1);
                    rest = &rest[lower.len()..];
                }
                Piece::Day => {
                    let (value, n) = digits(rest, 2)?;
                    day = Some(value);
                    rest = &rest[n..];
                }
                Piece::Hour => {
                    let (value, n) = digits(rest, 2)?;
                    hour = value;
                    rest = &rest[n..];
                }
                Piece::Minute => {
                    let (value, n) = digits(rest, 2)?;
                    minute = value;
                    rest = &rest[n..];
                }
                Piece::Second => {
                    let (value, n) = digits(rest, 2)?;
                    second = value;
                    rest = &rest[n..];
                    if let Some(fraction) = rest.strip_prefix('.') {
                        let (value, read) = digits(fraction, 9)?;
                        micro = if read <= 6 {
                            value * 10u32.pow((6 - read) as u32)
                        } else {
                            value / 10u32.pow((read - 6) as u32)
                        };
                        rest = &fraction[read..];
                    }
                }
                Piece::Space => {
                    let trimmed = rest.trim_start();
                    if trimmed.len() == rest.len() {
                        return None;
                    }
                    rest = trimmed;
                }
                Piece::Literal(text) => {
                    rest = rest.strip_prefix(text.as_str())?;
                }
            }
        }
        if !rest.is_empty() || !is_valid_time(hour, minute, second) {
            return None;
        }
        let days = days_from_civil(year?, month?, day?)?;
        Some((
            days,
            Time {
                hour,
                minute,
                second,
                micro,
            },
        ))
    }

    /// `text` as days since 1970-01-01; the time part, if the format has one, is dropped.
    pub fn parse_date(&self, text: &str) -> Option<i32> {
        self.read(text).map(|(days, _)| days)
    }

    /// `text` as microseconds since 1970-01-01 00:00:00 UTC, taking the text as UTC.
    pub fn parse_datetime(&self, text: &str) -> Option<i64> {
        self.read(text).map(|(days, time)| micros_from(days, time))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_days() {
        assert_eq!(days_from_civil(1970, 1, 1), Some(0));
        assert_eq!(days_from_civil(1969, 12, 31), Some(-1));
        assert_eq!(days_from_civil(2000, 3, 1), Some(11_017));
        assert_eq!(days_from_civil(2026, 10, 16), Some(20_742));
        assert_eq!(days_from_civil(1, 1, 1), Some(MIN_DAYS));
        assert_eq!(days_from_civil(9999, 12, 31), Some(MAX_DAYS));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(MIN_DAYS), (1, 1, 1));
        assert_eq!(civil_from_days(MAX_DAYS), (9999, 12, 31));
    }

    #[test]
    fn printing_with_a_pattern() {
        let d = days_from_civil(2026, 10, 16).unwrap();
        let f = |p: &str| format_date_with(p, d).unwrap();
        assert_eq!(f("%d/%m/%Y"), "16/10/2026");
        assert_eq!(f("%b %Y"), "Oct 2026");
        assert_eq!(f("%B %d, %Y"), "October 16, 2026");
        assert_eq!(f("%A, %a"), "Friday, Fri");
        assert_eq!(f("%j"), "289");
        assert_eq!(f("%y-%m"), "26-10");
        assert_eq!(f("100%% by %Y"), "100% by 2026");
        assert_eq!(f("%H:%M:%S"), "00:00:00");
        assert_eq!(
            format_date_with("%j", days_from_civil(2024, 12, 31).unwrap()).unwrap(),
            "366"
        );
        assert_eq!(
            format_date_with("%Y %j %a", days_from_civil(1, 1, 1).unwrap()).unwrap(),
            "0001 001 Mon"
        );
        let t = micros_from(
            d,
            Time {
                hour: 9,
                minute: 5,
                second: 7,
                micro: 250_000,
            },
        );
        assert_eq!(
            format_datetime_with("%Y-%m-%dT%H:%M:%S", t).unwrap(),
            "2026-10-16T09:05:07"
        );
        assert_eq!(
            format_date_with("%Q", d),
            Err(FormatError::UnknownDirective("%Q".into()))
        );
        assert_eq!(
            format_date_with("%Y %", d),
            Err(FormatError::TrailingPercent)
        );
        assert_eq!(format_date_with("", d), Err(FormatError::Empty));
    }

    #[test]
    fn day_and_month_arithmetic() {
        let d = |y, m, dd| days_from_civil(y, m, dd).unwrap();
        assert_eq!(add_days(d(2026, 10, 16), 30), Some(d(2026, 11, 15)));
        assert_eq!(add_days(d(2026, 10, 16), -16), Some(d(2026, 9, 30)));
        assert_eq!(add_days(MAX_DAYS, 1), None);
        assert_eq!(add_days(MIN_DAYS, -1), None);
        assert_eq!(add_months(d(2026, 1, 31), 1), Some(d(2026, 2, 28)));
        assert_eq!(add_months(d(2024, 1, 31), 1), Some(d(2024, 2, 29)));
        assert_eq!(add_months(d(2026, 1, 31), 3), Some(d(2026, 4, 30)));
        assert_eq!(add_months(d(2026, 3, 31), -1), Some(d(2026, 2, 28)));
        assert_eq!(add_months(d(2026, 10, 16), 12), Some(d(2027, 10, 16)));
        assert_eq!(add_months(d(2026, 10, 16), -22), Some(d(2024, 12, 16)));
        assert_eq!(add_months(d(2026, 10, 16), 0), Some(d(2026, 10, 16)));
        assert_eq!(add_months(d(9999, 12, 31), 1), None);
        assert_eq!(add_months(d(1, 1, 31), -1), None);
        assert_eq!(months_between(d(2026, 1, 31), d(2026, 2, 28)), 1);
        assert_eq!(months_between(d(2026, 1, 31), d(2026, 2, 27)), 0);
        assert_eq!(months_between(d(2026, 2, 28), d(2026, 1, 31)), 0);
        assert_eq!(months_between(d(2026, 3, 31), d(2026, 1, 31)), -2);
        assert_eq!(
            months_between(d(2020, 2, 29), d(2026, 2, 28)),
            72,
            "six years, the day clamped"
        );
        assert_eq!(months_between(d(2026, 10, 16), d(2026, 10, 16)), 0);
        assert_eq!(months_between(d(1, 1, 1), d(9999, 12, 31)), 9998 * 12 + 11);
        assert_eq!(whole_days_between(0, MICROS_PER_DAY * 2 - 1), 1);
        assert_eq!(whole_days_between(MICROS_PER_DAY * 2 - 1, 0), -1);
        assert_eq!(whole_days_between(0, -MICROS_PER_DAY), -1);
    }

    #[test]
    fn the_start_of_a_period() {
        let d = |y, m, dd| days_from_civil(y, m, dd).unwrap();
        // Friday 16 October 2026.
        let day = d(2026, 10, 16);
        assert_eq!(start_of_day(day, Period::Day), day);
        assert_eq!(start_of_day(day, Period::Hour), day);
        assert_eq!(
            start_of_day(day, Period::Week),
            d(2026, 10, 12),
            "the Monday"
        );
        assert_eq!(start_of_day(d(2026, 10, 12), Period::Week), d(2026, 10, 12));
        assert_eq!(
            start_of_day(d(2026, 10, 18), Period::Week),
            d(2026, 10, 12),
            "Sunday"
        );
        assert_eq!(
            start_of_day(d(2026, 1, 1), Period::Week),
            d(2025, 12, 29),
            "a Thursday"
        );
        assert_eq!(start_of_day(day, Period::Month), d(2026, 10, 1));
        assert_eq!(start_of_day(d(2024, 2, 29), Period::Month), d(2024, 2, 1));
        assert_eq!(start_of_day(day, Period::Quarter), d(2026, 10, 1));
        assert_eq!(start_of_day(d(2026, 3, 31), Period::Quarter), d(2026, 1, 1));
        assert_eq!(start_of_day(d(2026, 6, 30), Period::Quarter), d(2026, 4, 1));
        assert_eq!(start_of_day(d(2026, 9, 1), Period::Quarter), d(2026, 7, 1));
        assert_eq!(
            start_of_day(d(2026, 12, 31), Period::Quarter),
            d(2026, 10, 1)
        );
        assert_eq!(start_of_day(day, Period::Year), d(2026, 1, 1));
        // The ends of the calendar: its first day is a Monday, so every start is in it.
        for period in [
            Period::Day,
            Period::Week,
            Period::Month,
            Period::Quarter,
            Period::Year,
        ] {
            assert_eq!(start_of_day(MIN_DAYS, period), MIN_DAYS);
            assert!(start_of_day(MAX_DAYS, period) >= d(9999, 1, 1));
            assert!(start_of_day(MAX_DAYS, period) <= MAX_DAYS);
        }
        assert_eq!(start_of_day(MAX_DAYS, Period::Week), d(9999, 12, 27));
        // Times: the start of the hour, midnight, and midnight of the first day.
        let at = |y, m, dd, h: i64, min: i64, sec: i64| {
            micros_of_days(d(y, m, dd)) + (h * 3_600 + min * 60 + sec) * MICROS_PER_SECOND
        };
        let t = at(2026, 10, 16, 9, 30, 7) + 250_000;
        assert_eq!(start_of_micros(t, Period::Hour), at(2026, 10, 16, 9, 0, 0));
        assert_eq!(start_of_micros(t, Period::Day), at(2026, 10, 16, 0, 0, 0));
        assert_eq!(start_of_micros(t, Period::Week), at(2026, 10, 12, 0, 0, 0));
        assert_eq!(start_of_micros(t, Period::Month), at(2026, 10, 1, 0, 0, 0));
        assert_eq!(
            start_of_micros(t, Period::Quarter),
            at(2026, 10, 1, 0, 0, 0)
        );
        assert_eq!(start_of_micros(t, Period::Year), at(2026, 1, 1, 0, 0, 0));
        let exact = at(2026, 10, 16, 9, 0, 0);
        assert_eq!(start_of_micros(exact, Period::Hour), exact);
        // Before 1970 the hour still starts below the time.
        assert_eq!(
            start_of_micros(at(1969, 12, 31, 23, 59, 59), Period::Hour),
            at(1969, 12, 31, 23, 0, 0)
        );
        assert_eq!(
            start_of_micros(-1, Period::Hour),
            at(1969, 12, 31, 23, 0, 0)
        );
        assert_eq!(start_of_micros(-1, Period::Day), at(1969, 12, 31, 0, 0, 0));
    }

    #[test]
    fn the_time_of_day_and_unix_time() {
        let d = |y, m, dd| days_from_civil(y, m, dd).unwrap();
        let noon = micros_of_days(d(2026, 10, 16)) + (9 * 3_600 + 30 * 60 + 7) * MICROS_PER_SECOND;
        assert_eq!(clock_of_micros(noon), (9, 30, 7));
        assert_eq!(
            clock_of_micros(noon + 999_999),
            (9, 30, 7),
            "the fraction is dropped"
        );
        assert_eq!(clock_of_micros(micros_of_days(d(2026, 10, 16))), (0, 0, 0));
        assert_eq!(
            clock_of_micros(micros_of_days(d(2026, 10, 17)) - 1),
            (23, 59, 59)
        );
        // Before 1970 the time of day is still counted from midnight.
        assert_eq!(clock_of_micros(-MICROS_PER_SECOND), (23, 59, 59));
        assert_eq!(clock_of_micros(micros_of_days(MIN_DAYS)), (0, 0, 0));
        assert_eq!(micros_of_epoch(0, EpochUnit::Seconds), Some(0));
        assert_eq!(
            micros_of_epoch(1_763_200_800, EpochUnit::Seconds),
            Some(1_763_200_800 * MICROS_PER_SECOND)
        );
        assert_eq!(
            micros_of_epoch(1_763_200_800_250, EpochUnit::Milliseconds),
            Some(1_763_200_800_250_000)
        );
        assert_eq!(
            micros_of_epoch(-1, EpochUnit::Seconds),
            Some(-MICROS_PER_SECOND)
        );
        // The ends of the calendar, and one step past each.
        let first = i64::from(MIN_DAYS) * 86_400;
        let last = i64::from(MAX_DAYS) * 86_400 + 86_399;
        assert!(micros_of_epoch(first, EpochUnit::Seconds).is_some());
        assert!(micros_of_epoch(last, EpochUnit::Seconds).is_some());
        assert_eq!(micros_of_epoch(first - 1, EpochUnit::Seconds), None);
        assert_eq!(micros_of_epoch(last + 1, EpochUnit::Seconds), None);
        assert_eq!(micros_of_epoch(i64::MAX, EpochUnit::Seconds), None);
        assert_eq!(micros_of_epoch(i64::MIN, EpochUnit::Milliseconds), None);
        // With a fraction: to the nearest microsecond, a half away from zero.
        assert_eq!(
            micros_of_epoch_float(1_763_200_800.25, EpochUnit::Seconds),
            Some(1_763_200_800_250_000)
        );
        assert_eq!(
            micros_of_epoch_float(0.1, EpochUnit::Seconds),
            Some(100_000)
        );
        assert_eq!(
            micros_of_epoch_float(0.000_000_5, EpochUnit::Seconds),
            Some(1)
        );
        assert_eq!(
            micros_of_epoch_float(-0.000_000_5, EpochUnit::Seconds),
            Some(-1)
        );
        assert_eq!(
            micros_of_epoch_float(1.5, EpochUnit::Milliseconds),
            Some(1_500)
        );
        assert_eq!(micros_of_epoch_float(f64::NAN, EpochUnit::Seconds), None);
        assert_eq!(
            micros_of_epoch_float(f64::INFINITY, EpochUnit::Seconds),
            None
        );
        assert_eq!(micros_of_epoch_float(1e300, EpochUnit::Seconds), None);
        assert_eq!(
            micros_of_epoch_float(last as f64 + 2.0, EpochUnit::Seconds),
            None
        );
    }

    #[test]
    fn whole_units_months_and_years_between_two_instants() {
        let d = |y, m, dd| days_from_civil(y, m, dd).unwrap();
        let at = |y, m, dd, h: i64, min: i64, sec: i64| {
            micros_of_days(d(y, m, dd)) + (h * 3_600 + min * 60 + sec) * MICROS_PER_SECOND
        };
        let a = at(2026, 1, 1, 0, 0, 0);
        // Truncated towards zero, in both directions.
        assert_eq!(
            whole_units_between(a, a + 90 * MICROS_PER_SECOND, FixedUnit::Minute),
            1
        );
        assert_eq!(
            whole_units_between(a + 90 * MICROS_PER_SECOND, a, FixedUnit::Minute),
            -1
        );
        assert_eq!(
            whole_units_between(a, a + 23 * 3_600 * MICROS_PER_SECOND, FixedUnit::Day),
            0
        );
        assert_eq!(
            whole_units_between(a, a + 3_599 * MICROS_PER_SECOND, FixedUnit::Hour),
            0
        );
        assert_eq!(
            whole_units_between(a, a + 3_600 * MICROS_PER_SECOND, FixedUnit::Hour),
            1
        );
        assert_eq!(whole_units_between(a, a + 1, FixedUnit::Second), 0);
        assert_eq!(
            whole_units_between(a, a + 13 * MICROS_PER_DAY, FixedUnit::Week),
            1
        );
        assert_eq!(
            whole_units_between(a, a + 14 * MICROS_PER_DAY, FixedUnit::Week),
            2
        );
        assert_eq!(
            whole_units_between(a + 14 * MICROS_PER_DAY - 1, a, FixedUnit::Week),
            -1
        );
        // The whole calendar in seconds fits.
        assert_eq!(
            whole_units_between(
                micros_of_days(MIN_DAYS),
                micros_of_days(MAX_DAYS),
                FixedUnit::Second
            ),
            (i64::from(MAX_DAYS) - i64::from(MIN_DAYS)) * 86_400
        );
        // Months between instants: the time of day counts on the last day only.
        let noon = at(2026, 1, 15, 12, 0, 0);
        assert_eq!(months_between_micros(noon, at(2026, 2, 15, 6, 0, 0)), 0);
        assert_eq!(months_between_micros(noon, at(2026, 2, 15, 12, 0, 0)), 1);
        assert_eq!(months_between_micros(noon, at(2026, 2, 16, 0, 0, 0)), 1);
        assert_eq!(months_between_micros(at(2026, 2, 15, 6, 0, 0), noon), 0);
        assert_eq!(months_between_micros(at(2026, 2, 15, 12, 0, 0), noon), -1);
        assert_eq!(months_between_micros(at(2026, 2, 15, 18, 0, 0), noon), -1);
        assert_eq!(
            months_between_micros(at(2026, 2, 15, 12, 0, 0), at(2026, 1, 15, 18, 0, 0)),
            0
        );
        // The clamping of the days is kept: 31 January to 28 February is a month at the same
        // time of day, and not before it.
        assert_eq!(
            months_between_micros(at(2026, 1, 31, 9, 0, 0), at(2026, 2, 28, 9, 0, 0)),
            1
        );
        assert_eq!(
            months_between_micros(at(2026, 1, 31, 9, 0, 0), at(2026, 2, 28, 8, 59, 59)),
            0
        );
        assert_eq!(months_between_micros(noon, noon), 0);
        // At midnight on both sides it is the count by days.
        for (s, e) in [
            (d(2026, 1, 31), d(2026, 2, 28)),
            (d(2026, 3, 31), d(2026, 1, 31)),
            (d(2020, 2, 29), d(2026, 2, 28)),
            (d(1, 1, 1), d(9999, 12, 31)),
        ] {
            assert_eq!(
                months_between_micros(micros_of_days(s), micros_of_days(e)),
                months_between(s, e)
            );
        }
        assert_eq!(
            add_months_to_micros(at(2026, 1, 31, 9, 30, 0), 1),
            Some(at(2026, 2, 28, 9, 30, 0))
        );
        assert_eq!(add_months_to_micros(at(9999, 12, 31, 9, 30, 0), 1), None);
        // A year is twelve whole months.
        assert_eq!(years_between(d(2024, 2, 29), d(2025, 2, 28)), 1);
        assert_eq!(years_between(d(2024, 2, 29), d(2028, 2, 28)), 3);
        assert_eq!(years_between(d(2024, 2, 29), d(2028, 2, 29)), 4);
        assert_eq!(years_between(d(2025, 2, 28), d(2024, 2, 29)), 0);
        assert_eq!(years_between(d(2026, 10, 16), d(2025, 10, 16)), -1);
        assert_eq!(years_between(d(2026, 10, 16), d(2025, 10, 17)), 0);
        assert_eq!(years_between(d(1, 1, 1), d(9999, 12, 31)), 9998);
        assert_eq!(
            years_between_micros(at(2024, 2, 29, 0, 0, 0), at(2028, 2, 28, 23, 59, 59)),
            3
        );
        assert_eq!(
            years_between_micros(at(2020, 6, 1, 12, 0, 0), at(2026, 6, 1, 11, 59, 59)),
            5
        );
    }

    #[test]
    fn weekdays_quarters_and_iso_weeks() {
        assert_eq!(weekday_of(0), 4, "1970-01-01 was a Thursday");
        assert_eq!(weekday_of(days_from_civil(2026, 10, 16).unwrap()), 5);
        assert_eq!(weekday_of(days_from_civil(1, 1, 1).unwrap()), 1, "a Monday");
        assert_eq!(
            weekday_of(days_from_civil(9999, 12, 31).unwrap()),
            5,
            "a Friday"
        );
        assert_eq!(
            (quarter_of(1), quarter_of(3), quarter_of(4), quarter_of(12)),
            (1, 1, 2, 4)
        );
        // The boundaries ISO 8601 gives as examples, and the years of 53 weeks.
        let week = |y, m, d| iso_week(days_from_civil(y, m, d).unwrap());
        assert_eq!(week(2026, 1, 1), (2026, 1));
        assert_eq!(week(2021, 1, 1), (2020, 53));
        assert_eq!(week(2021, 1, 3), (2020, 53));
        assert_eq!(week(2021, 1, 4), (2021, 1));
        assert_eq!(week(2024, 12, 30), (2025, 1));
        assert_eq!(week(2024, 12, 29), (2024, 52));
        assert_eq!(week(2015, 12, 31), (2015, 53));
        assert_eq!(week(2026, 10, 16), (2026, 42));
        assert_eq!(week(1, 1, 1), (1, 1));
        assert_eq!(week(9999, 12, 31), (9999, 52));
        // 4 January is in week 1 of its own year, every year.
        for y in 1..=9999 {
            assert_eq!(week(y, 1, 4), (y, 1), "{y}");
            let (wy, w) = week(y, 12, 31);
            assert!(
                wy == y && (52..=53).contains(&w) || wy == y + 1 && w == 1,
                "{y}: {wy} {w}"
            );
        }
    }

    #[test]
    fn leap_years_and_month_lengths() {
        assert!(
            is_leap_year(2000) && is_leap_year(2024) && !is_leap_year(1900) && !is_leap_year(2023)
        );
        assert_eq!(days_in_month(2024, 2), Some(29));
        assert_eq!(days_in_month(2023, 2), Some(28));
        assert_eq!(days_in_month(2023, 13), None);
        assert_eq!(days_from_civil(2026, 2, 30), None, "an impossible date");
        assert_eq!(days_from_civil(2023, 2, 29), None);
        assert_eq!(days_from_civil(2024, 2, 29), Some(19_782));
        assert_eq!(
            days_from_civil(0, 1, 1),
            None,
            "year 0 is outside the calendar"
        );
        assert_eq!(days_from_civil(10_000, 1, 1), None);
        assert_eq!(days_from_civil(2026, 0, 1), None);
        assert_eq!(days_from_civil(2026, 1, 0), None);
    }

    #[test]
    fn every_day_of_the_calendar_round_trips() {
        for days in (MIN_DAYS..=MAX_DAYS).step_by(97) {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), Some(days), "{y}-{m}-{d}");
        }
        for days in [MIN_DAYS, MIN_DAYS + 1, -1, 0, 1, MAX_DAYS - 1, MAX_DAYS] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), Some(days));
        }
    }

    #[test]
    fn iso_dates_are_read_strictly() {
        assert_eq!(parse_iso_date("2026-10-16"), Some(20_742));
        assert_eq!(parse_iso_date("0001-01-01"), Some(MIN_DAYS));
        for bad in [
            "2026-1-16",
            "26-10-16",
            "2026/10/16",
            "2026-10-16T",
            "2026-10-16 ",
            " 2026-10-16",
            "2026-02-30",
            "20261016",
            "2026-10",
            "",
        ] {
            assert_eq!(parse_iso_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn iso_datetimes_with_and_without_offsets() {
        let day = i64::from(20_742) * MICROS_PER_DAY;
        let at = |h: i64, m: i64, s: i64| day + (h * 3600 + m * 60 + s) * MICROS_PER_SECOND;
        assert_eq!(
            parse_iso_datetime("2026-10-16T13:45:30"),
            Some(ParsedDateTime {
                micros: at(13, 45, 30),
                had_offset: false,
                moved: false,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16 13:45:30"),
            Some(ParsedDateTime {
                micros: at(13, 45, 30),
                had_offset: false,
                moved: false,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16T13:45"),
            Some(ParsedDateTime {
                micros: at(13, 45, 0),
                had_offset: false,
                moved: false,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16T13:45:30.5"),
            Some(ParsedDateTime {
                micros: at(13, 45, 30) + 500_000,
                had_offset: false,
                moved: false,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16T13:45:30.123456789"),
            Some(ParsedDateTime {
                micros: at(13, 45, 30) + 123_456,
                had_offset: false,
                moved: false,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16T13:45:30Z"),
            Some(ParsedDateTime {
                micros: at(13, 45, 30),
                had_offset: true,
                moved: false,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16T13:45:30+02:00"),
            Some(ParsedDateTime {
                micros: at(11, 45, 30),
                had_offset: true,
                moved: true,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16T13:45:30-0530"),
            Some(ParsedDateTime {
                micros: at(19, 15, 30),
                had_offset: true,
                moved: true,
            })
        );
        assert_eq!(
            parse_iso_datetime("2026-10-16T23:45:30-01"),
            Some(ParsedDateTime {
                micros: at(24, 45, 30),
                had_offset: true,
                moved: true,
            }),
            "the next day"
        );
        // An offset of zero, however it is written, is UTC already and moves nothing.
        for zero in ["Z", "z", "+00:00", "-00:00", "+0000", "-0000", "+00", "-00"] {
            assert_eq!(
                parse_iso_datetime(&format!("2026-10-16T13:45:30{zero}")),
                Some(ParsedDateTime {
                    micros: at(13, 45, 30),
                    had_offset: true,
                    moved: false,
                }),
                "{zero}"
            );
        }
        // The smallest offsets either way do move it.
        for (offset, minutes) in [("+00:01", -1), ("-00:01", 1), ("+0001", -1), ("-01", 60)] {
            assert_eq!(
                parse_iso_datetime(&format!("2026-10-16T13:45:30{offset}")),
                Some(ParsedDateTime {
                    micros: at(13, 45, 30) + minutes * 60 * MICROS_PER_SECOND,
                    had_offset: true,
                    moved: true,
                }),
                "{offset}"
            );
        }
        for bad in [
            "2026-10-16T24:00:00",
            "2026-10-16T13:60:00",
            "2026-10-16T13:45:60",
            "2026-10-16T13",
            "2026-10-16T13:45:30+25:00",
            "2026-10-16T13:45:30 Z",
            "2026-10-16T13:45:30X",
        ] {
            assert_eq!(parse_iso_datetime(bad), None, "{bad}");
        }
    }

    #[test]
    fn printing_is_iso() {
        assert_eq!(format_iso_date(0), "1970-01-01");
        assert_eq!(format_iso_date(-1), "1969-12-31");
        assert_eq!(format_iso_date(MIN_DAYS), "0001-01-01");
        assert_eq!(format_iso_datetime(0), "1970-01-01T00:00:00");
        assert_eq!(format_iso_datetime(-1), "1969-12-31T23:59:59.999999");
        let t = parse_iso_datetime("2026-10-16T13:45:30.25").unwrap().micros;
        assert_eq!(format_iso_datetime(t), "2026-10-16T13:45:30.250000");
        let t = parse_iso_datetime("2026-10-16T13:45:30+02:00")
            .unwrap()
            .micros;
        assert_eq!(format_iso_datetime(t), "2026-10-16T11:45:30");
    }

    #[test]
    fn formats() {
        let f = DateFormat::new("%d/%m/%Y").unwrap();
        assert!(!f.has_time());
        assert_eq!(f.parse_date("16/10/2026"), Some(20_742));
        assert_eq!(f.parse_date("6/1/2026"), days_from_civil(2026, 1, 6));
        assert_eq!(f.parse_date("16-10-2026"), None);
        assert_eq!(f.parse_date("16/10/2026 "), None);
        assert_eq!(f.parse_date("30/02/2026"), None);
        let us = DateFormat::new("%m/%d/%Y").unwrap();
        assert_eq!(us.parse_date("10/16/2026"), Some(20_742));
        assert_eq!(us.parse_date("16/10/2026"), None);
        let short = DateFormat::new("%d.%m.%y").unwrap();
        assert_eq!(short.parse_date("16.10.26"), Some(20_742));
        assert_eq!(short.parse_date("01.01.69"), days_from_civil(1969, 1, 1));
        assert_eq!(short.parse_date("01.01.68"), days_from_civil(2068, 1, 1));
        let words = DateFormat::new("%b %d, %Y").unwrap();
        assert_eq!(words.parse_date("Oct 16, 2026"), Some(20_742));
        assert_eq!(words.parse_date("OCTOBER 16, 2026"), Some(20_742));
        assert_eq!(words.parse_date("Octo 16, 2026"), None);
        let spaced = DateFormat::new("%Y %m %d").unwrap();
        assert_eq!(spaced.parse_date("2026   10 16"), Some(20_742));
        assert_eq!(spaced.parse_date("20261016"), None);
        let percent = DateFormat::new("%Y%%%m%%%d").unwrap();
        assert_eq!(percent.parse_date("2026%10%16"), Some(20_742));
    }

    #[test]
    fn formats_with_a_time() {
        let f = DateFormat::new("%Y-%m-%d %H:%M").unwrap();
        assert!(f.has_time());
        let expected = parse_iso_datetime("2026-10-16T13:45").unwrap().micros;
        assert_eq!(f.parse_datetime("2026-10-16 13:45"), Some(expected));
        assert_eq!(
            f.parse_date("2026-10-16 13:45"),
            Some(20_742),
            "the date part alone"
        );
        let s = DateFormat::new("%d/%m/%Y %H:%M:%S").unwrap();
        assert_eq!(
            s.parse_datetime("16/10/2026 13:45:30.5"),
            Some(expected + 30 * MICROS_PER_SECOND + 500_000)
        );
        assert_eq!(s.parse_datetime("16/10/2026 25:00:00"), None);
    }

    #[test]
    fn bad_formats_are_refused_with_the_reason() {
        assert_eq!(DateFormat::new(""), Err(FormatError::Empty));
        assert_eq!(
            DateFormat::new("%d/%m/%Q"),
            Err(FormatError::UnknownDirective("%Q".into()))
        );
        assert_eq!(
            DateFormat::new("%d/%m/%Y%"),
            Err(FormatError::TrailingPercent)
        );
        assert_eq!(
            DateFormat::new("%d/%m/%Y %y"),
            Err(FormatError::Repeated("%y".into()))
        );
        assert_eq!(
            DateFormat::new("%d/%d/%Y"),
            Err(FormatError::Repeated("%d".into()))
        );
        assert_eq!(DateFormat::new("%d/%m"), Err(FormatError::NoDate));
        assert_eq!(DateFormat::new("%H:%M"), Err(FormatError::NoDate));
        assert_eq!(
            DateFormat::new("%d/%m/%Y %M"),
            Err(FormatError::TimeWithoutHour)
        );
        assert_eq!(DateFormat::new("%d/%m/%Y").unwrap().pattern(), "%d/%m/%Y");
    }
}
