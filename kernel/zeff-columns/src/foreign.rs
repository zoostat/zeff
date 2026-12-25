//! A column of an Arrow file another tool wrote, as a Zeff column (Language Reference, section
//! 6.1: Parquet and Arrow files are read "whether Zeff or another Arrow tool wrote the file").
//!
//! Arrow has many more types than Zeff computes on. R writes a whole number as 32 bits, a
//! factor as a dictionary with 8-bit codes, a `difftime` as a duration in seconds. Each such
//! type is brought here to the one storage its Zeff type keeps, so that everything after the
//! reader sees the seven computable types and the opaque kinds of section 4.3 and nothing else:
//!
//! | In the file | In Zeff |
//! | --- | --- |
//! | a boolean | Bool |
//! | a whole number of any width, signed or not | Int (a value beyond 64 signed bits is refused) |
//! | a decimal number of 16, 32 or 64 bits | Float, `NaN` as `NA` |
//! | a fixed-point decimal | Float, the nearest one, said in a note |
//! | text of any layout | Str |
//! | a date in days or milliseconds | Date |
//! | a timestamp of any unit, with a zone or none | DateTime: the instant, to the microsecond |
//! | a time of day | Str, as `09:30:00`, said in a note |
//! | a dictionary of text | Category, its levels in the dictionary's order |
//! | a dictionary of anything else | the type of its values |
//! | a list of any layout | List (opaque) |
//! | a struct | Record (opaque) |
//! | binary of any layout | Bytes (opaque) |
//! | a duration of any unit | Duration (opaque), in microseconds |
//! | a column of nothing | Str, every value `NA`, as an empty column of a text file |
//!
//! Anything else (a map, a union, an interval of months) has no type in Zeff and is refused by
//! name. Nothing is changed without being reported: what a conversion did to the values is
//! returned as a list of [`Change`], which the reader turns into notes.

use crate::column::{Column, ColumnType};
use crate::declaration::Opaque;
use arrow_array::cast::AsArray;
use arrow_array::types::{
    Date64Type, Decimal128Type, DurationMicrosecondType, DurationMillisecondType,
    DurationNanosecondType, DurationSecondType, Float16Type, Float32Type, Float64Type, Int8Type,
    Int16Type, Int32Type, Time32MillisecondType, Time32SecondType, Time64MicrosecondType,
    Time64NanosecondType, TimestampMicrosecondType, TimestampMillisecondType,
    TimestampNanosecondType, TimestampSecondType, UInt8Type, UInt16Type, UInt32Type, UInt64Type,
};
use arrow_array::{Array, ArrayRef, ArrowPrimitiveType};
use arrow_schema::{DataType, TimeUnit};
use std::collections::HashMap;

/// What reading a column did to its values, for the reader to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// So many `NaN` were read as `NA` (section 4.1).
    NanAsNa(usize),
    /// The timestamps carry this time zone. The instants are kept and shown in UTC.
    TimeZone(String),
    /// So many timestamps or durations were finer than a microsecond and were cut to it.
    FinerThanMicroseconds(usize),
    /// A fixed-point decimal was read as Float.
    DecimalAsFloat,
    /// A time of day was read as text.
    TimeOfDayAsText,
    /// The file keeps the values of a category without its levels, as a Parquet file does
    /// where the writer made no dictionary. The levels are the values met, in the order met.
    LevelsNotKept,
}

/// Why a column of another tool's file is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForeignError {
    /// The Arrow type, as Arrow writes it, has no type in Zeff.
    NoType(String),
    /// A value is outside what the Zeff type holds: its row from 0, the value and the type.
    OutOfRange {
        row: usize,
        value: String,
        ty: &'static str,
    },
}

impl std::fmt::Display for ForeignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ForeignError::NoType(found) => write!(f, "Zeff has no type for {found}"),
            ForeignError::OutOfRange { row, value, ty } => {
                write!(f, "row {} holds {value}, which no {ty} holds", row + 1)
            }
        }
    }
}

