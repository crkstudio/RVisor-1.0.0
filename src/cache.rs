use super::*;
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime},
};

// La caché solo retiene el identificador de la textura del primer cuadro.
// Los demás cuadros de animación se reutilizan en cada vuelta.
#[derive(Clone)]
pub struct Ready {
    pub bright: bool,
    pub thumb: Vec<u8>,
    pub meta: photo::Meta,
    pub first: egui::TextureHandle,
    pub delay: Duration,
    pub rest: photo::Photo,
}
impl Ready {
    pub fn upload(ctx: &egui::Context, decoded: photo::Decoded) -> Result<Self> {
        let mut frames = decoded.frames.into_iter();
        let (first, delay) = frames.next().context("Sin cuadros")?;
        Ok(Self {
            meta: decoded.meta,
            thumb: hud::thumbnail(&first),
            bright: crate::glass::bright(&first),
            first: ctx.load_texture("foto", first, egui::TextureOptions::LINEAR),
            delay,
            rest: frames.collect(),
        })
    }
    fn bytes(&self) -> usize {
        self.first.byte_size()
            + self
                .rest
                .iter()
                .map(|(im, _)| im.pixels().len() * 4)
                .sum::<usize>()
    }
}
struct Entry {
    path: PathBuf,
    stamp: Option<SystemTime>,
    photo: Ready,
}
#[derive(Default)]
struct Window {
    items: VecDeque<Entry>,
}
impl Window {
    fn retain(&mut self, paths: &[PathBuf]) {
        self.items.retain(|e| paths.contains(&e.path));
    }
    fn get(&mut self, path: &PathBuf, stamp: Option<SystemTime>) -> Option<Ready> {
        let i = self.items.iter().position(|e| &e.path == path)?;
        let e = self.items.remove(i)?;
        if stamp.is_none() || stamp != e.stamp {
            return None;
        }
        let ready = e.photo.clone();
        self.items.push_front(e);
        Some(ready)
    }
    fn put(&mut self, entry: Entry) {
        self.items.retain(|e| e.path != entry.path);
        self.items.push_front(entry);
        while self.items.len() > 5
            || self.items.iter().map(|e| e.photo.bytes()).sum::<usize>() > 32 * 1024 * 1024
        {
            self.items.pop_back();
        }
    }
}
pub fn neighbors(files: &[PathBuf], index: usize) -> Vec<PathBuf> {
    let mut result = Vec::with_capacity(4);
    let mut left = files[..index].iter().rev().filter(|p| !args::video(p));
    let mut right = files[index + 1..].iter().filter(|p| !args::video(p));
    for _ in 0..2 {
        if let Some(p) = right.next() {
            result.push(p.clone());
        }
        if let Some(p) = left.next() {
            result.push(p.clone());
        }
    }
    result.extend(right.chain(left).take(4 - result.len()).cloned());
    result
}
fn modified(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}
enum Job {
    Show(PathBuf, [u32; 2], Option<Initial>),
    Preload(PathBuf, Vec<PathBuf>),
    Detail(PathBuf),
    Vector(Arc<resvg::usvg::Tree>, photo::SvgView),
    Clear,
}

