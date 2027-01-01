use super::*;
use anyhow::{Context, bail};
use usvg::filter::{CompositeOperator, Filter, Input, Kind};
use vello_svg::vello::peniko::{ImageAlphaType, ImageBrush, ImageQuality};
use wgpu::util::DeviceExt;

pub(super) fn pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::include_wgsl!("svg.wgsl"));
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Filtros SVG"),
        layout: None,
        module: &module,
        entry_point: None,
        compilation_options: Default::default(),
        cache: None,
    })
}

struct Effects<'a> {
    gpu: &'a RenderState,
    shader: &'a wgpu::ComputePipeline,
    size: wgpu::Extent3d,
    scale: [f32; 2],
}

fn paint(c: usvg::Color, alpha: f32) -> [f32; 4] {
    let k = alpha / 255.;
    [
        c.red as f32 * k,
        c.green as f32 * k,
        c.blue as f32 * k,
        alpha,
    ]
}

impl Effects<'_> {
    fn texture(&self) -> wgpu::Texture {
        self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Capa SVG"),
            size: self.size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    fn pass(
        &self,
        a: &wgpu::Texture,
        b: &wgpu::Texture,
        op: [f32; 4],
        color: [f32; 4],
    ) -> wgpu::Texture {
        let out = self.texture();
        let device = &self.gpu.device;
        let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Parámetros SVG"),
            contents: bytemuck::cast_slice(&[op, color]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let views = [a, b, &out].map(|t| t.create_view(&Default::default()));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.shader.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(self.shader);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(self.size.width.div_ceil(8), self.size.height.div_ceil(8), 1);
        }
        self.gpu.queue.submit([encoder.finish()]);
        out
    }

    fn blur(&self, src: &wgpu::Texture, x: f32, y: f32) -> wgpu::Texture {
        let mut output = src.clone();
        for (op, sigma) in [(1., x * self.scale[0]), (2., y * self.scale[1])] {
            if sigma >= 0.01 {
                output = self.pass(&output, &output, [op, sigma, 0., 0.], [0.; 4]);
            }
        }
        output
    }

    fn offset(&self, src: &wgpu::Texture, dx: f32, dy: f32) -> wgpu::Texture {
        if dx == 0. && dy == 0. {
            return src.clone();
        }
        self.pass(
            src,
            src,
            [3., dx * self.scale[0], dy * self.scale[1], 0.],
            [0.; 4],
        )
    }

    fn run(&self, filter: &Filter, source: &wgpu::Texture) -> Result<(wgpu::Texture, bool)> {
        let steps = filter.primitives();
        let mut results = std::collections::HashMap::<&str, wgpu::Texture>::new();
        let mut foreground = false;
        let mut output = source.clone();
        for (index, step) in steps.iter().enumerate() {
            let last = index + 1 == steps.len();
            let input = |key: &Input| -> Result<wgpu::Texture> {
                Ok(match key {
                    Input::SourceGraphic => source.clone(),
                    Input::SourceAlpha => self.pass(source, source, [0.; 4], [0.; 4]),
                    Input::Reference(name) => results
                        .get(name.as_str())
                        .context("Entrada SVG ausente")?
                        .clone(),
                })
            };
            output = match step.kind() {
                Kind::GaussianBlur(f) => {
                    self.blur(&input(f.input())?, f.std_dev_x().get(), f.std_dev_y().get())
                }
                Kind::Offset(f) => self.offset(&input(f.input())?, f.dx(), f.dy()),
                Kind::Flood(f) => self.pass(
                    source,
                    source,
                    [4., 0., 0., 0.],
                    paint(f.color(), f.opacity().get()),
                ),
                Kind::Composite(f) => {
                    use CompositeOperator::*;
                    let (op, k) = match f.operator() {
                        Over => (5., [0.; 4]),
                        In => (6., [0.; 4]),
                        Out => (7., [0.; 4]),
                        Atop => (8., [0.; 4]),
                        Xor => (9., [0.; 4]),
                        Arithmetic { k1, k2, k3, k4 } => (11., [k1, k2, k3, k4]),
                    };
                    self.pass(
                        &input(f.input1())?,
                        &input(f.input2())?,
                        [op, 0., 0., 0.],
                        k,
                    )
                }
                Kind::Merge(f) => {
                    let mut items = f.inputs();
                    // El contorno sobre la sombra sigue siendo un trazado a cualquier zoom.
                    if last && items.len() > 1 && items.last() == Some(&Input::SourceGraphic) {
                        foreground = true;
                        items = &items[..items.len() - 1];
                    }
                    let mut merged = input(items.first().context("feMerge vacío")?)?;
                    for item in &items[1..] {
                        merged = self.pass(&input(item)?, &merged, [5., 0., 0., 0.], [0.; 4]);
                    }
                    merged
                }
                Kind::DropShadow(f) => {
                    let src = input(f.input())?;
                    let blur = self.blur(&src, f.std_dev_x().get(), f.std_dev_y().get());
                    let shifted = self.offset(&blur, f.dx(), f.dy());
                    let shadow = self.pass(
                        &shifted,
                        &shifted,
                        [10., 0., 0., 0.],
                        paint(f.color(), f.opacity().get()),
                    );
                    if last && f.input() == &Input::SourceGraphic {
                        foreground = true;
                        shadow
                    } else {
                        self.pass(&src, &shadow, [5., 0., 0., 0.], [0.; 4])
                    }
                }
                _ => bail!("Filtro SVG no compatible: {}", filter.id()),
            };
            results.retain(|name, _| {
                let input = Input::Reference(name.to_string());
                steps[index + 1..]
                    .iter()
                    .any(|s| s.kind().has_input(&input))
            });
            ensure!(results.len() < 16, "Demasiadas capas SVG simultáneas");
            results.insert(step.result(), output.clone());
        }
        Ok((output, foreground))
    }
}

