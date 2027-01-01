use anyhow::{Result, ensure};
use eframe::{egui, egui_wgpu::RenderState};
use resvg::usvg;
use vello_svg::vello::{
    AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene,
    kurbo::{Affine, Rect},
    low_level::vello_encoding::Transform,
    peniko::{Color, Fill},
};

#[path = "svg_filters.rs"]
mod filters;
use vello_svg::{
    RenderSink,
    kurbo::{Shape, Stroke},
    peniko::{BlendMode, Brush, ImageAlphaType, ImageBrush, ImageData, ImageFormat},
};

struct Parent {
    scene: Scene,
    transform: Affine,
    filters: Vec<std::sync::Arc<usvg::filter::Filter>>,
}

struct Layers<'a> {
    gpu: &'a RenderState,
    engine: &'a mut Engine,
    scene: Scene,
    parents: Vec<Option<Parent>>,
    incomplete: bool,
}

impl RenderSink for Layers<'_> {
    fn begin_group(&mut self, group: &usvg::Group) {
        self.parents
            .push((!group.filters().is_empty()).then(|| Parent {
                scene: std::mem::take(&mut self.scene),
                transform: vello_svg::util::to_affine(&group.abs_transform()),
                filters: group.filters().to_vec(),
            }));
    }
    fn end_group(&mut self) {
        let Some(mut parent) = self.parents.pop().flatten() else {
            return;
        };
        for filter in &parent.filters {
            match filters::apply(self.gpu, self.engine, parent.transform, filter, &self.scene) {
                Ok(filtered) => self.scene = filtered,
                Err(_) => self.incomplete = true,
            }
        }
        parent.scene.append(&self.scene, None);
        self.scene = parent.scene;
    }
    fn push_layer(
        &mut self,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        shape: &impl Shape,
    ) {
        self.scene
            .push_layer(Fill::NonZero, blend, alpha, transform, shape);
    }
    fn pop_layer(&mut self) {
        self.scene.pop_layer();
    }
    fn fill(
        &mut self,
        fill: Fill,
        transform: Affine,
        brush: &Brush,
        brush_transform: Affine,
        shape: &impl Shape,
    ) {
        self.scene
            .fill(fill, transform, brush, Some(brush_transform), shape);
    }
    fn stroke(
        &mut self,
        stroke: &Stroke,
        transform: Affine,
        brush: &Brush,
        brush_transform: Affine,
        shape: &impl Shape,
    ) {
        self.scene
            .stroke(stroke, transform, brush, Some(brush_transform), shape);
    }
    fn draw_image(&mut self, img: &usvg::Image, transform: Affine) {
        use usvg::ImageKind::*;
        let bytes = match img.kind() {
            PNG(b) | JPEG(b) | GIF(b) | WEBP(b) => b,
            SVG(_) => return,
        };
        match embedded(bytes) {
            Ok(brush) => self.scene.draw_image(&brush, transform),
            Err(_) => self.incomplete = true,
        }
    }
}

fn embedded(bytes: &[u8]) -> Result<ImageBrush> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let (width, height) = reader.into_dimensions()?;
    ensure!(
        width <= 8192 && height <= 8192 && width * height <= 16_000_000,
        "Imagen SVG demasiado grande"
    );
    let rgba = image::load_from_memory(bytes)?.into_rgba8();
    Ok(ImageBrush::new(ImageData {
        data: rgba.into_raw().into(),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width,
        height,
    }))
}

pub struct Engine {
    renderer: Renderer,
    pipeline: Option<wgpu::ComputePipeline>,
    images: Vec<ImageData>,
}

impl Engine {
    pub fn new(gpu: &RenderState) -> Result<Box<Self>> {
        let renderer = Renderer::new(
            &gpu.device,
            RendererOptions {
                antialiasing_support: AaSupport::area_only(),
                ..Default::default()
            },
        )?;
        Ok(Box::new(Self {
            renderer,
            pipeline: None,
            images: vec![],
        }))
    }
}

pub struct Svg {
    pub incomplete: bool,
    gpu: RenderState,
    engine: Option<Box<Engine>>,
    scene: Scene,
    original: Vec<Transform>,
    size: [f32; 2],
    target: Option<(wgpu::Texture, egui::TextureId)>,
    last: Option<Transform>,
}

