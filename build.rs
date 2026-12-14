use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=src/kernel/drivers/uart.c");
    println!("cargo:rerun-if-env-changed=CC");

    if env::var("TARGET").as_deref() != Ok("x86_64-unknown-uefi") {
        return;
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let object = output.join("uart.obj");
    let compiler = env::var_os("CC").unwrap_or_else(|| "clang".into());
    let status = Command::new(&compiler)
        .args([
            "--target=x86_64-pc-windows-msvc",
            "-ffreestanding",
            "-fno-builtin",
            "-fno-stack-protector",
            "-mno-red-zone",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-O2",
            "-c",
            "src/kernel/drivers/uart.c",
            "-o",
        ])
        .arg(&object)
        .status()
        .unwrap_or_else(|error| panic!("failed to run {:?}: {error}", compiler));

    assert!(
        status.success(),
        "C driver compilation failed; install Clang or set CC to a compatible compiler"
    );
    println!("cargo:rustc-link-arg={}", object.display());
}
