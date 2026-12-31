use super::*;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::{
        fs::OpenOptionsExt,
        io::{FromRawHandle, OwnedHandle},
    },
    ptr,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{Pipes::*, RemoteDesktop::ProcessIdToSessionId, Threading::CreateMutexW},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub struct Instance {
    _guard: OwnedHandle,
    name: String,
}
const CAP: usize = 98304;
pub fn claim(path: Option<&std::path::Path>) -> Result<Option<Instance>> {
    let mut session = 0;
    let suffix = std::env::var("RVISOR_BENCH_SESSION")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|_| std::env::args_os().any(|a| a == "--benchmark"))
        .map(|pid| format!(".test.{pid}"))
        .unwrap_or_default();
    // Mutex local a la sesión. Los handles se cierran automáticamente.
    let (h, existing) = unsafe {
        ProcessIdToSessionId(std::process::id(), &mut session);
        let h = CreateMutexW(
            ptr::null(),
            0,
            wide(&format!(r"Local\VisorRust.4257B1F0{suffix}")).as_ptr(),
        );
        (h, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    if h.is_null() {
        return Err(std::io::Error::last_os_error().into());
    }
    let guard = unsafe { OwnedHandle::from_raw_handle(h) };
    let name = format!(r"\\.\pipe\VisorRust.4257B1F0{suffix}.{session}");
    if !existing {
        return Ok(Some(Instance {
            _guard: guard,
            name,
        }));
    }
    let msg = path.and_then(|p| p.to_str()).unwrap_or("FOCUS");
    for _ in 0..100 {
        if let Ok(mut f) = OpenOptions::new()
            .write(true)
            .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
            .open(&name)
        {
            f.write_all(msg.as_bytes())?;
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(20));
    }
    anyhow::bail!("La ventana abierta no respondió")
}
fn message(data: &[u8]) -> Option<Event> {
    let s = std::str::from_utf8(data).ok()?;
    if s == "FOCUS" {
        return Some(Event::Focus);
    }
    let p = PathBuf::from(s);
    args::validate(&p).ok()?;
    Some(Event::Open(p))
}
impl Instance {
    pub fn listen(&self, bus: Bus) -> Result<()> {
        let name = wide(&self.name);
        let handle = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                CAP as u32,
                0,
                ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut pipe = unsafe { File::from_raw_handle(handle) };
        thread::spawn(move || {
            use std::os::windows::io::AsRawHandle;
            let h = pipe.as_raw_handle();
            let mut buf = vec![0; CAP];
            loop {
                // Connect bloquea únicamente este hilo. Limitar la espera de clientes sin datos.
                let ok = unsafe {
                    ConnectNamedPipe(h, ptr::null_mut()) != 0
                        || GetLastError() == ERROR_PIPE_CONNECTED
                };
                if ok {
                    for _ in 0..50 {
                        let mut n = 0;
                        if unsafe {
                            PeekNamedPipe(
                                h,
                                ptr::null_mut(),
                                0,
                                ptr::null_mut(),
                                &mut n,
                                ptr::null_mut(),
                            )
                        } == 0
                        {
                            break;
                        }
                        if n > 0 {
                            if let Ok(len) = pipe.read(&mut buf)
                                && let Some(e) = message(&buf[..len])
                            {
                                bus.send(e)
                            }
                            break;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                }
                unsafe {
                    DisconnectNamedPipe(h);
                }
            }
        });
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valida_pipe() {
        for s in [
            b"".as_slice(),
            b"abc.jpg",
            b"--benchmark",
            b"C:\\a\0.jpg",
            b"\xff",
            b"ftp://x/a.mp4",
        ] {
            assert!(message(s).is_none());
        }
        assert!(message(br"C:\a b.png").is_some());
    }
}
