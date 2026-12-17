//! The identity of an opaque value (Language Reference, section 4.3, rule 2: an opaque column
//! is kept through `distinct` "by identity"). Two opaque values are the same when what they
//! hold is the same: a list its items in their order, a record its fields, binary data its
//! bytes, a span its length, each item by the identity of section 3.7 (`NA` with `NA`, `-0.0`
//! with `0.0`). The layout of the storage does not count: a list read from a file of 32-bit
//! offsets is the same as one built with 64-bit offsets.
//!
//! [`identity_bytes`] writes a value as bytes such that two values of one column are the same
//! exactly when their bytes are. The bytes are compared and never stored.

use arrow_array::cast::AsArray;
use arrow_array::types::{Float16Type, Float32Type, Float64Type};
use arrow_array::{Array, downcast_dictionary_array, downcast_primitive_array};
use arrow_buffer::{ArrowNativeType, ToByteSlice};
use arrow_schema::DataType;

/// The marks that keep the bytes of one value from being read as another's.
const MISSING: u8 = 0;
const PRESENT: u8 = 1;

/// Appends the identity of the value at `row` of `array` to `out`. `false` where the array is
/// of a layout with no identity here (a union, a run-end encoded array, a list view); `out` is
/// then of no use.
pub fn identity_bytes(array: &dyn Array, row: usize, out: &mut Vec<u8>) -> bool {
    if array.is_null(row) {
        out.push(MISSING);
        return true;
    }
    let length = |n: usize, out: &mut Vec<u8>| out.extend_from_slice(&(n as u64).to_le_bytes());
    let bytes = |value: &[u8], out: &mut Vec<u8>| {
        out.push(PRESENT);
        length(value.len(), out);
        out.extend_from_slice(value);
    };
    // The items `from..to` of a list's values, each by its own identity.
    let items = |values: &dyn Array, from: usize, to: usize, out: &mut Vec<u8>| {
        out.push(PRESENT);
        length(to - from, out);
        (from..to).all(|item| identity_bytes(values, item, out))
    };
    match array.data_type() {
        DataType::Null => out.push(MISSING),
        DataType::Boolean => {
            out.push(PRESENT);
            out.push(u8::from(array.as_boolean().value(row)));
        }
        // A float by its value: one zero, and one not-a-number.
        DataType::Float64 => {
            let x = array.as_primitive::<Float64Type>().value(row);
            let x = if x == 0.0 {
                0.0
            } else if x.is_nan() {
                f64::NAN
            } else {
                x
            };
            out.push(PRESENT);
            out.extend_from_slice(&x.to_bits().to_le_bytes());
        }
        DataType::Float32 => {
            let x = array.as_primitive::<Float32Type>().value(row);
            let x = if x == 0.0 {
                0.0
            } else if x.is_nan() {
                f32::NAN
            } else {
                x
            };
            out.push(PRESENT);
            out.extend_from_slice(&x.to_bits().to_le_bytes());
        }
        DataType::Float16 => {
            let x = f64::from(array.as_primitive::<Float16Type>().value(row));
            let x = if x == 0.0 {
                0.0
            } else if x.is_nan() {
                f64::NAN
            } else {
                x
            };
            out.push(PRESENT);
            out.extend_from_slice(&x.to_bits().to_le_bytes());
        }
        DataType::Utf8 => bytes(array.as_string::<i32>().value(row).as_bytes(), out),
        DataType::LargeUtf8 => bytes(array.as_string::<i64>().value(row).as_bytes(), out),
        DataType::Utf8View => bytes(array.as_string_view().value(row).as_bytes(), out),
        DataType::Binary => bytes(array.as_binary::<i32>().value(row), out),
        DataType::LargeBinary => bytes(array.as_binary::<i64>().value(row), out),
        DataType::BinaryView => bytes(array.as_binary_view().value(row), out),
        DataType::FixedSizeBinary(_) => bytes(array.as_fixed_size_binary().value(row), out),
        DataType::List(_) => {
            let list = array.as_list::<i32>();
            let offsets = list.value_offsets();
            return items(
                list.values().as_ref(),
                offsets[row].as_usize(),
                offsets[row + 1].as_usize(),
                out,
            );
        }
        DataType::LargeList(_) => {
            let list = array.as_list::<i64>();
            let offsets = list.value_offsets();
            return items(
                list.values().as_ref(),
                offsets[row].as_usize(),
                offsets[row + 1].as_usize(),
                out,
            );
        }
        DataType::FixedSizeList(_, size) => {
            let list = array.as_fixed_size_list();
            let size = *size as usize;
            return items(list.values().as_ref(), row * size, (row + 1) * size, out);
        }
        DataType::Map(_, _) => {
            let map = array.as_map();
            let offsets = map.value_offsets();
            return items(
                map.entries(),
                offsets[row].as_usize(),
                offsets[row + 1].as_usize(),
                out,
            );
        }
        DataType::Struct(_) => {
            out.push(PRESENT);
            return array
                .as_struct()
                .columns()
                .iter()
                .all(|field| identity_bytes(field.as_ref(), row, out));
        }
        DataType::Dictionary(_, _) => {
            return downcast_dictionary_array!(
                array => identity_bytes(array.values().as_ref(), array.keys().value(row).as_usize(), out),
                _ => false
            );
        }
        _ => {
            return downcast_primitive_array!(
                array => {
                    out.push(PRESENT);
                    out.extend_from_slice(array.value(row).to_byte_slice());
                    true
                }
                _ => false
            );
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow_array::builder::{Int32Builder, ListBuilder};
    use arrow_array::types::Int64Type;
    use arrow_array::{
        ArrayRef, BinaryArray, DictionaryArray, Float64Array, Int64Array, LargeListArray,
        StringArray, StructArray,
    };
    use std::sync::Arc;

    fn id(array: &dyn Array, row: usize) -> Vec<u8> {
        let mut out = Vec::new();
        assert!(identity_bytes(array, row, &mut out));
        out
    }

    #[test]
    fn a_list_is_its_items_in_order_and_missing_is_not_empty() {
        let lists = LargeListArray::from_iter_primitive::<Int64Type, _, _>([
            Some(vec![Some(1), Some(2)]),
            Some(vec![Some(1), Some(2)]),
            Some(vec![Some(2), Some(1)]),
            Some(vec![]),
            None,
            Some(vec![None]),
            Some(vec![Some(0)]),
            None,
        ]);
        assert_eq!(id(&lists, 0), id(&lists, 1));
        assert_ne!(id(&lists, 0), id(&lists, 2));
        assert_ne!(id(&lists, 3), id(&lists, 4));
        assert_ne!(id(&lists, 5), id(&lists, 6));
        assert_ne!(id(&lists, 3), id(&lists, 5));
        assert_eq!(id(&lists, 4), id(&lists, 7));
    }

    #[test]
    fn the_layout_of_the_storage_does_not_count() {
        // The same lists with 32-bit offsets, and cut from a longer array.
        let wide = LargeListArray::from_iter_primitive::<Int64Type, _, _>([
            Some(vec![Some(7), None]),
            Some(vec![Some(1)]),
        ]);
        let mut narrow = ListBuilder::new(Int32Builder::new());
        narrow.values().append_value(9);
        narrow.append(true);
        narrow.values().append_value(1);
        narrow.append(true);
        let narrow = narrow.finish();
        let cut = narrow.slice(1, 1);
        // Items of another width are another column, so only the shape is compared here.
        assert_eq!(id(&cut, 0), id(&narrow, 1));
        assert_eq!(id(&wide.slice(1, 1), 0), id(&wide, 1));
        // A dictionary is its values.
        let plain = StringArray::from(vec![Some("a"), None, Some("b"), Some("a")]);
        let packed: DictionaryArray<arrow_array::types::Int8Type> =
            vec![Some("a"), None, Some("b"), Some("a")]
                .into_iter()
                .collect();
        for row in 0..4 {
            assert_eq!(id(&plain, row), id(&packed, row), "row {row}");
        }
    }

    #[test]
    fn floats_are_compared_by_value_and_bytes_by_content() {
        let x = Float64Array::from(vec![0.0, -0.0, f64::NAN, -f64::NAN, 1.0]);
        assert_eq!(id(&x, 0), id(&x, 1));
        assert_eq!(id(&x, 2), id(&x, 3));
        assert_ne!(id(&x, 0), id(&x, 4));
        let b = BinaryArray::from(vec![Some(&b"ab"[..]), Some(b""), None, Some(b"ab")]);
        assert_eq!(id(&b, 0), id(&b, 3));
        assert_ne!(id(&b, 1), id(&b, 2));
    }

    #[test]
    fn a_record_is_its_fields_and_no_two_values_share_their_bytes() {
        let n: ArrayRef = Arc::new(Int64Array::from(vec![Some(1), Some(1), None, Some(1)]));
        let w: ArrayRef = Arc::new(StringArray::from(vec![
            Some("a"),
            Some("a"),
            Some("a"),
            None,
        ]));
        let records = StructArray::from(vec![
            (
                Arc::new(arrow_schema::Field::new("n", DataType::Int64, true)),
                n,
            ),
            (
                Arc::new(arrow_schema::Field::new("w", DataType::Utf8, true)),
                w,
            ),
        ]);
        assert_eq!(id(&records, 0), id(&records, 1));
        assert_ne!(id(&records, 0), id(&records, 2));
        assert_ne!(id(&records, 0), id(&records, 3));
        assert_ne!(id(&records, 2), id(&records, 3));
        // Two texts side by side are not one longer text: `["ab", ""]` against `["a", "b"]`.
        let left = LargeListArray::new(
            Arc::new(arrow_schema::Field::new("item", DataType::Utf8, true)),
            arrow_buffer::OffsetBuffer::new(vec![0i64, 2, 4].into()),
            Arc::new(StringArray::from(vec!["ab", "", "a", "b"])),
            None,
        );
        assert_ne!(id(&left, 0), id(&left, 1));
    }
}
