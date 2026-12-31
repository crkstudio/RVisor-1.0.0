mod github;
use super::*;
use anyhow::ensure;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Security::Cryptography::*;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const PUBLIC: &[u8; 72] = include_bytes!("../marca/visor.pub");
#[derive(Default)]
pub struct Updater {
    pub busy: bool,
    pub disabled: bool,
    pub searching: bool,
    release: Option<github::Release>,
    temp: Option<tempfile::TempPath>,
    pub message: String,
    pub ready: Option<(PathBuf, String)>,
    pub automatic: bool,
    next_search: Option<Instant>,
}
pub enum Status {
    Searched(Option<Option<github::Release>>, String),
    Downloaded(tempfile::TempPath, String),
    Selected(PathBuf, String),
    Canceled,
    Error(String),
    Launched,
}
impl Updater {
    pub fn advance(&mut self, bus: &Bus, blocked: bool) {
        if self.disabled || self.busy || self.searching {
            return;
        }
        if self.automatic && self.temp.is_some() && self.ready.is_some() {
            if blocked {
                self.message = "Se instalará al terminar la tarea en curso.".into();
            } else {
                self.install(bus.clone());
            }
        } else if self.ready.is_none()
            && let Some(at) = self.next_search
        {
            if at > Instant::now() {
                bus.1
                    .request_repaint_after(at.saturating_duration_since(Instant::now()));
                return;
            }
            self.search(bus.clone(), false);
        }
    }
    pub fn choose(&mut self, bus: Bus) {
        self.ready = None;
        self.temp = None;
        self.busy = true;
        self.message = "Esperando el paquete firmado…".into();
        thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Verificar actualización de Visor")
                .add_filter("Actualización firmada", &["visor"])
                .pick_file()
            else {
                bus.send(Event::Update(Status::Canceled));
                return;
            };
            bus.send(Event::Checking);
            let r = check(&path)
                .map(|(_, version)| Status::Selected(path, version))
                .unwrap_or_else(|e| Status::Error(e.to_string()));
            bus.send(Event::Update(r));
        });
    }
    pub fn install(&mut self, bus: Bus) {
        let Some((path, v)) = self.ready.take() else {
            return;
        };
        self.busy = true;
        self.message = "Verificando de nuevo…".into();
        thread::spawn(move || {
            let status = match install(&path, &v) {
                Ok(()) => Status::Launched,
                Err(e) => Status::Error(e.to_string()),
            };
            bus.send(Event::Update(status));
        });
    }
    pub fn finish(&mut self, status: Status, bus: &Bus) {
        self.busy = false;
        self.message = match status {
            Status::Searched(result, msg) => {
                self.searching = false;
                if let Some(release) = result {
                    self.release = release;
                    if self.automatic && !self.disabled && self.release.is_some() {
                        self.download(bus.clone());
                        return;
                    }
                }
                msg
            }
            Status::Downloaded(path, v) => {
                self.ready = Some((path.to_path_buf(), v.clone()));
                self.temp = Some(path);
                format!("Visor {v}  ·  Firma válida")
            }
            Status::Selected(p, v) => {
                let msg = format!("Visor {v}  ·  Firma válida");
                self.ready = Some((p, v));
                msg
            }
            Status::Error(msg) => msg,
            Status::Canceled => "Selección cancelada".into(),
            Status::Launched => "Instalador abierto".into(),
        };
    }
}
fn version(s: &str) -> Result<[u32; 3]> {
    let values = s
        .split('.')
        .map(str::parse::<u32>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    values
        .try_into()
        .map_err(|_| anyhow::anyhow!("Versión inválida"))
}
fn verify(hash: &[u8; 32], sig: &[u8; 64]) -> Result<()> {
    let mut key = null_mut();
    unsafe {
        ensure!(
            BCryptImportKeyPair(
                BCRYPT_ECDSA_P256_ALG_HANDLE,
                null_mut(),
                BCRYPT_ECCPUBLIC_BLOB,
                &mut key,
                PUBLIC.as_ptr(),
                72,
                0
            ) == 0,
            "Clave de verificación no disponible"
        );
        let rc = BCryptVerifySignature(key, null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0);
        BCryptDestroyKey(key);
        ensure!(rc == 0, "Firma inválida. Se rechazó el paquete.");
    }
    Ok(())
}
fn check(path: &Path) -> Result<(File, String)> {
    check_for(path, VERSION)
}
fn check_for(path: &Path, current: &str) -> Result<(File, String)> {
    let mut f = File::options()
        .read(true)
        .share_mode(1)
        .open(path)
        .context("No se pudo abrir el paquete")?;
    ensure!(
        (128..=256 * 1024 * 1024).contains(&f.metadata()?.len()),
        "Tamaño de paquete inválido"
    );
    let mut sig = [0; 64];
    f.read_exact(&mut sig)?;
    verify(&digest::digest(&mut f)?, &sig)?;
    f.seek(SeekFrom::Start(64))?;
    let mut header = [0u8; 48];
    f.read_exact(&mut header)?;
    let end = header
        .iter()
        .position(|&x| x == 10)
        .context("Cabecera inválida")?;
    let tag = std::str::from_utf8(&header[..end])?
        .strip_prefix("Visor-x64 ")
        .context("Producto incompatible")?;
    ensure!(
        version(tag)? > version(current)?,
        "La versión elegida es igual o anterior"
    );
    f.seek(SeekFrom::Start(65 + end as u64))?;
    Ok((f, tag.to_string()))
}
fn install(path: &Path, expected: &str) -> Result<()> {
    let (mut package, v) = check(path)?;
    ensure!(v == expected, "Cambió el paquete");
    let dir = local().join("Actualizaciones");
    std::fs::create_dir_all(&dir)?;
    let (mut output, dest) = tempfile::Builder::new()
        .prefix(&format!("Visor-{v}-"))
        .suffix(".exe")
        .tempfile_in(&dir)?
        .into_parts();
    std::io::copy(&mut package, &mut output)?;
    output.sync_all()?;
    drop(output);
    // Bloquear cambios desde la comprobación de la copia hasta crear el proceso.
    let mut locked = File::options()
        .read(true)
        .share_mode(1)
        .open(dest.as_ref() as &Path)?;
    package.rewind()?;
    let mut sig = [0; 64];
    package.read_exact(&mut sig)?;
    let header = format!("Visor-x64 {v}\n");
    verify(&digest::digest(header.as_bytes().chain(&mut locked))?, &sig)?;
    let mut cmd = std::process::Command::new(dest.as_os_str());
    if let Some(mode) = distribution() {
        cmd.arg("--actualizar").arg(mode);
    }
    cmd.current_dir(&dir)
        .spawn()
        .context("No se pudo iniciar el instalador")?;
    let _ = dest.keep();
    Ok(())
}

// No convertir una copia de desarrollo en una instalación de Windows.
fn distribution() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let root = exe.parent()?;
    if !exe.file_name()?.eq_ignore_ascii_case("visor.exe") {
        return None;
    }
    if root == local().parent()?.join("Programs/VisorRust")
        || (root.join(format!("Visor-{VERSION}-fuentes.zip")).is_file()
            && root.join("licencias").is_dir()
            && root.join("README.md").is_file())
    {
        return Some(root.to_owned());
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Necesita el paquete generado"]
    fn paquete_firmado() -> Result<()> {
        let p = PathBuf::from(format!("dist/Visor-{VERSION}-x64.visor"));
        let (mut file, v) = check_for(&p, "1.6.0")?;
        assert_eq!(v, VERSION);
        let mut mz = [0; 2];
        file.read_exact(&mut mz)?;
        assert_eq!(&mz, b"MZ");
        assert!(check(&p).is_err());
        assert!(check_for(&p, "99.0.0").is_err());
        let mut bytes = std::fs::read(&p)?;
        let signature: [u8; 64] = bytes[..64].try_into()?;
        bytes[100] ^= 1;
        assert!(verify(&digest::digest(&bytes[64..])?, &signature).is_err());
        Ok(())
    }
    #[test]
    fn integridad() -> Result<()> {
        assert!(verify(&[1; 32], &[0; 64]).is_err());
        assert!(version("1.10.0")? > version("1.9.9")?);
        assert!(version("1.1").is_err());
        Ok(())
    }
}
