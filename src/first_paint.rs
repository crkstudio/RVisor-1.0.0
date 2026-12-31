use eframe::egui::ColorImage;
use std::{
    sync::{Arc, mpsc},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

thread_local! {
    static PRESENTED:std::cell::Cell<Option<Instant>>=const{std::cell::Cell::new(None)};
}
pub fn presented() -> Option<Instant> {
    PRESENTED.with(|t| t.take())
}

pub fn register() -> mpsc::Sender<Arc<ColorImage>> {
    let (tx, rx) = mpsc::channel::<Arc<ColorImage>>();
    // Antes de mostrar la ventana dejamos un margen limitado para recibir la
    // foto. En videos o errores se cierra el canal y WGL arranca enseguida.
    glutin_winit::early_paint(move |window| {
        if let Ok(image) = rx.recv_timeout(std::time::Duration::from_millis(85)) {
            draw(window as HWND, &image);
        }
    });
    tx
}
fn fit(w: i32, h: i32, r: &RECT) -> (i32, i32) {
    let scale = (r.right as f32 / w as f32)
        .min(r.bottom as f32 / h as f32)
        .min(1.);
    (
        (w as f32 * scale).round().max(1.) as i32,
        (h as f32 * scale).round().max(1.) as i32,
    )
}
#[repr(C)]
struct RgbaInfo {
    header: BITMAPINFOHEADER,
    masks: [u32; 3],
}
fn draw(hwnd: HWND, image: &ColorImage) {
    let [w, h] = image.resolution().map(|v| v as i32);
    let info = RgbaInfo {
        header: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_BITFIELDS,
            ..Default::default()
        },
        masks: [255, 65280, 16711680],
    };
    // El constructor de la ventana presta el HWND en su hilo propietario.
    // Color32 es RGBA de 32 bits. Las máscaras evitan copiar o invertir
    // canales y la altura negativa indica filas de arriba hacia abajo.
    unsafe {
        let mut r = RECT::default();
        if GetClientRect(hwnd, &mut r) == 0 || r.right <= 0 || r.bottom <= 0 {
            return;
        }
        let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd) as f32 / 96.;
        let bounds = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(r.right as f32, r.bottom as f32) / dpi,
        );
        let frame = crate::hud::stage(bounds, false);
        let (dw, dh) = fit(
            w,
            h,
            &RECT {
                right: (frame.width() * dpi) as i32,
                bottom: (frame.height() * dpi) as i32,
                ..Default::default()
            },
        );
        use windows_sys::Win32::Graphics::Dwm::*;
        let transition = |v: i32| {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                std::ptr::from_ref(&v).cast(),
                4,
            )
        };
        transition(1);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        // Esperar a que DWM asigne la superficie antes de escribir en ella.
        DwmFlush();
        let dc = GetDC(hwnd);
        if dc.is_null() {
            transition(0);
            return;
        }
        let mode = SetStretchBltMode(dc, HALFTONE);
        SetDCBrushColor(dc, 0x111315);
        FillRect(dc, &r, GetStockObject(DC_BRUSH));
        let rows = StretchDIBits(
            dc,
            (r.right - dw) / 2,
            (frame.center().y * dpi).round() as i32 - dh / 2,
            dw,
            dh,
            0,
            0,
            w,
            h,
            image.pixels().as_ptr().cast(),
            std::ptr::from_ref(&info).cast(),
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        SetStretchBltMode(dc, mode);
        GdiFlush();
        ReleaseDC(hwnd, dc);
        DwmFlush();
        transition(0);
        if rows > 0 {
            PRESENTED.with(|t| t.set(Some(Instant::now())));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encuadre() {
        let r = RECT {
            right: 960,
            bottom: 600,
            ..Default::default()
        };
        assert_eq!(fit(1440, 1080, &r), (800, 600));
        assert_eq!(fit(1080, 1440, &r), (450, 600));
        assert_eq!(fit(128, 96, &r), (128, 96));
        assert_eq!(fit(32768, 1, &r), (960, 1));
    }
}
