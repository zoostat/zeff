//! Package `time` (tier 1): dates and times (Engine and Project Specification, section 8.2;
//! Language Reference, section 3.8, "Time"). At this release the parsing functions `date` and
//! `datetime` and the date parts `year`, `month`, `day`, `weekday`, `quarter` and `week`
//! (release 0.6.0, step 3); the clock's `today` and `now` (step 4); `time_between`, which took
//! the place of `days_between` and `months_between` (release 0.8.0, step 8d), and `add_time`,
//! which took the place of `add_days` and `add_months` (step 8g). Every function is a scalar
//! function that applies row by row to a column (section 3.7, "Columns and scalars"), and every
//! one computes in the dates kernel, in integer arithmetic; the clock is the run's, given by the
//! command line or fixed by a test, never read by the engine itself.

use zeff_core::runtime::{Args, CallContext, Fail, Function, Replay, fail};
use zeff_core::value::Value;
use zeff_dates::{
    DateFormat, EpochUnit, FixedUnit, Period, civil_from_days, days_of_micros, format_iso_date,
    format_iso_datetime, iso_week, micros_of_days, parse_iso_date, parse_iso_datetime, quarter_of,
    weekday_of,
};
use zeff_diagnostics::Diagnostic;
use zeff_registry::{DiagnosticDecl, FunctionSpec, ParamSpec};

/// Z9001: a body reached with an argument the checker would have refused.
fn internal(ctx: &CallContext<'_>, what: &str) -> Fail {
    fail(
        Diagnostic::error(
            "Z9001",
            format!("internal error: this is a bug in Zeff, not in your script ({what})"),
        )
        .in_file(ctx.script)
        .primary(ctx.callee_span, "the call that failed"),
    )
}

/// The format of `format:`, parsed; `None` when it was not given. A text that is not a format is
/// Z0409 (Language Reference, section 11, the codes numbered while the engine was built).
fn format_of(
    ctx: &CallContext<'_>,
    args: &Args,
    function: &str,
    at: usize,
) -> Result<Option<DateFormat>, Fail> {
    match args.get(at) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Str(pattern)) => DateFormat::new(pattern).map(Some).map_err(|e| {
            fail(
                Diagnostic::error("Z0409", format!("`{pattern}` is not a date format: {e}"))
                    .in_file(ctx.script)
                    .primary(ctx.span_of(at), "the format")
                    .help(format!(
                        "a format is written as `strftime` writes it, with %Y, %y, %m, %b, %d, %H, %M and %S: `{function}(s, format: \"%d/%m/%Y\")`"
                    )),
            )
        }),
        Some(_) => Err(internal(ctx, "a format that is not text")),
    }
}

/// W0203: the text did not read as a date or time, so the value is `NA`. Worded without the
/// text, so that the rows of a column count as one warning; `to(s, Date)` names the values.
fn unreadable(ctx: &mut CallContext<'_>, what: &str, format: Option<&DateFormat>) {
    let message = match format {
        Some(f) => format!(
            "text that does not match the format `{}` became NA",
            f.pattern()
        ),
        None => format!("text that is not {what} in ISO 8601 became NA"),
    };
    ctx.message(
        Diagnostic::warning("W0203", message)
            .help("`to(s, Date)` and `to(s, DateTime)` name the failing values. A format is written as `strftime` writes it, `format: \"%d/%m/%Y\"`"),
    );
}

/// W0702: the text carried `Z` or an offset, applied to reach UTC (section 3.8, "Time").
fn offset_applied(ctx: &mut CallContext<'_>) {
    ctx.message(
        Diagnostic::warning("W0702", "a time-zone offset was applied to reach UTC")
            .help("a DateTime has no zone in 1.0. The instant is kept, written in UTC"),
    );
}

