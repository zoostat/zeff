//! The readers' file of the browser's build (Engine and Project Specification, section 2.1,
//! the WebAssembly row; risk R4; release 0.11.0, step 19b).
//!
//! The engine a browser is sent leaves the heavy readers of `import` out. They are this crate,
//! built for WebAssembly as a file of its own, which a host fetches the first time a file of
//! such a format is imported. Everything it does is `zeff_columns::readers::answer`: it is
//! given a question of the engine and the bytes of a file, and gives the answer.
//!
//! The file needs nothing of its host, so it is not passed through `wasm-bindgen` and has no
//! script beside it. A host speaks to it through three functions and its memory:
//!
//! 1. `zeff_readers_request(question, file)` makes room for a question of so many bytes and a
//!    file of so many, and gives the place. The host writes the question there and the file
//!    after it.
//! 2. `zeff_readers_answer()` answers, and gives the place of the answer: its length in four
//!    bytes, the low byte first, and then the answer. It stands until the next request.
//! 3. `zeff_readers_stopped()` is 1 where a reader stopped on what a file holds. The host
//!    asks it when an answer ended the instance, and then starts a new one.
//!
//! The file carries the mark of its build in a section of its own, `zeff_readers_mark`, which
//! the engine reads before a host starts the file (`zeff_engine::readers_file`).
//!
//! Naming a function for a host and naming a section are both marked `unsafe` by the language,
//! which the rest of the workspace denies. The permission is given here for those two things
//! (docs/decisions.md). No block of this crate is unsafe: the host writes into the memory, and
//! this side only ever hands out places in buffers it owns.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

/// The question and the file of the request in hand, one after the other, and where the file
/// begins.
static REQUEST: Mutex<(Vec<u8>, usize)> = Mutex::new((Vec::new(), 0));

/// The answer in hand: its length in four bytes, then the answer.
static ANSWER: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Whether a reader stopped. The hook below sets it before the instance ends.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// The mark of this build, where the engine finds it without starting the file.
#[cfg(target_arch = "wasm32")]
#[unsafe(link_section = "zeff_readers_mark")]
#[used]
pub static MARK: [u8; 32] = mark();

/// The mark as the bytes of its 32 digits.
pub const fn mark() -> [u8; 32] {
    let digits = zeff_columns::readers::MARK.as_bytes();
    let mut mark = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        mark[i] = digits[i];
        i += 1;
    }
    mark
}

/// Make room for a request, and give the place a host writes it to.
#[unsafe(no_mangle)]
pub extern "C" fn zeff_readers_request(question: usize, file: usize) -> *mut u8 {
    let mut request = REQUEST.lock().unwrap_or_else(PoisonError::into_inner);
    request.0.clear();
    request.0.resize(question.saturating_add(file), 0);
    request.1 = question;
    request.0.as_mut_ptr()
}

/// Answer the request in hand, and give the place of the answer.
#[unsafe(no_mangle)]
pub extern "C" fn zeff_readers_answer() -> *const u8 {
    // A stop ends the instance, where nothing is unwound. The host learns of it from the flag.
    std::panic::set_hook(Box::new(|_| STOPPED.store(true, Ordering::SeqCst)));
    let mut request = REQUEST.lock().unwrap_or_else(PoisonError::into_inner);
    let (question, file) = request.0.split_at(request.1.min(request.0.len()));
    let reply = zeff_columns::readers::answer(question, file);
    // The file is not needed again, and may be large.
    *request = (Vec::new(), 0);
    let mut answer = ANSWER.lock().unwrap_or_else(PoisonError::into_inner);
    answer.clear();
    answer.extend_from_slice(&(reply.len() as u32).to_le_bytes());
    answer.extend_from_slice(&reply);
    answer.as_ptr()
}

/// Whether a reader stopped on what a file holds: 1 where it did, 0 where it did not.
#[unsafe(no_mangle)]
pub extern "C" fn zeff_readers_stopped() -> u32 {
    u32::from(STOPPED.load(Ordering::SeqCst))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_mark_is_the_build_script_s() {
        let mark = super::mark();
        assert_eq!(mark, zeff_columns::readers::MARK.as_bytes());
        assert!(mark.iter().all(u8::is_ascii_hexdigit));
    }
}
