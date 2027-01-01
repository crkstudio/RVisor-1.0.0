#![windows_subsystem = "windows"]
use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::{self, File},
    io::{self, Read},
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{Com::CoTaskMemFree, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::GUID,
};
use winreg::{RegKey, enums::*};
const VERSION: &str = env!("VISOR_VERSION");
const UNINSTALL: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VisorRust.4257B1F0_is1";
const CAPS: &str = r"Software\VisorRust\Capabilities";
const APPS: &str = r"Software\RegisteredApplications";
const CLASS: &str = r"Software\Classes\VisorRust.Media";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const EXT: &str = "jpg jpeg png gif webp bmp tif tiff svg ico tga qoi ff hdr exr dds pnm pam ppm pgm pbm jfif jpe mp4 mkv webm mov avi jxl avif dng arw nef nrw cr2 cr3 crw raf rw2 orf pef srw rwl raw";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn dialog(s: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            wide(&format!("RVisor {VERSION}")).as_ptr(),
            flags | MB_SETFOREGROUND,
        )
    }
}
fn folder(id: &GUID) -> Result<PathBuf> {
    let mut p = null_mut();
    unsafe {
        ensure!(
            SHGetKnownFolderPath(id, 0, null_mut(), &mut p) >= 0,
            "Carpeta de Windows no disponible"
        );
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let path = std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p.cast());
        Ok(path.into())
    }
}
struct ContextPaths {
    root: PathBuf,
    menu: PathBuf,
    desktop: PathBuf,
    hive: RegKey,
}
fn value(hive: &RegKey, key: &str, name: &str, val: &str) -> Result<()> {
    hive.create_subkey(key)?.0.set_value(name, &val)?;
    Ok(())
}
fn open_with(ext: &str) -> String {
    format!(r"Software\Classes\.{ext}\OpenWithProgids")
}
fn notify() {
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        )
    }
}
fn allowed(p: &Path) -> bool {
    let Some(s) = p.to_str() else { return false };
    if s.contains([':', '\\'])
        || p.is_absolute()
        || s.split('/')
            .any(|f| f.is_empty() || f == "." || f == ".." || f.ends_with([' ', '.']))
    {
        return false;
    }
    matches!(
        s,
        "visor.exe"
            | "libmpv-2.dll"
            | "vulkan-1.dll"
            | "vcruntime140.dll"
            | "LICENSE"
            | "README.md"
            | "DECODIFICADORES.md"
    ) || (s.starts_with("Visor-") && s.ends_with("-fuentes.zip") && !s.contains('/'))
        || (s.starts_with("licencias/") && s.matches('/').count() == 1)
}
fn plain_folder(path: &Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    fs::create_dir_all(path)?;
    ensure!(
        fs::symlink_metadata(path)?.file_attributes() & 0x400 == 0,
        "Destino redirigido: {}",
        path.display()
    );
    Ok(())
}
impl ContextPaths {
    fn current() -> Result<Self> {
        Ok(Self {
            root: folder(&FOLDERID_LocalAppData)?.join("Programs/VisorRust"),
            menu: folder(&FOLDERID_Programs)?.join("Visor.lnk"),
            desktop: folder(&FOLDERID_Desktop)?.join("Visor.lnk"),
            hive: RegKey::predef(HKEY_CURRENT_USER),
        })
    }
    fn register(&self, desktop: bool) -> Result<()> {
        let exe = self.root.join("visor.exe");
        let path = exe.display().to_string();
        let set = |k: &str, n: &str, v: &str| value(&self.hive, k, n, v);
        set(CLASS, "", "Foto o video")?;
        set(
            &format!(r"{CLASS}\DefaultIcon"),
            "",
            &format!("\"{path}\",0"),
        )?;
        set(
            &format!(r"{CLASS}\shell\open\command"),
            "",
            &format!("\"{path}\" \"%1\""),
        )?;
        set(CAPS, "ApplicationName", "RVisor")?;
        set(
            CAPS,
            "ApplicationDescription",
            "Fotos, animaciones y videos",
        )?;
        set(CAPS, "ApplicationIcon", &format!("\"{path}\",0"))?;
        for ext in EXT.split_whitespace() {
            set(
                &format!(r"{CAPS}\FileAssociations"),
                &format!(".{ext}"),
                "VisorRust.Media",
            )?;
            set(&open_with(ext), "VisorRust.Media", "")?;
        }
        set(APPS, "VisorRust", CAPS)?;
        let shortcut = mslnk::ShellLink::new(&exe)?;
        shortcut.create_lnk(&self.menu)?;
        if desktop {
            shortcut.create_lnk(&self.desktop)?;
        }
        for (name, val) in [
            ("DisplayName", "RVisor"),
            ("DisplayVersion", VERSION),
            ("Publisher", "crkstudio"),
            ("DisplayIcon", &path),
            ("InstallLocation", &self.root.display().to_string()),
            (
                "UninstallString",
                &format!(
                    "\"{}\" --desinstalar",
                    self.root.join("desinstalar.exe").display()
                ),
            ),
        ] {
            set(UNINSTALL, name, val)?;
        }
        let key = self.hive.open_subkey_with_flags(UNINSTALL, KEY_WRITE)?;
        for name in ["NoModify", "NoRepair"] {
            key.set_value(name, &1u32)?;
        }
        for name in ["QuietUninstallString", "ModifyPath"] {
            let _ = key.delete_value(name);
        }
        Ok(())
    }
    fn install(&self, source: &Path, desktop: bool, portable: bool) -> Result<()> {
        let mut zip = zip::ZipArchive::new(File::open(source)?)?;
        ensure!(
            zip.offset() > 0 && zip.len() < 512,
            "Paquete de instalación incorrecto"
        );
        plain_folder(&self.root)?;
        plain_folder(&self.root.join("licencias"))?;
        let work = tempfile::tempdir_in(&self.root)?;
        let stage = work.path().join("new");
        let backup = work.path().join("old");
        for folder in [&stage, &backup] {
            fs::create_dir_all(folder.join("licencias"))?;
        }
        let mut names = Vec::new();
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().to_owned();
            ensure!(
                allowed(Path::new(&name))
                    && entry.is_file()
                    && !entry.is_symlink()
                    && entry.size() < 512 * 1024 * 1024,
                "Entrada no admitida: {name}"
            );
            let mut dest = File::create_new(stage.join(&name))?;
            io::copy(&mut entry, &mut dest)?;
            dest.sync_all()?;
            names.push(name);
        }
        for file in [
            "visor.exe",
            "libmpv-2.dll",
            "vulkan-1.dll",
            "vcruntime140.dll",
            "LICENSE",
        ] {
            ensure!(stage.join(file).is_file(), "Falta {file}");
        }
        if !portable {
            io::copy(
                &mut File::open(source)?.take(zip.offset()),
                &mut File::create_new(stage.join("desinstalar.exe"))?,
            )?;
            fs::write(stage.join("archivos.json"), serde_json::to_vec(&names)?)?;
            names.extend(["desinstalar.exe".into(), "archivos.json".into()]);
        }
        let mut replaced = Vec::new();
        let result = (|| -> Result<()> {
            for name in &names {
                let dest = self.root.join(name);
                if dest.exists() {
                    ensure!(
                        dest.is_file() && !dest.is_symlink(),
                        "Destino inesperado: {name}"
                    );
                    fs::rename(&dest, backup.join(name))
                        .with_context(|| format!("Cerrá RVisor para actualizar {name}"))?;
                }
                replaced.push(name);
                fs::rename(stage.join(name), dest)?;
            }
            if portable {
                Ok(())
            } else {
                self.register(desktop)
            }
        })();
        if let Err(err) = result {
            let mut failed = false;
            for name in replaced.into_iter().rev() {
                let dest = self.root.join(name);
                let _ = fs::remove_file(&dest);
                let old = backup.join(name);
                if old.exists() && fs::rename(old, dest).is_err() {
                    failed = true;
                }
            }
            if failed {
                bail!("{err}. Copias de recuperación en {}", work.keep().display());
            }
            return Err(err);
        }
        Ok(())
    }
    fn remove(&self) -> Result<()> {
        plain_folder(&self.root)?;
        plain_folder(&self.root.join("licencias"))?;
        let list = self.root.join("archivos.json");
        let files: Vec<String> = serde_json::from_slice(&fs::read(&list)?)?;
        ensure!(
            files.iter().all(|s| allowed(Path::new(s))),
            "Inventario no válido"
        );
        for name in files {
            let p = self.root.join(name);
            if p.is_file() {
                fs::remove_file(p)?;
            }
        }
        for p in [&self.menu, &self.desktop] {
            if p.is_file()
                && fs::read(p)?
                    .windows(9)
                    .any(|v| v.eq_ignore_ascii_case(b"visor.exe"))
            {
                let _ = fs::remove_file(p);
            }
        }
        for ext in EXT.split_whitespace() {
            if let Ok(key) = self
                .hive
                .open_subkey_with_flags(open_with(ext), KEY_SET_VALUE)
            {
                let _ = key.delete_value("VisorRust.Media");
            }
        }
        if let Ok(key) = self.hive.open_subkey_with_flags(APPS, KEY_SET_VALUE) {
            let _ = key.delete_value("VisorRust");
        }
        if let Ok(key) = self.hive.open_subkey_with_flags(RUN, KEY_READ | KEY_WRITE) {
            if key.get_value::<String, _>("VisorRust").is_ok_and(|v| {
                v.trim_matches('"')
                    .eq_ignore_ascii_case(&self.root.join("visor.exe").to_string_lossy())
            }) {
                let _ = key.delete_value("VisorRust");
            }
        }
        for k in [CLASS, CAPS, UNINSTALL] {
            let _ = self.hive.delete_subkey_all(k);
        }
        fs::remove_file(self.root.join("desinstalar.exe"))?;
        fs::remove_file(list)?;
        let _ = fs::remove_dir(self.root.join("licencias"));
        let _ = fs::remove_dir(&self.root);
        Ok(())
    }
}
fn start() -> Result<()> {
    let exe = env::current_exe()?;
    let arg = env::args().nth(1);
    let mut ctx = ContextPaths::current()?;
    let uninstall = ctx.root.join("desinstalar.exe");
    if arg.as_deref() == Some("--desinstalar") {
        ensure!(exe == uninstall, "Ruta de desinstalación incorrecta");
        if dialog(
            "¿Desinstalar RVisor? Se conservarán tus preferencias y tus archivos.",
            MB_YESNO | MB_ICONQUESTION,
        ) != IDYES
        {
            return Ok(());
        }
        let tmp = tempfile::Builder::new()
            .prefix("RVisor-")
            .suffix(".exe")
            .tempfile()?
            .into_temp_path();
        fs::copy(&exe, &tmp)?;
        Command::new(tmp.as_os_str()).arg("--quitar").spawn()?;
        let _ = tmp.keep();
        return Ok(());
    }
    // El actualizador inicia el instalador justo antes de cerrar la ventana.
    let name = wide(r"Local\VisorRust.4257B1F0");
    for attempt in 0..=300 {
        let mutex = unsafe { OpenMutexW(0x00100000, 0, name.as_ptr()) };
        if mutex.is_null() {
            break;
        }
        unsafe {
            CloseHandle(mutex);
        }
        ensure!(attempt < 300, "Cerrá RVisor y volvé a intentarlo.");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if arg.as_deref() == Some("--quitar") {
        ensure!(
            exe.parent() == Some(env::temp_dir().as_path())
                && exe
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("RVisor-"),
            "Proceso incorrecto"
        );
        std::thread::sleep(std::time::Duration::from_millis(400));
        ctx.remove()?;
        notify();
        dialog("Se desinstaló RVisor.", MB_OK | MB_ICONINFORMATION);
        return Ok(());
    }
    if arg.as_deref() == Some("--actualizar") {
        let root = PathBuf::from(env::args_os().nth(2).context("Falta la ruta de RVisor")?);
        let portable = root != ctx.root;
        ensure!(
            root.is_absolute() && root.join("visor.exe").is_file(),
            "Instalación no encontrada"
        );
        if portable {
            ensure!(
                root.join("licencias").is_dir()
                    && root.join("README.md").is_file()
                    && !root.join("desinstalar.exe").exists()
                    && fs::read_dir(&root)?.flatten().any(|entry| {
                        let name = entry.file_name();
                        let name = name.to_string_lossy();
                        name.starts_with("Visor-") && name.ends_with("-fuentes.zip")
                    }),
                "Carpeta portátil inválida"
            );
            ctx.root = root;
        }
        ctx.install(&exe, ctx.desktop.exists(), portable)?;
        if !portable {
            notify();
        }
        Command::new(ctx.root.join("visor.exe"))
            .current_dir(&ctx.root)
            .env("RVISOR_INSTALLER", &exe)
            .spawn()?;
        return Ok(());
    }
    ensure!(arg.is_none(), "Opción no admitida");
    let action = if ctx.root.join("visor.exe").exists() {
        "Actualizar"
    } else {
        "Instalar"
    };
    if dialog(
        &format!(
            "¿{action} RVisor {VERSION} para tu usuario?\n\n{}\n\nPodrás elegir las asociaciones desde Configuración de Windows.",
            ctx.root.display()
        ),
        MB_OKCANCEL | MB_ICONQUESTION,
    ) != IDOK
    {
        return Ok(());
    }
    let desktop = ctx.desktop.exists()
        || dialog(
            "¿Crear un acceso directo en el escritorio?",
            MB_YESNO | MB_ICONQUESTION,
        ) == IDYES;
    ctx.install(&exe, desktop, false)?;
    notify();
    if dialog(
        "RVisor está listo. ¿Abrir ahora?",
        MB_YESNO | MB_ICONINFORMATION,
    ) == IDYES
    {
        Command::new(ctx.root.join("visor.exe"))
            .current_dir(&ctx.root)
            .spawn()?;
    }
    Ok(())
}
fn main() {
    if let Err(e) = start() {
        dialog(&format!("{e:#}"), MB_ICONERROR);
        std::process::exit(1);
    }
}
#[test]
fn rutas_de_paquete() {
    for name in [
        "../visor.exe",
        "licencias/../visor.exe",
        "licencias/a:stream",
        "C:/visor.exe",
        "licencias/abc/xx",
        "licencias/..",
    ] {
        assert!(!allowed(Path::new(name)));
    }
    assert!(allowed(Path::new("licencias/MIT.txt")));
}
