//! How the integration tests start `kento`: the binary Cargo built for this machine, or, with `KENTO_WASM` set to
//! the path of a `kento.wasm` built for `wasm32-wasip2`, that module under `wasmtime`, granted the crate's
//! directory and the tests' scratch space at the same paths. The tests then hold the Wasm build to the same hashes
//! and expected files as the native one.

use std::process::{Command, Output};

/// `kento` run with `args`, to the end.
pub fn kento<A: AsRef<std::ffi::OsStr>>(args: &[A]) -> Output {
    let mut command = match std::env::var_os("KENTO_WASM") {
        Some(wasm) => {
            let mut command = Command::new("wasmtime");
            command.arg("run");
            for dir in [env!("CARGO_MANIFEST_DIR"), env!("CARGO_TARGET_TMPDIR")] {
                command.arg("--dir").arg(format!("{dir}::{dir}"));
            }
            command.arg(wasm);
            command
        }
        None => Command::new(env!("CARGO_BIN_EXE_kento")),
    };
    command.args(args).output().unwrap()
}

/// Whether `kento` runs under `wasmtime`.
#[allow(dead_code)] // not every test file asks
pub fn in_wasm() -> bool {
    std::env::var_os("KENTO_WASM").is_some()
}
