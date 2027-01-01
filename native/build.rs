use std::process::Command;
fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=novelfa.rc");
    let target = std::env::var("TARGET").unwrap();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    if target == "x86_64-pc-windows-gnu" {
        let obj = out.join("novelfa.o");
        assert!(Command::new("x86_64-w64-mingw32-windres")
            .args(["novelfa.rc", "-O", "coff", "-o"])
            .arg(&obj)
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={}", obj.display());
    }
    if target == "x86_64-pc-windows-msvc" {
        let obj = out.join("novelfa.res");
        assert!(Command::new("rc.exe")
            .arg("/fo")
            .arg(&obj)
            .arg("novelfa.rc")
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={}", obj.display());
    }
}
