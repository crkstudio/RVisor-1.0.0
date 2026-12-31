use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use zip::{ZipWriter, write::SimpleFileOptions};
#[path = "../bench.rs"]
mod bench;
#[path = "../../../src/digest.rs"]
mod digest;
#[path = "../fixtures.rs"]
mod fixtures;

fn run(c: &mut Command) -> Result<()> {
    let status = c
        .status()
        .with_context(|| format!("No se pudo ejecutar {c:?}"))?;
    ensure!(status.success(), "Falló {c:?} ({status})");
    Ok(())
}
fn output(c: &mut Command) -> Result<String> {
    let out = c.output().with_context(|| format!("{c:?}"))?;
    ensure!(
        out.status.success(),
        "{c:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
fn hash(path: impl AsRef<Path>) -> Result<String> {
    Ok(digest::digest(File::open(path)?)?
        .iter()
        .map(|v| format!("{v:02X}"))
        .collect())
}
fn check(path: impl AsRef<Path>, expected: &str) -> Result<()> {
    let path = path.as_ref();
    ensure!(
        hash(path)?.eq_ignore_ascii_case(expected),
        "SHA-256 incorrecto en {}",
        path.display()
    );
    Ok(())
}
fn logo() -> Result<()> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let svg = fs::read("marca/visor.svg")?;
    let tree = resvg::usvg::Tree::from_data(&svg, &Default::default())?;
    let mut frames = vec![];
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256, 512] {
        let mut bitmap = resvg::tiny_skia::Pixmap::new(size, size).context("Icono")?;
        let scale = size as f32 / tree.size().width();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut bitmap.as_mut(),
        );
        let pixels: Vec<_> = bitmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        if size == 64 {
            fs::write("marca/visor.rgba", &pixels)?;
        }
        if size == 512 {
            bitmap.save_png("marca/visor.png")?;
        } else {
            frames.push(IcoFrame::as_png(
                &pixels,
                size,
                size,
                image::ExtendedColorType::Rgba8,
            )?);
        }
    }
    IcoEncoder::new(File::create("marca/visor.ico")?).encode_images(&frames)?;
    Ok(())
}
const MPV: &str = "0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A";
fn fetch(filename: &str, url: &str, sha: &str) -> Result<()> {
    if !Path::new(filename).exists() {
        let tmp = tempfile::NamedTempFile::new_in("vendor")?;
        run(Command::new("curl.exe")
            .args(["-fLSs", "--proto", "=https", "--retry", "3", url, "-o"])
            .arg(tmp.path()))?;
        check(tmp.path(), sha)?;
        tmp.persist_noclobber(filename)?;
    }
    check(filename, sha)
}
fn latest(root: &Path, tail: &str) -> Result<PathBuf> {
    let mut matches = vec![];
    for entry in fs::read_dir(root)? {
        let path = entry?.path().join(tail);
        if path.exists() {
            matches.push(path);
        }
    }
    matches.sort();
    matches
        .pop()
        .with_context(|| format!("Falta {tail} bajo {}", root.display()))
}
fn prepare(prototype: bool) -> Result<()> {
    fs::create_dir_all("vendor")?;
    fetch(
        "vendor/mpv.7z",
        "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z",
        "9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5",
    )?;
    if !Path::new("vendor/libmpv-2.dll").exists() {
        run(Command::new("tar.exe").args([
            "-xf",
            "vendor/mpv.7z",
            "-C",
            "vendor",
            "libmpv-2.dll",
        ]))?;
    }
    check("vendor/libmpv-2.dll", MPV)?;
    let program = PathBuf::from(env::var_os("ProgramFiles(x86)").context("Program Files")?);
    let vs = PathBuf::from(output(
        Command::new(program.join("Microsoft Visual Studio/Installer/vswhere.exe")).args([
            "-latest",
            "-prerelease",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
            "-utf8",
        ]),
    )?);
    let bin = latest(&vs.join("VC/Tools/MSVC"), "bin/Hostx64/x64")?;
    let exports =
        output(Command::new(bin.join("dumpbin.exe")).args(["/exports", "vendor/libmpv-2.dll"]))?;
    let mut def = String::from("LIBRARY libmpv-2.dll\nEXPORTS\n");
    for symbol in exports
        .lines()
        .filter_map(|line| line.split_whitespace().last())
        .filter(|s| s.starts_with("mpv_"))
    {
        def.push_str(symbol);
        def.push('\n');
    }
    ensure!(def.contains("mpv_create"), "Faltan símbolos de mpv");
    fs::write("vendor/mpv.def", def)?;
    run(Command::new(bin.join("lib.exe")).args([
        "/def:vendor/mpv.def",
        "/machine:x64",
        "/out:vendor/mpv.lib",
    ]))?;
    let rc = latest(&program.join("Windows Kits/10/bin"), "x64/rc.exe")?;
    fs::write("vendor/rc.txt", rc.to_string_lossy().as_bytes())?;
    fetch(
        "vendor/vulkan.zip",
        "https://sdk.lunarg.com/sdk/download/1.4.370.0/windows/VulkanRT-X64-1.4.370.0-Components.zip",
        "c6da9e9a9cd77302e93fa4d1c5e1bbe7587abad80108d5dbebebe0d9ee9dd82f",
    )?;
    let mut zip = zip::ZipArchive::new(File::open("vendor/vulkan.zip")?)?;
    for (src, dst) in [
        ("x64/vulkan-1.dll", "vendor/vulkan-1.dll"),
        ("VulkanRT-License.txt", "licencias/VulkanRT-License.txt"),
    ] {
        std::io::copy(
            &mut zip.by_name(&format!("VulkanRT-X64-1.4.370.0-Components/{src}"))?,
            &mut File::create(dst)?,
        )?;
    }
    let crt = latest(&vs.join("VC/Redist/MSVC"), "x64")?;
    fs::copy(latest(&crt, "vcruntime140.dll")?, "vendor/vcruntime140.dll")?;
    let root = Path::new(if prototype { "prototipo" } else { "." });
    if prototype {
        fs::create_dir_all(root.join("vendor"))?;
        fs::copy("vendor/mpv.lib", root.join("vendor/mpv.lib"))?;
    }
    for profile in ["release", "debug"] {
        let target = root.join("target").join(profile);
        fs::create_dir_all(&target)?;
        for dll in DLLS {
            fs::copy(Path::new("vendor").join(dll), target.join(dll))?;
        }
    }
    Ok(())
}
const DLLS: [&str; 3] = ["libmpv-2.dll", "vulkan-1.dll", "vcruntime140.dll"];
fn metadata(manifest: &str) -> Result<serde_json::Value> {
    Ok(serde_json::from_str(&output(Command::new("cargo").args(
        [
            "metadata",
            "--manifest-path",
            manifest,
            "--locked",
            "--format-version",
            "1",
            "--filter-platform",
            "x86_64-pc-windows-msvc",
        ],
    ))?)?)
}
fn licenses() -> Result<String> {
    let mut all = std::collections::BTreeMap::new();
    let mut version = None;
    for manifest in ["Cargo.toml", "tools/Cargo.toml"] {
        let meta = metadata(manifest)?;
        for pkg in meta["packages"].as_array().context("cargo metadata")? {
            let name = pkg["name"].as_str().unwrap();
            let v = pkg["version"].as_str().unwrap();
            if name == "visor" {
                version = Some(v.to_owned());
                continue;
            }
            if name == "rvisor-tools" {
                continue;
            }
            let dir = Path::new(pkg["manifest_path"].as_str().unwrap())
                .parent()
                .unwrap();
            let mut info = format!(
                "\n=== {name} {v} | {} | https://crates.io/crates/{name}/{v} ===\n",
                pkg["license"].as_str().unwrap_or("ver licencia")
            );
            let mut files = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
            files.sort_by_key(|e| e.file_name());
            for file in files {
                let f = file.file_name().to_string_lossy().to_uppercase();
                if file.file_type()?.is_file()
                    && ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"]
                        .iter()
                        .any(|s| f.starts_with(s))
                {
                    info.push_str(&String::from_utf8_lossy(&fs::read(file.path())?));
                    info.push('\n');
                }
            }
            all.insert((name.to_owned(), v.to_owned()), info);
            if matches!(name, "rawler" | "avif-parse" | "rav1d") {
                fs::copy(
                    dir.join(if name == "rav1d" {
                        "COPYING"
                    } else {
                        "LICENSE"
                    }),
                    format!("licencias/{name}.txt"),
                )?;
                if name != "rav1d" {
                    let f = format!("{name}-{v}.crate");
                    let registry = dir.parent().unwrap();
                    let cached = registry
                        .parent()
                        .unwrap()
                        .parent()
                        .unwrap()
                        .join("cache")
                        .join(registry.file_name().unwrap())
                        .join(&f);
                    let lock =
                        fs::read_to_string(Path::new(manifest).with_file_name("Cargo.lock"))?;
                    let block = lock
                        .split("[[package]]")
                        .find(|block| {
                            block.lines().any(|l| l == format!("name = \"{name}\""))
                                && block.lines().any(|l| l == format!("version = \"{v}\""))
                        })
                        .context("Paquete fuera del lock")?;
                    let sha = block
                        .lines()
                        .find_map(|l| l.strip_prefix("checksum = "))
                        .context("checksum")?
                        .trim_matches('"');
                    check(&cached, sha)?;
                    fs::copy(cached, Path::new("licencias").join(f))?;
                }
            }
        }
    }
    for name in ["icons.txt", "inter.txt", "ibmplexmono.txt"] {
        fs::copy(
            Path::new("fonts").join(name),
            Path::new("licencias").join(name),
        )?;
    }
    fs::write("licencias/Rust.txt", all.into_values().collect::<String>())?;
    version.context("Versión de Visor")
}
fn add(zip: &mut ZipWriter<File>, path: &Path, name: &str) -> Result<()> {
    if path.is_symlink() {
        bail!("Enlace inesperado: {}", path.display());
    }
    if path.is_dir() {
        let mut files = fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
        files.sort_by_key(|e| e.file_name());
        for e in files {
            let entry = e.file_name();
            let f = entry.to_string_lossy();
            if !matches!(f.as_ref(), "target" | "vendor" | "__pycache__" | ".git")
                && !f.ends_with(".log")
            {
                add(zip, &e.path(), &format!("{name}/{f}"))?;
            }
        }
    } else {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )?;
        std::io::copy(&mut File::open(path)?, zip)?;
    }
    Ok(())
}
fn package(sign: bool) -> Result<()> {
    logo()?;
    run(Command::new("cargo").args(["build", "--locked", "--release"]))?;
    let version = licenses()?;
    let base = format!("Visor-{version}");
    fs::create_dir_all("dist")?;
    check("vendor/libmpv-2.dll", MPV)?;
    for dll in DLLS {
        check(
            format!("target/release/{dll}"),
            &hash(format!("vendor/{dll}"))?,
        )?;
    }
    let source = format!("{base}-fuentes.zip");
    let portable = format!("{base}-portatil-x64.zip");
    let installer = format!("{base}-x64.exe");
    let mut zip = ZipWriter::new(File::create(format!("dist/{source}"))?);
    for f in [
        "LICENSE",
        "README.md",
        "DECODIFICADORES.md",
        "src",
        "examples",
        "deps",
        "marca",
        "fonts",
        "build.rs",
        "Cargo.toml",
        "Cargo.lock",
        "tools",
        ".cargo/config.toml",
        "licencias",
        "tests",
        "medidas",
        "prototipo",
        ".gitignore",
    ] {
        add(&mut zip, Path::new(f), f)?;
    }
    zip.finish()?;
    let mut zip = ZipWriter::new(File::create(format!("dist/{portable}"))?);
    for f in ["LICENSE", "README.md", "DECODIFICADORES.md", "licencias"] {
        add(&mut zip, Path::new(f), f)?;
    }
    add(&mut zip, &Path::new("dist").join(&source), &source)?;
    for f in DLLS.into_iter().chain(["visor.exe"]) {
        add(&mut zip, &Path::new("target/release").join(f), f)?;
    }
    zip.finish()?;
    run(Command::new("cargo").args([
        "build",
        "--manifest-path",
        "tools/Cargo.toml",
        "--locked",
        "--bin",
        "setup",
        "--release",
    ]))?;
    let mut out = File::create(format!("dist/{installer}"))?;
    std::io::copy(&mut File::open("tools/target/release/setup.exe")?, &mut out)?;
    std::io::copy(&mut File::open(format!("dist/{portable}"))?, &mut out)?;
    out.sync_all()?;
    drop(out);
    run(Command::new(format!("dist/{installer}")).arg("--prueba"))?;
    let mut files = vec![source, portable, installer];
    if sign {
        run(Command::new("cargo").args(["run", "--release", "--locked", "--example", "publicar"]))?;
        run(Command::new("cargo").args([
            "test",
            "--release",
            "--locked",
            "--bin",
            "visor",
            "paquete_firmado",
            "--",
            "--ignored",
        ]))?;
        files.push(format!("{base}-x64.visor"));
    }
    let mut sums = File::create(format!("dist/SHA256-{version}.txt"))?;
    for file in files {
        writeln!(sums, "{}  {file}", hash(format!("dist/{file}"))?)?;
    }
    Ok(())
}
fn main() -> Result<()> {
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())?;
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args.first().map(String::as_str) {
        Some("preparar") => prepare(args.iter().any(|a| a == "--prototipo")),
        Some("logo") => logo(),
        Some("licencias") => licenses().map(drop),
        Some("empaquetar") => package(args.iter().any(|a| a == "--firmar")),
        Some("clips") => fixtures::clips(),
        Some("dng") => fixtures::dng(),
        Some("prueba") => bench::run(&args[1..]),
        _ => bail!(
            "cargo xtask preparar | logo | licencias | empaquetar [--firmar] | clips | dng | prueba"
        ),
    }
}