impl Svg {
    // Se prepara en el hilo de carga, sin bloquear la interfaz al compilar shaders.
    pub fn new(
        gpu: &RenderState,
        tree: &usvg::Tree,
        engine: Option<Box<Engine>>,
    ) -> Result<Box<Self>> {
        let [w, h] = [tree.size().width(), tree.size().height()];
        let mut engine = match engine {
            Some(ready) => ready,
            None => Engine::new(gpu)?,
        };
        let mut layers = Layers {
            gpu, engine: &mut engine, scene: Scene::new(), parents: vec![],
            incomplete: !tree.masks().is_empty() || !tree.patterns().is_empty()
                || tree.clip_paths().iter().any(|clip| clip.clip_path().is_some()
                    || !clip.transform().is_identity()
                    || !matches!(clip.root().children(), [usvg::Node::Path(p)] if p.abs_transform().is_identity())),
        };
        layers.scene.push_clip_layer(
            Fill::NonZero,
            Affine::IDENTITY,
            &Rect::new(0., 0., w.into(), h.into()),
        );
        vello_svg::append_tree_with(&mut layers, tree, &mut |sink, _| sink.incomplete = true);
        let Layers {
            mut scene,
            incomplete,
            ..
        } = layers;
        scene.pop_layer();
        Ok(Box::new(Self {
            incomplete,
            gpu: gpu.clone(),
            engine: Some(engine),
            original: scene.encoding().transforms.clone(),
            scene,
            size: [w, h],
            target: None,
            last: None,
        }))
    }

    // Reutilizar los shaders sin retener las sombras del documento anterior.
    pub fn release_engine(mut self: Box<Self>) -> Option<Box<Engine>> {
        let mut engine = self.engine.take()?;
        for image in engine.images.drain(..) {
            engine.renderer.unregister_texture(image);
        }
        Some(engine)
    }

    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|(tex, _)| tex)
    }

    fn clear(&mut self) {
        if let Some((_, id)) = self.target.take() {
            self.gpu.renderer.write().free_texture(&id);
        }
        self.last = None;
    }

    pub fn draw(
        &mut self,
        ui: &egui::Ui,
        frame: egui::Rect,
        rotation: u32,
        flip: bool,
    ) -> Result<egui::Rect> {
        let window = ui.max_rect();
        let dpi = ui.ctx().pixels_per_point();
        let pixels = window.size() * dpi;
        let [width, height] = [pixels.x, pixels.y].map(|n| (n.round() as u32).max(1));
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        ensure!(
            width <= max && height <= max,
            "Ventana fuera del límite de la GPU"
        );
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        if self.texture().is_none_or(|t| t.size() != size) {
            self.clear();
            let tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("SVG"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
            });
            let id = self.gpu.renderer.write().register_native_texture(
                &self.gpu.device,
                &tex.create_view(&Default::default()),
                wgpu::FilterMode::Nearest,
            );
            self.target = Some((tex, id));
        }

        let x = super::turn(egui::vec2(if flip { -1. } else { 1. }, 0.), rotation)
            * (frame.width() * dpi / self.size[0]);
        let y = super::turn(egui::vec2(0., 1.), rotation) * (frame.height() * dpi / self.size[1]);
        let origin =
            (frame.center() - window.min) * dpi - (x * self.size[0] + y * self.size[1]) * 0.5;
        let view = Transform {
            matrix: [x.x, x.y, y.x, y.y],
            translation: origin.into(),
        };
        let (tex, id) = self.target.as_ref().unwrap();
        if self.last != Some(view) {
            // Siempre desde las matrices originales para no acumular error al hacer zoom.
            for (dest, source) in self
                .scene
                .encoding_mut()
                .transforms
                .iter_mut()
                .zip(&self.original)
            {
                *dest = view * *source;
            }
            self.engine.as_mut().unwrap().renderer.render_to_texture(
                &self.gpu.device,
                &self.gpu.queue,
                &self.scene,
                &tex.create_view(&Default::default()),
                &RenderParams {
                    base_color: Color::TRANSPARENT,
                    width,
                    height,
                    antialiasing_method: AaConfig::Area,
                },
            )?;
            self.last = Some(view);
        }
        ui.painter().image(
            *id,
            window,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
        Ok(window)
    }
}

impl Drop for Svg {
    fn drop(&mut self) {
        self.clear();
    }
}