/// `date(s, format:)`: text as a calendar day, from ISO 8601 or the format given; or
/// `date(year, month, day)`: the day those three numbers name (open decision #96), `NA` with a
/// warning when they name none.
fn date(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    // The parameters stand as `s` (or the year), `month`, `day`, `format:`.
    let given = |at: usize| ctx.arg_spans.get(at).copied().flatten().is_some();
    let (month_given, day_given) = (given(1), given(2));
    let format = format_of(ctx, &args, "date", 3)?;
    let year = match args.get(0) {
        None | Some(Value::Na) => return Ok(Value::Na),
        Some(Value::Int(year)) => *year,
        Some(Value::Str(s)) => {
            if month_given || day_given {
                let at = if month_given { 1 } else { 2 };
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        "`date` reads text whole, but a month or a day is given beside it",
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(at), "goes with a year")
                    .help("text is read as `date(s)` or `date(s, format: \"%d/%m/%Y\")`, and numbers as `date(year, month, day)`"),
                ));
            }
            let text = s.trim();
            let parsed = match &format {
                Some(f) => f.parse_date(text),
                None => parse_iso_date(text),
            };
            return Ok(match parsed {
                Some(days) => Value::Date(days),
                None => {
                    unreadable(ctx, "a date", format.as_ref());
                    Value::Na
                }
            });
        }
        Some(_) => return Err(internal(ctx, "a value that is neither text nor an Int")),
    };
    if format.is_some() {
        return Err(fail(
            Diagnostic::error("Z0410", "`date` takes text with `format:`, or numbers without it")
                .in_file(ctx.script)
                .primary(ctx.span_of(3), "`format:` beside a year")
                .help("`format:` says how text is written. A year, a month and a day need none: `date(year, month, day)`"),
        ));
    }
    if !month_given {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`date` from numbers needs a month: `date(year, month)`",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "a year alone")
            .help("`date(2026, 3)` is 1 March 2026 and `date(2026, 3, 15)` the 15th. A number such as 20260315 is first made text, `date(to(n, Str), format: \"%Y%m%d\")`"),
        ));
    }
    let part = |at: usize, unless_given: Option<i64>| -> Result<Option<i64>, Fail> {
        match args.get(at) {
            None => Ok(unless_given),
            Some(Value::Na) => Ok(None),
            Some(Value::Int(n)) => Ok(Some(*n)),
            Some(_) => Err(internal(ctx, "a part of a date that is not an Int")),
        }
    };
    let (Some(month), Some(day)) = (part(1, None)?, part(2, Some(1))?) else {
        return Ok(Value::Na);
    };
    let named = i32::try_from(year)
        .ok()
        .zip(u32::try_from(month).ok())
        .zip(u32::try_from(day).ok());
    Ok(
        match named.and_then(|((y, m), d)| zeff_dates::days_from_civil(y, m, d)) {
            Some(days) => Value::Date(days),
            None => {
                ctx.message(
                Diagnostic::warning("W0203", "a year, a month and a day that name no date became NA")
                    .help("a month runs from 1 to 12 and a day to the length of its month. The calendar runs from year 1 to 9999"),
            );
                Value::Na
            }
        },
    )
}

/// `datetime(s, format:)`: text as a date and time, from ISO 8601 (a date alone being midnight)
/// or the format given, `Z` or an offset applied to reach UTC.
fn datetime(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let format = format_of(ctx, &args, "datetime", 1)?;
    // `epoch:` reads a number as Unix time (open decision #96): seconds or milliseconds since
    // 1970-01-01 00:00:00 UTC. Text is read without it, and a number only with it, so that a
    // number such as 20261016 is never taken for a count of seconds by mistake.
    let epoch = match args.get(2) {
        Some(Value::Word(w)) if w == "seconds" => Some(EpochUnit::Seconds),
        Some(Value::Word(w)) if w == "milliseconds" => Some(EpochUnit::Milliseconds),
        _ => None,
    };
    if let Some(unit) = epoch {
        if format.is_some() {
            return Err(fail(
                Diagnostic::error("Z0410", "`datetime` takes `format:` or `epoch:`, not both")
                    .in_file(ctx.script)
                    .primary(ctx.span_of(2), "`epoch:` beside `format:`")
                    .help("`format:` says how text is written and `epoch:` what a number counts. Keep the one that fits `s`"),
            ));
        }
        let micros = match args.get(0) {
            None | Some(Value::Na) => return Ok(Value::Na),
            Some(Value::Int(n)) => zeff_dates::micros_of_epoch(*n, unit),
            Some(Value::Float(x)) if x.is_nan() => return Ok(Value::Na),
            Some(Value::Float(x)) => zeff_dates::micros_of_epoch_float(*x, unit),
            Some(Value::Str(_)) => {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        "`epoch:` reads a number of Unix time, but `s` is text",
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(0), "text")
                    .help("leave `epoch:` out to read text as a date and time, or make the text a number first with `to(s, Int)`"),
                ));
            }
            Some(_) => return Err(internal(ctx, "a value that is not a number")),
        };
        return Ok(match micros {
            Some(micros) => Value::DateTime(micros),
            None => {
                outside_the_calendar(ctx);
                Value::Na
            }
        });
    }
    let text = match args.get(0) {
        None | Some(Value::Na) => return Ok(Value::Na),
        Some(Value::Str(s)) => s.trim(),
        Some(number @ (Value::Int(_) | Value::Float(_))) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`datetime` reads text, but `s` is {}",
                        number.type_word()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(0), "a number")
                .help("a number is Unix time only when the call says so: `epoch: seconds` or `epoch: milliseconds`"),
            ));
        }
        Some(_) => return Err(internal(ctx, "a value that is not text")),
    };
    if let Some(f) = &format {
        return Ok(match f.parse_datetime(text) {
            Some(micros) => Value::DateTime(micros),
            None => {
                unreadable(ctx, "a date and time", format.as_ref());
                Value::Na
            }
        });
    }
    if let Some(parsed) = parse_iso_datetime(text) {
        // `Z` and an offset of zero are UTC already, and move nothing (#459).
        if parsed.moved {
            offset_applied(ctx);
        }
        return Ok(Value::DateTime(parsed.micros));
    }
    Ok(match parse_iso_date(text) {
        Some(days) => Value::DateTime(micros_of_days(days)),
        None => {
            unreadable(ctx, "a date and time", None);
            Value::Na
        }
    })
}

