//! Compiles the runtime, which the `kariri` command carries inside it and puts
//! into every program.

use std::error::Error;
use std::path::Path;
use std::process::Command;

const SOURCE: &str = "runtime/src/lib.rs";
const LIBRARIES: &str = "native-static-libs:";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={SOURCE}");
    let output = Path::new(&std::env::var("OUT_DIR")?).join("runtime.a");
    let target = std::env::var("TARGET")?;
    // On Windows, `clang` puts the C library inside the program.
    let c_library = if target.contains("windows") {
        "target-feature=+crt-static"
    } else {
        "target-feature="
    };
    let compiled = Command::new(std::env::var("RUSTC")?)
        .args(["--crate-name", "kariri_runtime", "--edition", "2021"])
        .args(["--crate-type", "staticlib", "--print", "native-static-libs"])
        // `lto` leaves out the parts of Rust that the runtime does not use.
        .args(["-C", "opt-level=3", "-C", "panic=abort", "-C", "lto=fat"])
        .args(["-C", c_library, "--target", &target])
        .arg("-o")
        .arg(&output)
        .arg(SOURCE)
        .output()?;
    let messages = String::from_utf8_lossy(&compiled.stderr);
    if !compiled.status.success() {
        return Err(format!("the runtime does not compile:\n{messages}").into());
    }
    let libraries = messages
        .lines()
        .find_map(|line| line.split_once(LIBRARIES))
        .ok_or("rustc did not list the libraries of the runtime")?
        .1;
    println!("cargo:rustc-env=KARIRI_RUNTIME={}", output.display());
    println!("cargo:rustc-env=KARIRI_LIBRARIES={}", libraries.trim());
    Ok(())
}