/// The Zeff type a column of this Arrow type is read as, or `None` where there is none. It is
/// what [`column_from`] gives, known from the schema alone.
pub fn type_of(ty: &DataType) -> Option<ColumnType> {
    Some(match ty {
        DataType::Boolean => ColumnType::Bool,
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64 => ColumnType::Int,
        DataType::Float16 | DataType::Float32 | DataType::Float64 | DataType::Decimal128(_, _) => {
            ColumnType::Float
        }
        DataType::Null
        | DataType::Utf8
        | DataType::LargeUtf8
        | DataType::Utf8View
        | DataType::Time32(_)
        | DataType::Time64(_) => ColumnType::Str,
        DataType::Date32 | DataType::Date64 => ColumnType::Date,
        DataType::Timestamp(_, _) => ColumnType::DateTime,
        DataType::Dictionary(_, values) => {
            if is_text(values) {
                ColumnType::Category
            } else {
                type_of(values)?
            }
        }
        DataType::List(_) | DataType::LargeList(_) | DataType::FixedSizeList(_, _) => {
            ColumnType::Opaque(Opaque::List)
        }
        DataType::Struct(_) => ColumnType::Opaque(Opaque::Record),
        DataType::Binary
        | DataType::LargeBinary
        | DataType::BinaryView
        | DataType::FixedSizeBinary(_) => ColumnType::Opaque(Opaque::Bytes),
        DataType::Duration(_) => ColumnType::Opaque(Opaque::Duration),
        _ => return None,
    })
}

fn is_text(ty: &DataType) -> bool {
    matches!(
        ty,
        DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View
    )
}

/// The values of a text array of any layout, or `None` for an array that is not text.
fn texts(array: &dyn Array) -> Option<Vec<Option<&str>>> {
    if let Some(a) = array.as_string_opt::<i32>() {
        Some(a.iter().collect())
    } else if let Some(a) = array.as_string_opt::<i64>() {
        Some(a.iter().collect())
    } else {
        array.as_string_view_opt().map(|a| a.iter().collect())
    }
}

/// A column of whole numbers from a primitive array of a narrower type.
fn ints<T>(array: &ArrayRef) -> Column
where
    T: ArrowPrimitiveType,
    i64: From<T::Native>,
{
    Column::ints(array.as_primitive::<T>().iter().map(|v| v.map(i64::from)))
}

/// A count of a unit as microseconds: seconds and milliseconds multiplied, which can pass the
/// range, and nanoseconds cut to the microsecond below, which loses digits. The second value
/// counts the values that lost some.
fn to_micros(
    values: impl Iterator<Item = Option<i64>>,
    unit: TimeUnit,
    ty: &'static str,
) -> Result<(Vec<Option<i64>>, usize), ForeignError> {
    let mut cut = 0;
    let mut out = Vec::new();
    for (row, value) in values.enumerate() {
        out.push(match value {
            None => None,
            Some(v) => Some(match unit {
                TimeUnit::Microsecond => v,
                TimeUnit::Nanosecond => {
                    if v.rem_euclid(1000) != 0 {
                        cut += 1;
                    }
                    v.div_euclid(1000)
                }
                TimeUnit::Second | TimeUnit::Millisecond => {
                    let (factor, name) = if unit == TimeUnit::Second {
                        (1_000_000, "s")
                    } else {
                        (1000, "ms")
                    };
                    v.checked_mul(factor)
                        .ok_or_else(|| ForeignError::OutOfRange {
                            row,
                            value: format!("{v} {name}"),
                            ty,
                        })?
                }
            }),
        });
    }
    Ok((out, cut))
}

