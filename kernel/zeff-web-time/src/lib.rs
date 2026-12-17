//! The standard library's time types, under the name of the crate `web-time` (release 0.11.0,
//! step 21b).
//!
//! The container reader of `.xls` workbooks names its timestamps with that crate's types. On
//! the web that crate reaches the browser's clock through JavaScript, and the readers' file of
//! the browser's build is pure WebAssembly, with nothing to call. Reading a workbook turns the
//! stored timestamps into these types and never asks for the time, so the standard library's
//! own types serve. They are the same types the crate gives on every other target.

pub use std::time::{Duration, Instant, SystemTime, SystemTimeError, UNIX_EPOCH};
