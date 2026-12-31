use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned();
    println!("cargo:rerun-if-changed=../Cargo.toml");
    println!("cargo:rerun-if-changed=../vendor/rc.txt");
    println!("cargo:rerun-if-changed=../marca/visor.ico");
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let version = manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = "))
        .unwrap()
        .trim_matches('"');
    println!("cargo:rustc-env=VISOR_VERSION={version}");
    // La primera ejecución de xtask preparar aún no tiene SDK localizado.
    if let Ok(rc) = fs::read_to_string(root.join("vendor/rc.txt")) {
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::copy(root.join("marca/visor.ico"), out.join("visor.ico")).unwrap();
        fs::write(out.join("app.manifest"),r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
</assembly>"#).unwrap();
        fs::write(
            out.join("setup.rc"),
            "1 ICON \"visor.ico\"\n1 24 \"app.manifest\"\n",
        )
        .unwrap();
        assert!(
            Command::new(rc.trim())
                .current_dir(&out)
                .args(["/nologo", "setup.rc"])
                .status()
                .unwrap()
                .success()
        );
        println!(
            "cargo:rustc-link-arg-bin=setup={}",
            out.join("setup.res").display()
        );
        println!("cargo:rustc-link-arg-bin=setup=/MANIFEST:NO");
    }
}
