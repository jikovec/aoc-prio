//! Records the compiler selected by Cargo for benchmark provenance.

use std::{env, error::Error, io, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=RUSTC");
    let compiler =
        env::var_os("RUSTC").ok_or_else(|| io::Error::other("Cargo did not set RUSTC"))?;
    let output = Command::new(compiler).arg("--version").output()?;
    if !output.status.success() {
        return Err(io::Error::other("Cargo's Rust compiler did not report its version").into());
    }
    let output = String::from_utf8(output.stdout)?;
    let version = output
        .strip_prefix("rustc ")
        .and_then(|text| text.split_whitespace().next())
        .filter(|value| {
            value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        })
        .ok_or_else(|| io::Error::other("unexpected rustc --version output"))?;
    println!("cargo::rustc-env=AOC_RUSTC_VERSION={version}");
    Ok(())
}
