use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_tool(candidates: &[&str]) -> Option<PathBuf> {
    for c in candidates {
        let p = Path::new(c);
        if p.is_absolute() {
            if p.exists() {
                return Some(p.to_path_buf());
            }
            continue;
        }
        if let Ok(out) = Command::new(c).arg("--version").output()
            && out.status.success()
        {
            return Some(PathBuf::from(c));
        }
    }
    None
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(openmbs_native_kernel)");
    println!("cargo:rerun-if-changed=native/solver_kernel.cpp");
    println!("cargo:rerun-if-changed=native/simd_kernels_x64.s");
    println!("cargo:rerun-if-changed=build.rs");

    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if arch != "x86_64" {
        return;
    }

    let target = env::var("TARGET").unwrap_or_default();
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    let clang_pp = find_tool(&["clang++", r"C:\Program Files\LLVM\bin\clang++.exe"]);
    let clang = find_tool(&["clang", r"C:\Program Files\LLVM\bin\clang.exe"]);
    let archiver = find_tool(&["llvm-ar", r"C:\Program Files\LLVM\bin\llvm-ar.exe", "ar"]);

    let (Some(clang_pp), Some(clang), Some(archiver)) = (clang_pp, clang, archiver) else {
        println!(
            "cargo:warning=clang++/llvm-ar not found; openmbs-solver using pure-Rust fallback"
        );
        return;
    };

    let cpp_obj = out_dir.join("solver_kernel.o");
    let asm_obj = out_dir.join("simd_kernels_x64.o");
    let lib_path = out_dir.join(if target.contains("windows-msvc") {
        "openmbs_native_solver.lib"
    } else {
        "libopenmbs_native_solver.a"
    });

    let mut cpp_cmd = Command::new(&clang_pp);
    cpp_cmd
        .arg("-std=c++20")
        .arg("-O3")
        .arg("-fno-exceptions")
        .arg("-fno-rtti")
        .arg("-c")
        .arg("native/solver_kernel.cpp")
        .arg("-o")
        .arg(&cpp_obj);
    if !target.is_empty() {
        cpp_cmd.arg(format!("--target={target}"));
    }
    if target.contains("windows-msvc") {
        cpp_cmd
            .arg("-D_CRT_SECURE_NO_WARNINGS")
            .arg("-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH");
    }
    let status = match cpp_cmd.status() {
        Ok(s) if s.success() => s,
        Ok(s) => {
            println!(
                "cargo:warning=clang++ failed compiling solver_kernel.cpp ({s}); openmbs-solver using pure-Rust fallback"
            );
            return;
        }
        Err(err) => {
            println!(
                "cargo:warning=failed to invoke clang++ ({err}); openmbs-solver using pure-Rust fallback"
            );
            return;
        }
    };
    let _ = status;

    let mut asm_cmd = Command::new(&clang);
    asm_cmd
        .arg("-x")
        .arg("assembler-with-cpp")
        .arg("-O3")
        .arg("-c")
        .arg("native/simd_kernels_x64.s")
        .arg("-o")
        .arg(&asm_obj);
    if !target.is_empty() {
        asm_cmd.arg(format!("--target={target}"));
    }
    match asm_cmd.status() {
        Ok(s) if s.success() => {}
        Ok(s) => {
            println!(
                "cargo:warning=clang failed assembling simd_kernels_x64.s ({s}); openmbs-solver using pure-Rust fallback"
            );
            return;
        }
        Err(err) => {
            println!(
                "cargo:warning=failed to invoke clang for .s ({err}); openmbs-solver using pure-Rust fallback"
            );
            return;
        }
    }

    if lib_path.exists() {
        let _ = std::fs::remove_file(&lib_path);
    }
    match Command::new(&archiver)
        .arg("rcs")
        .arg(&lib_path)
        .arg(&cpp_obj)
        .arg(&asm_obj)
        .status()
    {
        Ok(s) if s.success() => {}
        Ok(s) => {
            println!(
                "cargo:warning=archiver failed building static library ({s}); openmbs-solver using pure-Rust fallback"
            );
            return;
        }
        Err(err) => {
            println!(
                "cargo:warning=failed to invoke archiver ({err}); openmbs-solver using pure-Rust fallback"
            );
            return;
        }
    }

    println!("cargo:rustc-cfg=openmbs_native_kernel");
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=openmbs_native_solver");
}