/// The day a date or time falls on, as days since the epoch; `None` for `NA`.
fn day_of(ctx: &CallContext<'_>, args: &Args) -> Result<Option<i32>, Fail> {
    match args.get(0) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Date(days)) => Ok(Some(*days)),
        Some(Value::DateTime(micros)) => Ok(Some(days_of_micros(*micros))),
        Some(_) => Err(internal(ctx, "a value that is not a date or a time")),
    }
}

fn part(ctx: &CallContext<'_>, args: &Args, f: fn(i32) -> i64) -> Result<Value, Fail> {
    Ok(day_of(ctx, args)?.map_or(Value::Na, |days| Value::Int(f(days))))
}

fn year(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    part(ctx, &args, |days| i64::from(civil_from_days(days).0))
}

fn month(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    part(ctx, &args, |days| i64::from(civil_from_days(days).1))
}

fn day(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    part(ctx, &args, |days| i64::from(civil_from_days(days).2))
}

fn weekday(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    part(ctx, &args, |days| i64::from(weekday_of(days)))
}

fn quarter(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    part(ctx, &args, |days| {
        i64::from(quarter_of(civil_from_days(days).1))
    })
}

fn week(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    part(ctx, &args, |days| i64::from(iso_week(days).1))
}

/// A part of the time of day of a `DateTime`, as an Int; `NA` for `NA`.
fn clock_part(
    ctx: &CallContext<'_>,
    args: &Args,
    f: fn((u32, u32, u32)) -> u32,
) -> Result<Value, Fail> {
    match args.get(0) {
        None | Some(Value::Na) => Ok(Value::Na),
        Some(Value::DateTime(micros)) => Ok(Value::Int(i64::from(f(zeff_dates::clock_of_micros(
            *micros,
        ))))),
        Some(_) => Err(internal(ctx, "a value that is not a date and time")),
    }
}

/// `hour(dt)`: the hour of the day, 0 to 23.
fn hour(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    clock_part(ctx, &args, |(h, _, _)| h)
}

/// `minute(dt)`: the minute of the hour, 0 to 59.
fn minute(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    clock_part(ctx, &args, |(_, m, _)| m)
}

/// `second(dt)`: the whole second of the minute, 0 to 59, a fraction dropped.
fn second(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    clock_part(ctx, &args, |(_, _, s)| s)
}

/// W0203 for a date moved outside the calendar.
fn outside_the_calendar(ctx: &mut CallContext<'_>) {
    ctx.message(
        Diagnostic::warning("W0203", "a date outside years 1 to 9999 became NA")
            .help("the calendar runs from 0001-01-01 to 9999-12-31 (section 3.8 of the Language Reference)"),
    );
}

