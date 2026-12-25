use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=IsleCue.manifest");
    println!("cargo:rerun-if-changed=IsleCue.rc");
    println!("cargo:rerun-if-changed=assets/IsleCue.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("isle-cue.res");
        let rc = env::var_os("RC").unwrap_or_else(|| "rc.exe".into());
        let status = Command::new(rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&output)
            .arg("IsleCue.rc")
            .status()
            .expect("Install Windows SDK rc.exe or set RC");
        assert!(
            status.success(),
            "IsleCue icon and manifest resources must be embedded"
        );
        println!("cargo:rustc-link-arg-bin=IsleCue=/MANIFEST:NO");
        println!("cargo:rustc-link-arg-bin=IsleCue={}", output.display());
        return;
    }

    let default = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x86_64-w64-mingw32-windres",
        Ok("x86") => "i686-w64-mingw32-windres",
        _ => "windres",
    };
    let windres = env::var_os("WINDRES").unwrap_or_else(|| default.into());
    let resource = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("isle-cue-manifest.o");
    let status = Command::new(windres)
        .args([
            "--preprocessor=cpp",
            "-I",
            ".",
            "-J",
            "rc",
            "-O",
            "coff",
            "-i",
            "IsleCue.rc",
            "-o",
        ])
        .arg(&resource)
        .status()
        .expect("Install target MinGW windres and cpp, or set WINDRES");
    assert!(status.success(), "Windows UAC manifest must be embedded");
    println!("cargo:rustc-link-arg-bin=IsleCue={}", resource.display());
}
