fn main() {
    println!(
        "cargo::rustc-link-search=native={}/vendor",
        env!("CARGO_MANIFEST_DIR")
    );
    println!("cargo::rerun-if-changed=vendor/mpv.lib");
}
