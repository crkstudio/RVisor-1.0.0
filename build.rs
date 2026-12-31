fn main() -> std::io::Result<()> {
    use std::{env, fs, path::PathBuf, process::Command};
    println!("cargo::rustc-link-arg-bin=visor=/DELAYLOAD:libmpv-2.dll");
    println!("cargo::rustc-link-lib=delayimp");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let vendor = root.join("vendor");
    println!("cargo::rustc-link-search=native={}", vendor.display());
    println!("cargo::rerun-if-changed=vendor/mpv.lib");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=marca/visor.ico");
    fs::copy(root.join("marca/visor.ico"), vendor.join("visor.ico"))?;
    fs::write(vendor.join("visor.rc"), "1 ICON \"visor.ico\"\n")?;
    let rc = fs::read_to_string(vendor.join("rc.txt"))?;
    if !Command::new(rc.trim())
        .current_dir(&vendor)
        .args(["/nologo", "visor.rc"])
        .status()?
        .success()
    {
        return Err(std::io::Error::other("Falló rc.exe"));
    }
    println!(
        "cargo::rustc-link-arg-bin=visor={}",
        vendor.join("visor.res").display()
    );
    Ok(())
}