// La primera foto se procesa mientras Windows y eframe crean la ventana.
// El receptor se consume exclusivamente en el hilo de carga, nunca en la UI.
enum FirstFrame {
    Video,
    Preview(photo::Decoded),
    Image(Result<photo::Decoded>, Option<SystemTime>),
}
pub struct Initial {
    bounds: [u32; 2],
    frames: Receiver<FirstFrame>,
}
impl Initial {
    pub fn start(path: PathBuf) -> Option<Self> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        // El proceso ya es Per-Monitor V2. La primera actualización de egui
        // corrige los límites si la ventana aparece en otra pantalla.
        let bounds = unsafe { [GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)] }
            .map(|n| n.clamp(1, 32768) as u32);
        let (tx, frames) = mpsc::channel();
        thread::Builder::new()
            .name("primera-foto".into())
            .spawn(move || {
                if photo::is_video(&path) {
                    let _ = tx.send(FirstFrame::Video);
                    return;
                }
                let stamp = modified(&path);
                let result = photo::load(&path, bounds, |preview| {
                    tx.send(FirstFrame::Preview(preview)).is_ok()
                });
                let _ = tx.send(FirstFrame::Image(result, stamp));
            })
            .ok()?;
        Some(Self { bounds, frames })
    }
    fn receive(
        self,
        stamp: &mut Option<SystemTime>,
        early: impl Fn(photo::Decoded) -> bool,
    ) -> Option<Result<photo::Decoded>> {
        loop {
            match self.frames.recv() {
                Ok(FirstFrame::Video) => return None,
                Ok(FirstFrame::Preview(p)) => {
                    if !early(p) {
                        return Some(Err(anyhow::anyhow!("Carga cancelada")));
                    }
                }
                Ok(FirstFrame::Image(r, time)) => {
                    *stamp = time;
                    return Some(r);
                }
                Err(_) => return Some(Err(anyhow::anyhow!("Se interrumpió la carga inicial"))),
            }
        }
    }
}
pub struct Loader {
    initial: Option<Initial>,
    tx: Sender<(u64, Job)>,
    latest: Arc<AtomicU64>,
    max: u32,
    screen: [u32; 2],
}
impl Loader {
    pub fn new(bus: Bus, max: u32, initial: Option<Initial>) -> Self {
        let bounds = initial
            .as_ref()
            .map_or([1920, 1080], |i| i.bounds)
            .map(|n| n.min(max));
        let (tx, rx) = mpsc::channel();
        let latest = Arc::new(AtomicU64::new(0));

        // Consultar la caché y las fechas fuera de la interfaz. Las lecturas pesadas
        // se serializan en otro hilo para que nunca haya dos originales en proceso.
        let cache = Arc::new(Mutex::new(Window::default()));
        let lookup = cache.clone();
        let current = latest.clone();
        let display = bus.clone();
        let (work, queue) = mpsc::channel();
        thread::spawn(move || {
            let mut screen = [max; 2];
            for (id, job) in rx {
                if id != current.load(Ordering::Acquire) {
                    continue;
                }
                if let Job::Show(path, bounds, first) = &job {
                    let stamp = if first.is_some() {
                        None
                    } else {
                        modified(path)
                    };
                    let hit = {
                        let mut cache = lookup.lock().unwrap_or_else(|e| e.into_inner());
                        if *bounds != screen {
                            cache.items.clear();
                            screen = *bounds;
                        }
                        cache.get(path, stamp)
                    };
                    if let Some(ready) = hit {
                        display.send(Event::Photo(id, Ok(ready)));
                        continue;
                    }
                }
                if work.send((id, job, screen)).is_err() {
                    break;
                }
            }
        });
        let current = latest.clone();
        thread::spawn(move || {
            let mut pending = VecDeque::new();
            loop {
                let job = if pending.is_empty() {
                    queue.recv().ok()
                } else {
                    queue.try_recv().ok()
                };
                let (id, path, screen, show, first) = match job {
                    Some((id, _, _)) if id != current.load(Ordering::Acquire) => continue,
                    Some((id, Job::Show(path, _, first), screen)) => {
                        pending.clear();
                        (id, path, screen, true, first)
                    }
                    Some((id, Job::Preload(path, mut paths), screen)) => {
                        pending = paths.iter().cloned().map(|p| (id, p, screen)).collect();
                        paths.push(path);
                        cache
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .retain(&paths);
                        bus.1.request_repaint();
                        continue;
                    }
                    Some((_, Job::Clear, _)) => {
                        pending.clear();
                        cache
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .items
                            .clear();
                        bus.1.request_repaint();
                        continue;
                    }
                    Some((id, Job::Vector(tree, view), _)) => {
                        let image = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            view.render(&tree)
                        }))
                        .unwrap_or_else(|_| Err(anyhow::anyhow!("Error al dibujar el SVG")));
                        if id == current.load(Ordering::Acquire) {
                            bus.send(Event::Vector(id, view, image));
                        }
                        continue;
                    }
                    Some((id, Job::Detail(path), _)) => {
                        let r =
                            photo::load(&path, [max; 2], |_| id == current.load(Ordering::Acquire));
                        if id == current.load(Ordering::Acquire) {
                            bus.send(Event::Detail(id, r));
                        }
                        continue;
                    }
                    None => {
                        let Some((id, path, screen)) = pending.pop_front() else {
                            break;
                        };
                        (id, path, screen, false, None)
                    }
                };
                let valid = || id == current.load(Ordering::Acquire);
                if !valid() {
                    continue;
                }
                let mut stamp = if first.is_some() {
                    None
                } else {
                    modified(&path)
                };
                if !show
                    && cache
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(&path, stamp)
                        .is_some()
                {
                    continue;
                }
                let preview = |preview| {
                    if !valid() {
                        return false;
                    }
                    if show {
                        bus.send(Event::Photo(id, Ready::upload(&bus.1, preview)));
                    }
                    true
                };
                let result = if let Some(start) = first {
                    start.receive(&mut stamp, preview)
                } else if photo::is_video(&path) {
                    None
                } else {
                    Some(photo::load(&path, screen, preview))
                };
                let Some(result) = result else {
                    if show && valid() {
                        bus.send(Event::Play(id));
                    }
                    continue;
                };
                if !valid() {
                    continue;
                }
                let r = result.and_then(|d| Ready::upload(&bus.1, d));
                if let Ok(photo) = &r
                    && photo.meta.vector.is_none()
                    && photo.rest.is_empty()
                {
                    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
                    if valid() {
                        cache.put(Entry {
                            path,
                            stamp,
                            photo: photo.clone(),
                        });
                    }
                }
                if show {
                    bus.send(Event::Photo(id, r));
                } else {
                    bus.1.request_repaint();
                }
            }
        });
        Self {
            initial,
            tx,
            latest,
            max,
            screen: bounds,
        }
    }
    pub fn monitor(&mut self, ui: &egui::Ui) -> bool {
        let Some(points) = ui.input(|i| i.viewport().monitor_size) else {
            return false;
        };
        let px = points * ui.ctx().pixels_per_point();
        let bounds = [px.x, px.y].map(|d| (d.round() as u32).clamp(1, self.max));
        std::mem::replace(&mut self.screen, bounds) != bounds
    }
    pub fn show(&mut self, id: u64, path: PathBuf) {
        self.latest.store(id, Ordering::Release);
        let first = self
            .initial
            .take()
            .filter(|start| start.bounds == self.screen);
        let _ = self.tx.send((id, Job::Show(path, self.screen, first)));
    }
    pub fn preload(&self, id: u64, path: PathBuf, paths: Vec<PathBuf>) {
        let paths = paths
            .into_iter()
            .take(2)
            .filter(|p| matches!(args::extension(p).as_str(), "jpg" | "jpeg" | "bmp" | "qoi"))
            .collect();
        let _ = self.tx.send((id, Job::Preload(path, paths)));
    }
    pub fn clear(&self, id: u64) {
        self.latest.store(id, Ordering::Release);
        let _ = self.tx.send((id, Job::Clear));
    }
    pub fn vector(&self, id: u64, tree: Arc<resvg::usvg::Tree>, view: photo::SvgView) {
        let _ = self.tx.send((id, Job::Vector(tree, view)));
    }
    pub fn detail(&self, id: u64, path: PathBuf) {
        let _ = self.tx.send((id, Job::Detail(path)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inicio_entrega_previa_y_fecha() -> Result<()> {
        let (tx, frames) = mpsc::channel();

        let initial = Initial {
            bounds: [1920, 1080],
            frames,
        };
        let stamp = Some(SystemTime::UNIX_EPOCH);
        assert!(tx.send(FirstFrame::Preview(Default::default())).is_ok());
        assert!(
            tx.send(FirstFrame::Image(Ok(Default::default()), stamp))
                .is_ok()
        );
        let received = std::cell::Cell::new(false);
        let mut time = None;
        initial
            .receive(&mut time, |_| {
                received.set(true);
                true
            })
            .context("Falta foto")??;
        assert!(received.get());
        assert_eq!(stamp, time);
        Ok(())
    }
    #[test]
    fn inicio_errores_y_video() {
        for video in [false, true] {
            let (tx, frames) = mpsc::channel();

            if video {
                assert!(tx.send(FirstFrame::Video).is_ok());
            }
            drop(tx);
            let result = Initial {
                bounds: [1920, 1080],
                frames,
            }
            .receive(&mut None, |_| false);
            if video {
                assert!(result.is_none());
            } else {
                assert!(matches!(result, Some(Err(_))));
            }
        }
    }
    #[test]
    fn ventana_centrada_y_extremos() {
        let files = [
            "1.jpg", "2.jpg", "3.mp4", "4.jpg", "5.jpg", "6.jpg", "7.jpg",
        ]
        .map(PathBuf::from);
        for (center, expected) in [(0, [1, 3, 4, 5]), (3, [4, 1, 5, 0]), (6, [5, 4, 3, 1])] {
            assert_eq!(
                neighbors(&files, center),
                expected.map(|i| files[i].clone())
            );
        }
        assert!(neighbors(&files[..1], 0).is_empty());
    }
    #[test]
    fn textura_sin_copia_y_desalojo() -> Result<()> {
        let ctx = egui::Context::default();
        let pixels = Arc::new(egui::ColorImage::from_rgb([1, 1], &[1, 2, 3]));
        let weak = Arc::downgrade(&pixels);
        let photo = Ready::upload(
            &ctx,
            photo::Decoded {
                frames: vec![(pixels, Duration::ZERO)],
                ..Default::default()
            },
        )?;
        ctx.tex_manager().write().take_delta().clear();
        assert!(weak.upgrade().is_none());
        let mut cache = Window::default();
        let stamp = Some(SystemTime::UNIX_EPOCH);
        for name in ["a", "b", "c", "d", "e", "f"] {
            cache.put(Entry {
                path: name.into(),
                stamp,
                photo: photo.clone(),
            });
        }
        assert_eq!(cache.items.len(), 5);
        assert!(cache.get(&"a".into(), stamp).is_none());
        assert!(cache.get(&"b".into(), stamp).is_some());
        cache.retain(&["d".into(), "b".into()]);
        assert_eq!(cache.items.len(), 2);
        assert!(cache.get(&"b".into(), None).is_none());
        assert_eq!(cache.items.len(), 1);
        drop(cache);
        drop(photo);
        ctx.tex_manager().write().take_delta().clear();
        Ok(())
    }
}