/// The Int argument at `at`, or `None` for `NA`.
fn int_at(ctx: &CallContext<'_>, args: &Args, at: usize) -> Result<Option<i64>, Fail> {
    match args.get(at) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Int(n)) => Ok(Some(*n)),
        Some(_) => Err(internal(ctx, "a count that is not an Int")),
    }
}

/// `start_of(d, unit)`: the first day, or the first instant, of the period `d` lies in, of the
/// type of `d` (open decision #96): the hour, the day, the week from Monday, the month, the
/// quarter or the year.
fn start_of(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let (period, word) = match args.get(1) {
        Some(Value::Word(w)) => match w.as_str() {
            "hour" => (Period::Hour, "hour"),
            "day" => (Period::Day, "day"),
            "week" => (Period::Week, "week"),
            "month" => (Period::Month, "month"),
            "quarter" => (Period::Quarter, "quarter"),
            "year" => (Period::Year, "year"),
            _ => return Err(internal(ctx, "a word that is no unit of `start_of`")),
        },
        _ => return Err(internal(ctx, "`start_of` without its unit")),
    };
    Ok(match args.get(0) {
        None | Some(Value::Na) => Value::Na,
        Some(Value::Date(_)) if period == Period::Hour => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("the start of the {word} needs a time of day, but `d` is a Date"),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(1), "a unit of the clock")
                .help("a Date has no time of day: ask for the `day`, `week`, `month`, `quarter` or `year`, or give a DateTime"),
            ));
        }
        Some(Value::Date(days)) => Value::Date(zeff_dates::start_of_day(*days, period)),
        Some(Value::DateTime(micros)) => {
            Value::DateTime(zeff_dates::start_of_micros(*micros, period))
        }
        Some(_) => return Err(internal(ctx, "a value that is not a date or a time")),
    })
}

/// `add_time(d, n, unit:)`: the date or time `n` days, weeks, months or years later, earlier
/// for a negative `n` (open decision #97; it took the place of `add_days` and `add_months`). A
/// week is seven days; a month keeps the day of the month and, where the target month is too
/// short, takes its last day (section 3.8, "Month arithmetic"), and a year is twelve such
/// months. A time keeps its time of day. `NA` outside the calendar, with a warning.
fn add_time(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let Some(n) = int_at(ctx, &args, 1)? else {
        return Ok(Value::Na);
    };
    // The move of a day: by days, or by months with the clamping.
    let by_months =
        |day: i32, months: Option<i64>| months.and_then(|m| zeff_dates::add_months(day, m));
    let by_days = |day: i32, days: Option<i64>| days.and_then(|k| zeff_dates::add_days(day, k));
    let moved = |day: i32| -> Option<i32> {
        match args.get(2) {
            Some(Value::Word(w)) if w == "week" => by_days(day, n.checked_mul(7)),
            Some(Value::Word(w)) if w == "month" => by_months(day, Some(n)),
            Some(Value::Word(w)) if w == "year" => by_months(day, n.checked_mul(12)),
            _ => by_days(day, Some(n)),
        }
    };
    Ok(match args.get(0) {
        None | Some(Value::Na) => Value::Na,
        Some(Value::Date(days)) => match moved(*days) {
            Some(day) => Value::Date(day),
            None => {
                outside_the_calendar(ctx);
                Value::Na
            }
        },
        Some(Value::DateTime(micros)) => match moved(days_of_micros(*micros)) {
            Some(day) => Value::DateTime(
                micros_of_days(day) + (micros - micros_of_days(days_of_micros(*micros))),
            ),
            None => {
                outside_the_calendar(ctx);
                Value::Na
            }
        },
        Some(_) => return Err(internal(ctx, "a value that is not a date or a time")),
    })
}

/// The unit a difference is counted in: the word after `unit:`, `day` unless given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Fixed(FixedUnit),
    Month,
    Year,
}

impl Unit {
    fn of(word: Option<&Value>) -> Unit {
        match word {
            Some(Value::Word(w)) => match w.as_str() {
                "second" => Unit::Fixed(FixedUnit::Second),
                "minute" => Unit::Fixed(FixedUnit::Minute),
                "hour" => Unit::Fixed(FixedUnit::Hour),
                "week" => Unit::Fixed(FixedUnit::Week),
                "month" => Unit::Month,
                "year" => Unit::Year,
                _ => Unit::Fixed(FixedUnit::Day),
            },
            _ => Unit::Fixed(FixedUnit::Day),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Unit::Fixed(FixedUnit::Second) => "second",
            Unit::Fixed(FixedUnit::Minute) => "minute",
            Unit::Fixed(FixedUnit::Hour) => "hour",
            Unit::Fixed(FixedUnit::Day) => "day",
            Unit::Fixed(FixedUnit::Week) => "week",
            Unit::Month => "month",
            Unit::Year => "year",
        }
    }