pub(super) fn apply(
    gpu: &RenderState,
    engine: &mut Engine,
    transform: Affine,
    filter: &Filter,
    source: &Scene,
) -> Result<Scene> {
    let shader = engine.pipeline.get_or_insert_with(|| pipeline(&gpu.device));
    let renderer = &mut engine.renderer;
    let rect = filter.rect();
    let w = rect.width();
    let h = rect.height();
    // Muestrear la parte difusa según el radio, sin reservar el tamaño del zoom.
    let mut scale = 1024. / w.max(h);
    for step in filter.primitives() {
        let sigma = match step.kind() {
            Kind::GaussianBlur(f) => f.std_dev_x().get().min(f.std_dev_y().get()),
            Kind::DropShadow(f) => f.std_dev_x().get().min(f.std_dev_y().get()),
            _ => continue,
        };
        if sigma > 0. {
            scale = scale.min(8. / sigma);
        }
    }
    let [width, height] = [w, h].map(|x| (x * scale).ceil().clamp(1., 1024.) as u32);
    let effects = Effects {
        gpu,
        shader,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        scale: [width as f32 / w, height as f32 / h],
    };
    let placement = transform
        * Affine::translate((rect.x() as f64, rect.y() as f64))
        * Affine::scale_non_uniform(w as f64 / width as f64, h as f64 / height as f64);
    ensure!(
        placement.determinant().is_finite() && placement.determinant() != 0.,
        "Transformación SVG inválida"
    );
    let mut local = Scene::new();
    local.append(source, Some(placement.inverse()));
    let texture = effects.texture();
    renderer.render_to_texture(
        &gpu.device,
        &gpu.queue,
        &local,
        &texture.create_view(&Default::default()),
        &RenderParams {
            base_color: Color::TRANSPARENT,
            width,
            height,
            antialiasing_method: AaConfig::Area,
        },
    )?;
    let (filtered, foreground) = effects.run(filter, &texture)?;
    let mut data = renderer.register_texture(filtered);
    data.alpha_type = ImageAlphaType::AlphaPremultiplied;
    engine.images.push(data.clone());
    let brush = ImageBrush::new(data).with_quality(ImageQuality::High);
    let mut scene = Scene::new();
    scene.draw_image(&brush, placement);
    if foreground {
        scene.append(source, None);
    }
    Ok(scene)
}
