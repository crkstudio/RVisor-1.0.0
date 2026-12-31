//! Herramienta de distribución. La clave privada nunca sale del almacén CNG del usuario.
#[path = "../src/digest.rs"]
mod digest;
use anyhow::{Result, ensure};
use std::{
    fs::{self, File},
    io::{Seek, Write},
    ptr::null,
};
use windows_sys::{Win32::Security::Cryptography::*, w};
const NAME: *const u16 = w!("VisorRust.Distribucion.1");
struct Handle(usize);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            NCryptFreeObject(self.0);
        }
    }
}
fn main() -> Result<()> {
    let init = std::env::args().nth(1).as_deref() == Some("--init");
    let mut p = 0;
    let mut k = 0;
    unsafe {
        ensure!(
            NCryptOpenStorageProvider(&mut p, MS_KEY_STORAGE_PROVIDER, 0) == 0,
            "Proveedor CNG no disponible"
        );
    }
    let provider = Handle(p);
    let file = "marca/visor.pub";
    unsafe {
        if NCryptOpenKey(provider.0, &mut k, NAME, 0, 0) != 0 {
            ensure!(
                init && !std::path::Path::new(file).exists(),
                "Falta la clave de publicación del usuario original"
            );
            ensure!(
                NCryptCreatePersistedKey(
                    provider.0,
                    &mut k,
                    NCRYPT_ECDSA_P256_ALGORITHM,
                    NAME,
                    0,
                    0
                ) == 0,
                "No se pudo crear la clave"
            );
            ensure!(NCryptFinalizeKey(k, 0) == 0, "No se pudo guardar la clave");
        }
    }
    let key = Handle(k);
    let mut public = [0u8; 72];
    let mut n = 0;
    unsafe {
        ensure!(
            NCryptExportKey(
                key.0,
                0,
                BCRYPT_ECCPUBLIC_BLOB,
                null(),
                public.as_mut_ptr(),
                72,
                &mut n,
                0
            ) == 0
                && n == 72,
            "Error al leer la clave pública"
        );
    }
    if init && !std::path::Path::new(file).exists() {
        File::create_new(file)?.write_all(&public)?;
    }
    ensure!(
        fs::read(file)? == public,
        "La clave de publicación no coincide"
    );
    if init {
        return Ok(());
    }
    let version = env!("CARGO_PKG_VERSION");
    let base = format!("dist/Visor-{version}-x64");
    let mut source = File::open(format!("{base}.exe"))?;
    let mut out = File::options()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(format!("{base}.visor"))?;
    out.write_all(&[0; 64])?;
    writeln!(out, "Visor-x64 {version}")?;
    std::io::copy(&mut source, &mut out)?;
    out.seek(std::io::SeekFrom::Start(64))?;
    let hash = digest::digest(&mut out)?;
    let mut sig = [0; 64];
    unsafe {
        ensure!(
            NCryptSignHash(
                key.0,
                null(),
                hash.as_ptr(),
                32,
                sig.as_mut_ptr(),
                64,
                &mut n,
                0
            ) == 0
                && n == 64,
            "Error de firma"
        );
    }
    out.rewind()?;
    out.write_all(&sig)?;
    Ok(())
}
