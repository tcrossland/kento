//! An original, which kento never trusts: any bytes must be decoded or refused with an `Error`, within the size
//! limits, and never panic.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = kento::decode::decode(data);
});
