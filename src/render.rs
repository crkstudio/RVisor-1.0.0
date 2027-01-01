use anyhow::{Result, ensure};
use eframe::{egui, egui_wgpu::RenderState};
use libmpv2_sys as sys;
use std::{ffi::c_void, ptr, sync::Arc};

pub struct Render {
    raw: *mut sys::mpv_render_context,
    _mpv: Arc<libmpv2::Mpv>,
    _wake: Box<egui::Context>,
    gpu: RenderState,
    pixels: Vec<u32>,
    target: Option<(wgpu::Texture, egui::TextureId)>,
}
unsafe extern "C" fn wake(p: *mut c_void) {
    unsafe { (&*p.cast::<egui::Context>()).request_repaint() }
}
fn param(type_: sys::mpv_render_param_type, data: *mut c_void) -> sys::mpv_render_param {
    sys::mpv_render_param { type_, data }
}

impl Render {
    pub fn new(gpu: RenderState, context: egui::Context, mpv: Arc<libmpv2::Mpv>) -> Result<Self> {
        let mut args = [
            param(
                sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                c"sw".as_ptr().cast_mut().cast(),
            ),
            param(0, ptr::null_mut()),
        ];
        let mut raw = ptr::null_mut();
        let mut ctx = Box::new(context);
        // La caja del callback y el reproductor viven hasta context_free.
        unsafe {
            let rc = sys::mpv_render_context_create(&mut raw, mpv.ctx.as_ptr(), args.as_mut_ptr());
            ensure!(rc >= 0, "No se pudo iniciar la salida de mpv ({rc})");
            sys::mpv_render_context_set_update_callback(
                raw,
                Some(wake),
                ptr::from_mut(&mut *ctx).cast(),
            );
        }
        Ok(Self {
            raw,
            _mpv: mpv,
            _wake: ctx,
            gpu,
            pixels: vec![],
            target: None,
        })
    }
    pub fn clear(&mut self) {
        if let Some((_, id)) = self.target.take() {
            self.gpu.renderer.write().free_texture(&id);
        }
        self.pixels = vec![];
    }
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|(tex, _)| tex)
    }
    pub fn upload(
        &mut self,
        pixels: egui::Vec2,
        thumb: Option<(u64, crate::Bus)>,
    ) -> Result<egui::TextureId> {
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        let shrink = (max as f32 / pixels.max_elem()).min(1.);
        let [w, h] = [pixels.x, pixels.y].map(|v| ((v * shrink).round() as u32).clamp(1, max));
        ensure!(
            u64::from(w) * u64::from(h) <= 64_000_000,
            "Video demasiado grande"
        );
        let size = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let resized = self.texture().is_none_or(|tex| tex.size() != size);
        let changed = unsafe { sys::mpv_render_context_update(self.raw) } != 0;
        if resized || changed {
            let mut dims = [w as i32, h as i32];
            let mut stride = w as usize * 4;
            self.pixels.resize(w as usize * h as usize, 0);
            // mpv exige alineación de 4 bytes para rgb0. No define el byte de relleno.
            let mut args = [
                param(
                    sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_SIZE,
                    dims.as_mut_ptr().cast(),
                ),
                param(
                    sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_FORMAT,
                    c"rgb0".as_ptr().cast_mut().cast(),
                ),
                param(
                    sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_STRIDE,
                    ptr::from_mut(&mut stride).cast(),
                ),
                param(
                    sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_POINTER,
                    self.pixels.as_mut_ptr().cast(),
                ),
                param(0, ptr::null_mut()),
            ];
            let rc = unsafe { sys::mpv_render_context_render(self.raw, args.as_mut_ptr()) };
            ensure!(rc >= 0, "Error al dibujar el video ({rc})");
            for pixel in &mut self.pixels {
                *pixel |= 0xff000000;
            }
            if resized {
                let tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("mpv"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let mut renderer = self.gpu.renderer.write();
                if let Some((_, id)) = self.target.take() {
                    renderer.free_texture(&id);
                }
                let id = renderer.register_native_texture(
                    &self.gpu.device,
                    &tex.create_view(&Default::default()),
                    wgpu::FilterMode::Linear,
                );
                self.target = Some((tex, id));
            }
            let tex = self.texture().unwrap();
            self.gpu.queue.write_texture(
                tex.as_image_copy(),
                bytemuck::cast_slice(&self.pixels),
                wgpu::TexelCopyBufferLayout {
                    bytes_per_row: Some(w * 4),
                    ..Default::default()
                },
                size,
            );
        }
        if let Some((id, bus)) = thumb {
            let mut data = Vec::with_capacity(64 * 48 * 4);
            let step = (w / 96).min(h / 80).clamp(1, 16);
            if w >= 64 && h >= 48 {
                for y in 0..48 {
                    for x in 0..64 {
                        let row = (h - 48 * step) / 2 + y * step;
                        let col = (w - 64 * step) / 2 + x * step;
                        data.extend_from_slice(
                            &self.pixels[(row * w + col) as usize].to_le_bytes(),
                        );
                    }
                }
                bus.send(crate::Event::Thumbnail(id, data));
            }
        }
        Ok(self.target.as_ref().unwrap().1)
    }
}
impl Drop for Render {
    fn drop(&mut self) {
        self.clear();
        unsafe {
            sys::mpv_render_context_set_update_callback(self.raw, None, ptr::null_mut());
            sys::mpv_render_context_free(self.raw);
        }
    }
}
