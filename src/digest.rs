use anyhow::{Result, ensure};
use std::{
    io::Read,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Security::Cryptography::*;
struct Hash(BCRYPT_HASH_HANDLE);
impl Drop for Hash {
    fn drop(&mut self) {
        unsafe {
            BCryptDestroyHash(self.0);
        }
    }
}
pub fn digest(mut source: impl Read) -> Result<[u8; 32]> {
    let mut handle = null_mut();
    let mut out = [0; 32];
    let mut buffer = vec![0; 65536];
    // Los búferes y el objeto de CNG viven hasta completar cada operación.
    unsafe {
        ensure!(
            BCryptCreateHash(
                BCRYPT_SHA256_ALG_HANDLE,
                &mut handle,
                null_mut(),
                0,
                null(),
                0,
                0
            ) == 0,
            "No se pudo iniciar SHA-256"
        );
    }
    let hash = Hash(handle);
    loop {
        let n = source.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        unsafe {
            ensure!(
                BCryptHashData(hash.0, buffer.as_ptr(), n as u32, 0) == 0,
                "Error al leer el paquete"
            );
        }
    }
    unsafe {
        ensure!(
            BCryptFinishHash(hash.0, out.as_mut_ptr(), 32, 0) == 0,
            "Error de SHA-256"
        );
    }
    Ok(out)
}