/// The values of a timestamp or duration array of any unit.
fn unit_values(array: &ArrayRef, unit: TimeUnit, duration: bool) -> Vec<Option<i64>> {
    match (duration, unit) {
        (false, TimeUnit::Second) => array.as_primitive::<TimestampSecondType>().iter().collect(),
        (false, TimeUnit::Millisecond) => array
            .as_primitive::<TimestampMillisecondType>()
            .iter()
            .collect(),
        (false, TimeUnit::Microsecond) => array
            .as_primitive::<TimestampMicrosecondType>()
            .iter()
            .collect(),
        (false, TimeUnit::Nanosecond) => array
            .as_primitive::<TimestampNanosecondType>()
            .iter()
            .collect(),
        (true, TimeUnit::Second) => array.as_primitive::<DurationSecondType>().iter().collect(),
        (true, TimeUnit::Millisecond) => array
            .as_primitive::<DurationMillisecondType>()
            .iter()
            .collect(),
        (true, TimeUnit::Microsecond) => array
            .as_primitive::<DurationMicrosecondType>()
            .iter()
            .collect(),
        (true, TimeUnit::Nanosecond) => array
            .as_primitive::<DurationNanosecondType>()
            .iter()
            .collect(),
    }
}

/// Whether a zone's name says UTC, so that nothing about it need be said.
fn is_utc(zone: &str) -> bool {
    matches!(
        zone.to_ascii_lowercase().as_str(),
        "utc" | "etc/utc" | "z" | "+00:00" | "-00:00" | "gmt" | "etc/gmt" | "uct" | "etc/uct"
    )
}

/// A time of day as text: `09:30:00`, with the fraction of a second the value has and no more.
/// `units` is how many of the value make a second.
fn time_text(value: i64, units: i64) -> String {
    let seconds = value.div_euclid(units);
    let fraction = value.rem_euclid(units);
    let mut text = format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60
    );
    if fraction != 0 {
        let width = units.ilog10() as usize;
        let digits = format!("{fraction:0width$}");
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    text
}

/// A fixed-point decimal as the nearest Float: the digits are written with their point and
/// read as text, which rounds correctly whatever the number of digits.
fn decimal_value(value: i128, scale: i8) -> f64 {
    let digits = value.unsigned_abs().to_string();
    let sign = if value < 0 { "-" } else { "" };
    let text = if scale <= 0 {
        format!(
            "{sign}{digits}{}",
            "0".repeat(usize::from(scale.unsigned_abs()))
        )
    } else {
        let scale = usize::from(scale.unsigned_abs());
        let padded = format!("{digits:0>width$}", width = scale + 1);
        let (whole, fraction) = padded.split_at(padded.len() - scale);
        format!("{sign}{whole}.{fraction}")
    };
    text.parse().expect("digits with a point are a number")
}

