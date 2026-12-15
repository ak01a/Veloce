use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=ui/veloce.ico");
    println!("cargo:rerun-if-changed=ui/veloce.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let resource = dir.join(if msvc { "veloce.res" } else { "veloce.o" });
    let status=if msvc{
        Command::new("rc.exe").arg("/nologo").arg("/fo").arg(&resource).arg("ui/veloce.rc").status()
    }else{
        Command::new("windres").args(["-i","ui/veloce.rc","-O","coff","-o"]).arg(&resource).status()
    }.expect("Windows resource compiler required. Use a Visual Studio Developer shell or install windres.");
    assert!(status.success(), "Could not embed Veloce icon");
    println!("cargo:rustc-link-arg-bin=veloce={}", resource.display());
}
