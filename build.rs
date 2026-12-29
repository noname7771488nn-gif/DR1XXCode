// Embeds the application icon and version resource into DR1XXCode.exe on
// Windows. Uses windres (MinGW binutils) when it is available. The MinGW
// windres build on this machine has no C preprocessor, so a tiny passthrough
// "preprocessor" (compiled with the .NET Framework csc) is supplied to it.
// When windres or csc is missing the build simply continues without the
// resource.

use std::path::{Path, PathBuf};
use std::process::Command;

fn find_in_path(name: &str) -> Option<PathBuf> {
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn find_windres() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("WINDRES") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let local = Path::new(r"D:\rust\msys2-binutils\mingw64\bin\windres.exe");
    if local.is_file() {
        return Some(local.to_path_buf());
    }
    find_in_path("windres.exe").or_else(|| find_in_path("windres"))
}

fn find_csc() -> Option<PathBuf> {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    for sub in [
        r"Microsoft.NET\Framework64\v4.0.30319\csc.exe",
        r"Microsoft.NET\Framework\v4.0.30319\csc.exe",
    ] {
        let p = Path::new(&win).join(sub);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

// windres runs the preprocessor with its stdout redirected to a temp file and
// passes the .rc file as the last plain argument; this passthrough copies the
// .rc bytes to stdout unchanged.
const FAKE_PREPROC: &str = r#"
using System;
using System.IO;
class FakePreproc {
    static int Main(string[] args) {
        string inp = null;
        for (int i = 0; i < args.Length; i++) {
            if (!args[i].StartsWith("-")) { inp = args[i]; }
        }
        if (inp == null) return 2;
        byte[] data = File.ReadAllBytes(inp);
        Stream stdout = Console.OpenStandardOutput();
        stdout.Write(data, 0, data.Length);
        stdout.Flush();
        return 0;
    }
}
"#;

fn main() {
    println!("cargo:rerun-if-changed=assets/DR1XXCode.rc");
    println!("cargo:rerun-if-changed=assets/DR1XXCode.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");

    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    let Some(windres) = find_windres() else {
        println!("cargo:warning=windres not found - building without the exe icon");
        return;
    };
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let obj = out_dir.join("dr1xxcode_resource.o");
    let rc = Path::new("assets").join("DR1XXCode.rc");

    let mut cmd = Command::new(&windres);
    // The MSYS2 windres build needs its runtime DLLs on PATH.
    if let Some(dir) = windres.parent() {
        let dlls = dir
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("dlls").join("mingw64").join("bin"));
        if let Some(dlls) = dlls.filter(|d| d.is_dir()) {
            let old = std::env::var("PATH").unwrap_or_default();
            let mut joined = dlls.display().to_string();
            joined.push(';');
            joined.push_str(&old);
            cmd.env("PATH", joined);
        }
    }
    // A small passthrough preprocessor so windres does not need gcc/cpp.
    if let Some(csc) = find_csc() {
        let cs = out_dir.join("fakepreproc.cs");
        let exe = out_dir.join("fakepreproc.exe");
        let _ = std::fs::write(&cs, FAKE_PREPROC);
        let built = Command::new(&csc)
            .arg("/nologo")
            .arg("/target:exe")
            .arg(format!("/out:{}", exe.display()))
            .arg(&cs)
            .status();
        if let Ok(st) = built {
            if st.success() && exe.is_file() {
                cmd.arg(format!("--preprocessor={}", exe.display()));
                cmd.arg("--preprocessor-arg=-E");
                cmd.arg("--preprocessor-arg=-xc");
                cmd.arg("--preprocessor-arg=-DRC_INVOKED");
            }
        }
    }
    cmd.arg("-i")
        .arg(&rc)
        .arg("--include-dir")
        .arg("assets")
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj);
    match cmd.status() {
        Ok(st) if st.success() && obj.is_file() => {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
        }
        other => {
            println!("cargo:warning=windres failed ({other:?}) - building without the exe icon");
        }
    }
}