    /// Whether the unit is shorter than a day, and so needs a time of day on both sides.
    fn of_the_clock(self) -> bool {
        matches!(
            self,
            Unit::Fixed(FixedUnit::Second | FixedUnit::Minute | FixedUnit::Hour)
        )
    }
}

/// `time_between(start, end, unit:)`: the whole units from `start` to `end`, truncated towards
/// zero, as an Int (section 3.8, "Differences"; open decision #96). Between two dates the days
/// are counted; between two times the instants, so 23 hours is no day and a month less an hour
/// no month. Months and years clamp as `add_months` does, a year being twelve such months.
fn time_between(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let unit = Unit::of(args.get(2));
    Ok(match (args.get(0), args.get(1)) {
        (None | Some(Value::Na), _) | (_, None | Some(Value::Na)) => Value::Na,
        (Some(Value::Date(a)), Some(Value::Date(b))) => {
            let days = i64::from(*b) - i64::from(*a);
            match unit {
                Unit::Fixed(FixedUnit::Day) => Value::Int(days),
                Unit::Fixed(FixedUnit::Week) => Value::Int(days / 7),
                Unit::Month => Value::Int(zeff_dates::months_between(*a, *b)),
                Unit::Year => Value::Int(zeff_dates::years_between(*a, *b)),
                Unit::Fixed(_) => {
                    // A date has no time of day, so no count of hours: midnight would be a
                    // guess, and a guess is never made for the reader.
                    return Err(fail(
                        Diagnostic::error(
                            "Z0401",
                            format!(
                                "`unit: {}` counts between two times, but `start` and `end` are dates",
                                unit.word()
                            ),
                        )
                        .in_file(ctx.script)
                        .primary(ctx.span_of(2), "a unit of the clock")
                        .help("a Date has no time of day: count with `unit: day`, or give two DateTimes (`to(d, DateTime)` is midnight of the day)"),
                    ));
                }
            }
        }
        (Some(Value::DateTime(a)), Some(Value::DateTime(b))) => Value::Int(match unit {
            Unit::Fixed(fixed) => zeff_dates::whole_units_between(*a, *b, fixed),
            Unit::Month => zeff_dates::months_between_micros(*a, *b),
            Unit::Year => zeff_dates::years_between_micros(*a, *b),
        }),
        (
            Some(a @ (Value::Date(_) | Value::DateTime(_))),
            Some(b @ (Value::Date(_) | Value::DateTime(_))),
        ) => {
            // A date beside a time: the checker admits either for each argument, so the pair is
            // refused here, with the conversion to write.
            let (to_date, to_time) = if matches!(a, Value::Date(_)) {
                ("end", "start")
            } else {
                ("start", "end")
            };
            let help = if unit.of_the_clock() {
                format!(
                    "write `to({to_time}, DateTime)` to count between the instants, midnight standing for the date"
                )
            } else {
                format!(
                    "write `to({to_date}, Date)` to count between the dates, or `to({to_time}, DateTime)` to count between the instants"
                )
            };
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`time_between` counts between two dates or two times, but `start` is {} and `end` is {}",
                        a.type_word(),
                        b.type_word()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(1), "not the type of `start`")
                .help(help),
            ));
        }
        _ => {
            return Err(internal(
                ctx,
                "two values that are not both dates or both times",
            ));
        }
    })
}

/// The run's clock, noted at each use (W0703), or an internal error for a run without one.
fn clock(ctx: &mut CallContext<'_>, function: &str) -> Result<i64, Fail> {
    ctx.files.now().ok_or_else(|| {
        fail(
            Diagnostic::error(
                "Z9001",
                format!("internal error: this is a bug in Zeff, not in your script (`{function}` was called in a run that has no clock)"),
            )
            .in_file(ctx.script)
            .primary(ctx.callee_span, "the call that failed"),
        )
    })
}

