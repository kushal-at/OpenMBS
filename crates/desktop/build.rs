use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc() -> Option<(PathBuf, bool)> {
    // Check llvm-rc first (portable syntax compatible with both GNU and MSVC targets), then rc.exe
    for candidate in ["llvm-rc", r"C:\Program Files\LLVM\bin\llvm-rc.exe"] {
        let p = Path::new(candidate);
        if p.is_absolute() && !p.exists() {
            continue;
        }
        if let Ok(out) = Command::new(candidate).arg("/?").output()
            && out.status.success()
        {
            return Some((PathBuf::from(candidate), true));
        }
    }
    if let Ok(out) = Command::new("rc").arg("/?").output()
        && out.status.success()
    {
        return Some((PathBuf::from("rc"), false));
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/openmbs-logo.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Some((rc_bin, is_llvm_rc)) = find_rc() else {
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let res_path = out_dir.join("openmbs.res");
    let mut cmd = Command::new(rc_bin);
    if is_llvm_rc {
        cmd.arg("/FO").arg(&res_path).arg("assets/app.rc");
    } else {
        cmd.arg("/nologo")
            .arg("/fo")
            .arg(&res_path)
            .arg("assets/app.rc");
    }
    if let Ok(status) = cmd.status()
        && status.success()
        && res_path.exists()
    {
        println!(
            "cargo:rustc-link-arg-bin=openmbs-desktop={}",
            res_path.display()
        );
    }
}
