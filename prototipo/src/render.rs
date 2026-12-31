use anyhow::{Context, Result, ensure};
use eframe::{
    egui,
    glow::{self, HasContext},
};
use libmpv2_sys as sys;
use std::{
    cell::RefCell,
    ffi::{CStr, c_char, c_void},
    ptr,
    sync::Arc,
};

type Loader = Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;
struct Render {
    raw: *mut sys::mpv_render_context,
    _mpv: Arc<libmpv2::Mpv>,
    _loader: Box<Loader>,
    _wake: Box<egui::Context>,
}
// El contexto GL pertenece al hilo de pintura de eframe. Nunca transferirlo a mpv.
thread_local! {static GL:RefCell<Option<Render>>=const {RefCell::new(None)};}
unsafe extern "C" fn load(p: *mut c_void, name: *const c_char) -> *mut c_void {
    // mpv recibe punteros estables a las cajas conservadas hasta context_free.
    unsafe { (&*p.cast::<Loader>())(CStr::from_ptr(name)).cast_mut() }
}
unsafe extern "C" fn wake(p: *mut c_void) {
    unsafe { (&*p.cast::<egui::Context>()).request_repaint() }
}
fn param(type_: sys::mpv_render_param_type, data: *mut c_void) -> sys::mpv_render_param {
    sys::mpv_render_param { type_, data }
}
pub fn start(cc: &eframe::CreationContext<'_>, mpv: Arc<libmpv2::Mpv>) -> Result<()> {
    let mut loader = Box::new(cc.get_proc_address.clone().context("Falta OpenGL")?);
    let mut init = sys::mpv_opengl_init_params {
        get_proc_address: Some(load),
        get_proc_address_ctx: ptr::from_mut(&mut *loader).cast(),
    };
    let mut args = [
        param(
            sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
            c"opengl".as_ptr().cast_mut().cast(),
        ),
        param(
            sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
            ptr::from_mut(&mut init).cast(),
        ),
        param(0, ptr::null_mut()),
    ];
    let mut raw = ptr::null_mut();
    let mut ctx = Box::new(cc.egui_ctx.clone());
    // La lista termina en INVALID. mpv consume los parámetros durante la llamada.
    unsafe {
        let rc = sys::mpv_render_context_create(&mut raw, mpv.ctx.as_ptr(), args.as_mut_ptr());
        ensure!(rc >= 0, "No se pudo iniciar OpenGL ({rc})");
        sys::mpv_render_context_set_update_callback(
            raw,
            Some(wake),
            ptr::from_mut(&mut *ctx).cast(),
        );
    }
    GL.set(Some(Render {
        raw,
        _mpv: mpv,
        _loader: loader,
        _wake: ctx,
    }));
    Ok(())
}
pub fn paint(ui: &egui::Ui) {
    ui.painter().add(egui::PaintCallback {
        rect: ui.max_rect(),
        callback: Arc::new(eframe::egui_glow::CallbackFn::new(|info, painter| {
            let [w, h] = info.screen_size_px;
            if w == 0 || h == 0 {
                return;
            }
            GL.with_borrow(|slot| {
                if let Some(r) = slot {
                    let mut fbo = sys::mpv_opengl_fbo {
                        fbo: 0,
                        w: w as i32,
                        h: h as i32,
                        internal_format: 0,
                    };
                    let mut flip = 1i32;
                    let mut args = [
                        param(
                            sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
                            ptr::from_mut(&mut fbo).cast(),
                        ),
                        param(
                            sys::mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
                            ptr::from_mut(&mut flip).cast(),
                        ),
                        param(0, ptr::null_mut()),
                    ];
                    // Glow restablece su estado después del callback. Se dibuja en el backbuffer.
                    unsafe {
                        let gl = painter.gl();
                        gl.disable(glow::SCISSOR_TEST);
                        gl.disable(glow::BLEND);
                        gl.use_program(None);
                        gl.bind_vertex_array(None);
                        sys::mpv_render_context_update(r.raw);
                        sys::mpv_render_context_render(r.raw, args.as_mut_ptr());
                    }
                }
            })
        })),
    });
}
impl Drop for Render {
    fn drop(&mut self) {
        unsafe {
            sys::mpv_render_context_set_update_callback(self.raw, None, ptr::null_mut());
            sys::mpv_render_context_free(self.raw);
        }
    }
}
pub fn stop() {
    GL.set(None);
}