/// A reading by `function`, `today` or `now`, noted (W0703): the clock's, or under
/// `zeff run --replay` the value the recorded run read at this call, where it made one.
/// `shown` writes the value as the function gives it.
fn reading(
    ctx: &mut CallContext<'_>,
    function: &str,
    shown: fn(i64) -> String,
) -> Result<i64, Fail> {
    let (micros, said, help) = match ctx.files.replayed(function) {
        Replay::Recorded { micros, run } => (
            micros,
            "took the recorded value",
            format!("`--replay` gave the value the run {run} read, not the clock's"),
        ),
        Replay::Absent(why) => (
            clock(ctx, function)?,
            "read the clock",
            format!("the value depends on when the script runs. `--replay` had no value for this call: {why}"),
        ),
        Replay::NotAsked => (
            clock(ctx, function)?,
            "read the clock",
            "the value depends on when the script runs. `zeff run --replay` gives the call the value the last run read".to_string(),
        ),
    };
    let value = shown(micros);
    ctx.files.reading_made(function, &value);
    ctx.message(Diagnostic::note("W0703", format!("{function}() {said}: {value}")).help(help));
    Ok(micros)
}

/// `today()`: the clock's date.
fn today(ctx: &mut CallContext<'_>, _args: Args) -> Result<Value, Fail> {
    let micros = reading(ctx, "today", |micros| {
        format_iso_date(days_of_micros(micros))
    })?;
    Ok(Value::Date(days_of_micros(micros)))
}

/// `now()`: the clock's date and time, the machine's local wall-clock time with no zone.
fn now(ctx: &mut CallContext<'_>, _args: Args) -> Result<Value, Fail> {
    let micros = reading(ctx, "now", format_iso_datetime)?;
    Ok(Value::DateTime(micros))
}

/// A reading of the clock: no parameter, a value noted at each use.
fn clock_reading(
    name: &'static str,
    returns: &'static str,
    help: &'static str,
    body: zeff_core::runtime::Body,
) -> Function {
    Function {
        spec: FunctionSpec {
            name,
            package: "time",
            method: false,
            params: vec![],
            rest: None,
            returns,
            diagnostics: vec![DiagnosticDecl::new(
                "W0703",
                "the value was read from the clock and is noted, since it depends on when the script runs",
            )],
            help,
            accuracy: None,
        },
        body,
    }
}

/// A date part: one parameter, a Date or a DateTime, and an Int.
fn date_part(name: &'static str, help: &'static str, body: zeff_core::runtime::Body) -> Function {
    Function {
        spec: FunctionSpec {
            name,
            package: "time",
            method: false,
            params: vec![ParamSpec::required("d", "Date | DateTime")],
            rest: None,
            returns: "Int",
            diagnostics: vec![],
            help,
            accuracy: None,
        },
        body,
    }
}

/// A part of the time of day: `hour`, `minute`, `second`. They take a `DateTime` only, since a
/// `Date` has no time of day and midnight would be a guess.
fn time_part(name: &'static str, help: &'static str, body: zeff_core::runtime::Body) -> Function {
    Function {
        spec: FunctionSpec {
            name,
            package: "time",
            method: false,
            params: vec![ParamSpec::required("dt", "DateTime")],
            rest: None,
            returns: "Int",
            diagnostics: vec![],
            help,
            accuracy: None,
        },
        body,
    }
}

