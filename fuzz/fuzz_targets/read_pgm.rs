//! A grid, which `kento curves` trusts no more than an original: any bytes must be read or refused with an
//! `Error`, and never panic.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = kento::netpbm::read_pgm("grid", data.to_vec());
});