/// The Zeff column of an array of another tool's file, with what the conversion changed.
/// `ordered` is the flag of a dictionary field, which Arrow keeps beside the type.
pub fn column_from(array: &ArrayRef, ordered: bool) -> Result<(Column, Vec<Change>), ForeignError> {
    let mut changes = Vec::new();
    let exact = |ty: ColumnType| {
        Column::from_arrow(array.clone(), ty)
            .map_err(|_| ForeignError::NoType(array.data_type().to_string()))
    };
    let column = match array.data_type() {
        DataType::Null => Column::missing(ColumnType::Str, array.len()),
        DataType::Boolean => exact(ColumnType::Bool)?,
        DataType::Int64 => exact(ColumnType::Int)?,
        DataType::Int8 => ints::<Int8Type>(array),
        DataType::Int16 => ints::<Int16Type>(array),
        DataType::Int32 => ints::<Int32Type>(array),
        DataType::UInt8 => ints::<UInt8Type>(array),
        DataType::UInt16 => ints::<UInt16Type>(array),
        DataType::UInt32 => ints::<UInt32Type>(array),
        DataType::UInt64 => {
            let mut values = Vec::with_capacity(array.len());
            for (row, value) in array.as_primitive::<UInt64Type>().iter().enumerate() {
                values.push(match value {
                    None => None,
                    Some(v) => Some(i64::try_from(v).map_err(|_| ForeignError::OutOfRange {
                        row,
                        value: v.to_string(),
                        ty: "Int",
                    })?),
                });
            }
            Column::ints(values)
        }
        DataType::Float16 | DataType::Float32 | DataType::Float64 => {
            let values: Vec<Option<f64>> = match array.data_type() {
                DataType::Float16 => array
                    .as_primitive::<Float16Type>()
                    .iter()
                    .map(|v| v.map(|x| x.to_f64()))
                    .collect(),
                DataType::Float32 => array
                    .as_primitive::<Float32Type>()
                    .iter()
                    .map(|v| v.map(f64::from))
                    .collect(),
                _ => array.as_primitive::<Float64Type>().iter().collect(),
            };
            let (column, nan) = Column::floats(values);
            if nan > 0 {
                changes.push(Change::NanAsNa(nan));
            }
            column
        }
        DataType::Decimal128(_, scale) => {
            changes.push(Change::DecimalAsFloat);
            let values = array.as_primitive::<Decimal128Type>();
            Column::floats(values.iter().map(|v| v.map(|x| decimal_value(x, *scale)))).0
        }
        DataType::Utf8 | DataType::LargeUtf8 => exact(ColumnType::Str)?,
        DataType::Utf8View => Column::strs(array.as_string_view().iter()),
        DataType::Date32 => exact(ColumnType::Date)?,
        DataType::Date64 => {
            let mut days = Vec::with_capacity(array.len());
            for (row, value) in array.as_primitive::<Date64Type>().iter().enumerate() {
                days.push(match value {
                    None => None,
                    Some(ms) => Some(i32::try_from(ms.div_euclid(86_400_000)).map_err(|_| {
                        ForeignError::OutOfRange {
                            row,
                            value: format!("{ms} ms"),
                            ty: "Date",
                        }
                    })?),
                });
            }
            Column::dates(days)
        }
        DataType::Timestamp(unit, zone) => {
            let values = unit_values(array, *unit, false).into_iter();
            let (micros, cut) = to_micros(values, *unit, "DateTime")?;
            if let Some(zone) = zone
                && !is_utc(zone)
            {
                changes.push(Change::TimeZone(zone.to_string()));
            }
            if cut > 0 {
                changes.push(Change::FinerThanMicroseconds(cut));
            }
            Column::datetimes(micros)
        }
        DataType::Time32(unit) | DataType::Time64(unit) => {
            changes.push(Change::TimeOfDayAsText);
            let (values, units): (Vec<Option<i64>>, i64) = match unit {
                TimeUnit::Second => (
                    array
                        .as_primitive::<Time32SecondType>()
                        .iter()
                        .map(|v| v.map(i64::from))
                        .collect(),
                    1,
                ),
                TimeUnit::Millisecond => (
                    array
                        .as_primitive::<Time32MillisecondType>()
                        .iter()
                        .map(|v| v.map(i64::from))
                        .collect(),
                    1000,
                ),
                TimeUnit::Microsecond => (
                    array
                        .as_primitive::<Time64MicrosecondType>()
                        .iter()
                        .collect(),
                    1_000_000,
                ),
                TimeUnit::Nanosecond => (
                    array
                        .as_primitive::<Time64NanosecondType>()
                        .iter()
                        .collect(),
                    1_000_000_000,
                ),
            };
            Column::strs(values.into_iter().map(|v| v.map(|x| time_text(x, units))))
        }
        DataType::Duration(unit) => {
            let values = unit_values(array, *unit, true).into_iter();
            let (micros, cut) = to_micros(values, *unit, "Duration")?;
            if cut > 0 {
                changes.push(Change::FinerThanMicroseconds(cut));
            }
            Column::durations(micros)
        }
        DataType::Dictionary(_, _) => {
            let dictionary = array
                .as_any_dictionary_opt()
                .ok_or_else(|| ForeignError::NoType(array.data_type().to_string()))?;
            match texts(dictionary.values().as_ref()) {
                Some(labels) => {
                    // The levels are the dictionary's values in its order. Arrow allows a value
                    // twice and a missing one. A category has each level once, and `NA` is no
                    // level.
                    let mut levels: Vec<String> = Vec::new();
                    let mut code_of: HashMap<&str, i32> = HashMap::new();
                    let codes: Vec<Option<i32>> = labels
                        .iter()
                        .map(|label| {
                            label.map(|label| {
                                *code_of.entry(label).or_insert_with(|| {
                                    levels.push(label.to_string());
                                    (levels.len() - 1) as i32
                                })
                            })
                        })
                        .collect();
                    let keys = dictionary.keys();
                    // A dictionary of no values has no place to give for a row, and every
                    // row of such a column is missing.
                    let positions = if codes.is_empty() {
                        Vec::new()
                    } else {
                        dictionary.normalized_keys()
                    };
                    let values = (0..array.len()).map(|row| {
                        (!keys.is_null(row) && !codes.is_empty())
                            .then(|| codes[positions[row]])
                            .flatten()
                    });
                    Column::categories(levels, values)
                        .map_err(|_| ForeignError::NoType(array.data_type().to_string()))?
                        .with_ordered(ordered)
                }
                None => {
                    let values = arrow_select::take::take(
                        dictionary.values().as_ref(),
                        dictionary.keys(),
                        None,
                    )
                    .map_err(|_| ForeignError::NoType(array.data_type().to_string()))?;
                    return column_from(&values, false);
                }
            }
        }
        DataType::List(_) | DataType::LargeList(_) | DataType::FixedSizeList(_, _) => {
            exact(ColumnType::Opaque(Opaque::List))?
        }
        DataType::Struct(_) => exact(ColumnType::Opaque(Opaque::Record))?,
        DataType::Binary | DataType::LargeBinary => exact(ColumnType::Opaque(Opaque::Bytes))?,
        DataType::BinaryView => Column::bytes(array.as_binary_view().iter()),
        DataType::FixedSizeBinary(_) => Column::bytes(array.as_fixed_size_binary().iter()),
        other => return Err(ForeignError::NoType(other.to_string())),
    };
    Ok((column, changes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_of_day_is_written_with_the_fraction_it_has() {
        assert_eq!(time_text(34_200, 1), "09:30:00");
        assert_eq!(time_text(0, 1), "00:00:00");
        assert_eq!(time_text(86_399, 1), "23:59:59");
        assert_eq!(time_text(34_200_500, 1000), "09:30:00.5");
        assert_eq!(time_text(34_200_000_001, 1_000_000), "09:30:00.000001");
        assert_eq!(time_text(1, 1_000_000_000), "00:00:00.000000001");
        assert_eq!(time_text(61_000_000_000, 1_000_000_000), "00:01:01");
    }

    #[test]
    fn a_column_that_cannot_be_read_says_why() {
        assert_eq!(
            ForeignError::NoType("a list of structs".to_owned()).to_string(),
            "Zeff has no type for a list of structs"
        );
        assert_eq!(
            ForeignError::OutOfRange {
                row: 4,
                value: "18446744073709551615".to_owned(),
                ty: "Int",
            }
            .to_string(),
            "row 5 holds 18446744073709551615, which no Int holds"
        );
    }

    #[test]
    fn a_decimal_is_the_nearest_float() {
        assert_eq!(decimal_value(12_345, 2), 123.45);
        assert_eq!(decimal_value(-5, 3), -0.005);
        assert_eq!(decimal_value(0, 4), 0.0);
        // Zero has no sign, whatever its scale.
        assert!(decimal_value(0, 4).is_sign_positive());
        assert!(decimal_value(0, 0).is_sign_positive());
        assert!(decimal_value(0, -3).is_sign_positive());
        assert_eq!(decimal_value(7, 0), 7.0);
        assert_eq!(decimal_value(7, -2), 700.0);
        assert_eq!(decimal_value(1, 1), 0.1);
        // Thirty-eight digits, more than a Float holds: the nearest one.
        let large = 12_345_678_901_234_567_890_123_456_789_012_345_678_i128;
        assert_eq!(decimal_value(large, 10), 1.234_567_890_123_456_8e27);
    }

    #[test]
    fn the_names_of_utc_are_known() {
        for zone in ["UTC", "utc", "Etc/UTC", "Z", "+00:00", "GMT"] {
            assert!(is_utc(zone), "{zone}");
        }
        for zone in ["Europe/Paris", "+01:00", "America/New_York", ""] {
            assert!(!is_utc(zone), "{zone}");
        }
    }
}