/// The functions of `time` in this release.
pub fn functions() -> Vec<Function> {
    vec![
        Function {
            spec: FunctionSpec {
                name: "date",
                package: "time",
                method: false,
                params: vec![
                    ParamSpec::required("s", "Str | Int"),
                    // The month and the day of the second form, `date(year, month, day)`: given
                    // by position after the year, the day 1 unless given.
                    ParamSpec {
                        name: "month",
                        ty: "Int",
                        default: Some("NA"),
                        option: false,
                    },
                    ParamSpec {
                        name: "day",
                        ty: "Int",
                        default: Some("1"),
                        option: false,
                    },
                    ParamSpec::option("format", "Str"),
                ],
                rest: None,
                returns: "Date",
                diagnostics: vec![
                    DiagnosticDecl::new(
                        "W0203",
                        "the text is not a date in ISO 8601 or in the format, or the year, month and day name no date, so the value is NA",
                    ),
                    DiagnosticDecl::new("Z0409", "format: is not a date format"),
                    DiagnosticDecl::new(
                        "Z0401",
                        "a month or a day is given beside text, or a year without a month",
                    ),
                    DiagnosticDecl::new("Z0410", "format: is given beside a year"),
                ],
                help: zeff_registry::help_page!("../help/date.md"),
                accuracy: None,
            },
            body: date,
        },
        Function {
            spec: FunctionSpec {
                name: "datetime",
                package: "time",
                method: false,
                params: vec![
                    ParamSpec::required("s", "Str | Int | Float"),
                    ParamSpec::option("format", "Str"),
                    ParamSpec::option("epoch", "seconds | milliseconds"),
                ],
                rest: None,
                returns: "DateTime",
                diagnostics: vec![
                    DiagnosticDecl::new(
                        "W0203",
                        "the text is not a date and time in ISO 8601 or in the format, or with epoch: the number lies outside years 1 to 9999, so the value is NA",
                    ),
                    DiagnosticDecl::new(
                        "W0702",
                        "the text had a zone offset, which was applied to reach UTC",
                    ),
                    DiagnosticDecl::new("Z0409", "format: is not a date format"),
                    DiagnosticDecl::new("Z0401", "s is a number without epoch:, or text with it"),
                    DiagnosticDecl::new("Z0410", "format: and epoch: are both given"),
                ],
                help: zeff_registry::help_page!("../help/datetime.md"),
                accuracy: None,
            },
            body: datetime,
        },
        date_part("year", zeff_registry::help_page!("../help/year.md"), year),
        date_part(
            "month",
            zeff_registry::help_page!("../help/month.md"),
            month,
        ),
        date_part("day", zeff_registry::help_page!("../help/day.md"), day),
        date_part(
            "weekday",
            zeff_registry::help_page!("../help/weekday.md"),
            weekday,
        ),
        date_part(
            "quarter",
            zeff_registry::help_page!("../help/quarter.md"),
            quarter,
        ),
        date_part("week", zeff_registry::help_page!("../help/week.md"), week),
        time_part("hour", zeff_registry::help_page!("../help/hour.md"), hour),
        time_part(
            "minute",
            zeff_registry::help_page!("../help/minute.md"),
            minute,
        ),
        time_part(
            "second",
            zeff_registry::help_page!("../help/second.md"),
            second,
        ),
        Function {
            spec: FunctionSpec {
                name: "start_of",
                package: "time",
                method: false,
                params: vec![
                    ParamSpec::required("d", "Date | DateTime"),
                    ParamSpec::required("unit", "hour | day | week | month | quarter | year"),
                ],
                rest: None,
                returns: "Same",
                diagnostics: vec![DiagnosticDecl::new(
                    "Z0401",
                    "unit is hour and d is a date, which has no time of day",
                )],
                help: zeff_registry::help_page!("../help/start_of.md"),
                accuracy: None,
            },
            body: start_of,
        },
        Function {
            spec: FunctionSpec {
                name: "add_time",
                package: "time",
                method: false,
                params: vec![
                    ParamSpec::required("d", "Date | DateTime"),
                    ParamSpec::required("n", "Int"),
                    ParamSpec::option_with_default("unit", "day | week | month | year", "day"),
                ],
                rest: None,
                returns: "Same",
                diagnostics: vec![DiagnosticDecl::new(
                    "W0203",
                    "the result lies outside years 1 to 9999, so it is NA",
                )],
                help: zeff_registry::help_page!("../help/add_time.md"),
                accuracy: None,
            },
            body: add_time,
        },
        Function {
            spec: FunctionSpec {
                name: "time_between",
                package: "time",
                method: false,
                params: vec![
                    ParamSpec::required("start", "Date | DateTime"),
                    ParamSpec::required("end", "Date | DateTime"),
                    ParamSpec::option_with_default(
                        "unit",
                        "second | minute | hour | day | week | month | year",
                        "day",
                    ),
                ],
                rest: None,
                returns: "Int",
                diagnostics: vec![DiagnosticDecl::new(
                    "Z0401",
                    "start and end are a date and a time, not two of one kind; or unit: is second, minute or hour and they are dates",
                )],
                help: zeff_registry::help_page!("../help/time_between.md"),
                accuracy: None,
            },
            body: time_between,
        },
        clock_reading(
            "today",
            "Date",
            zeff_registry::help_page!("../help/today.md"),
            today,
        ),
        clock_reading(
            "now",
            "DateTime",
            zeff_registry::help_page!("../help/now.md"),
            now,
        ),
    ]
}
