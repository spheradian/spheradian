//! Draws the bars of the flat desktop, which are painted by `menu_bar.rs` and `taskbar.rs`.

use crate::text::TextPainter;

pub struct BarRenderer {
    pipeline: wgpu::RenderPipeline,
}

/// Where a bar is on the screen, in pixels.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BarPlace {
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl BarPlace {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        (0.0..self.width).contains(&x) && (self.top..self.top + self.height).contains(&y)
    }
}

impl BarRenderer {
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        painter: &TextPainter,
        format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Bar Pipeline Layout"),
            bind_group_layouts: &[None, None, Some(&painter.layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Bar Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_minimap_bg"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_bar"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            // Bars are above every window, whatever their depth.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline }
    }

    /// Draws a bar over everything else.
    pub fn draw(&self, rpass: &mut wgpu::RenderPass<'_>, bar: &wgpu::BindGroup, place: BarPlace) {
        rpass.set_viewport(0.0, place.top, place.width, place.height, 0.0, 1.0);
        rpass.set_pipeline(&self.pipeline);
        rpass.set_bind_group(2, bar, &[]);
        rpass.draw(0..6, 0..1);
    }
}
