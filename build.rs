use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let target = env::var("TARGET").unwrap();

    if !target.contains("windows") {
        return;
    }

    let arch = target.split('-').next().unwrap();
    let windres = env::var("WINDRES").unwrap_or_else(|_| format!("{arch}-w64-mingw32-windres"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let object = out_dir.join("endfield-runner-icon.o");

    let status = Command::new(&windres)
        .arg("endfield-runner.rc")
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&object)
        .status()
        .expect("failed to run windres");

    assert!(status.success(), "windres failed");

    println!("cargo:rustc-link-arg={}", object.display());
    println!("cargo:rerun-if-changed=endfield-runner.rc");
    println!("cargo:rerun-if-changed=endfield-runner.ico");
}
