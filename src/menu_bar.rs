//! The bar at the top of the flat desktop: the current workspace and the local time.

use crate::text::{text_width, Painting, TextPainter, UiFont};
use crate::{PresentationMode, SpheradianRenderer};

/// Height of the bar in logical pixels.
pub const HEIGHT: f32 = 28.0;
const FONT_SIZE: f32 = 16.0;
/// Space between the text and the ends of the bar.
const GAP: f32 = 12.0;

/// What the bar says, and for which screen it was painted.
#[derive(Clone, Debug, PartialEq)]
struct Content {
    workspace: String,
    clock: String,
    /// Width of the screen in pixels.
    width: u32,
    scale: f32,
}

fn paint(font: &UiFont, content: &Content) -> Painting {
    let scale = content.scale;
    let mut painting = Painting::new(content.width as f32, HEIGHT * scale);
    let (size, gap) = (FONT_SIZE * scale, GAP * scale);
    painting.text(font, &content.workspace, gap, size);
    let clock = content.width as f32 - gap - text_width(font, &content.clock, size);
    painting.text(font, &content.clock, clock.max(0.0), size);
    painting
}

fn clock(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02}")
}

#[cfg(not(target_arch = "wasm32"))]
fn local_clock() -> String {
    let now = jiff::ZonedDateTime::now();
    clock(
        now.hour().unsigned_abs().into(),
        now.minute().unsigned_abs().into(),
    )
}

#[cfg(target_arch = "wasm32")]
fn local_clock() -> String {
    let now = js_sys::Date::new_0();
    clock(now.get_hours(), now.get_minutes())
}

pub struct MenuBar {
    pipeline: wgpu::RenderPipeline,
    shown: Option<(Content, wgpu::BindGroup)>,
}

impl MenuBar {
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        painter: &TextPainter,
        format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Menu Bar Pipeline Layout"),
            bind_group_layouts: &[None, None, Some(&painter.layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Menu Bar Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_minimap_bg"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_menu_bar"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            // The bar is above every window, whatever their depth.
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
        Self {
            pipeline,
            shown: None,
        }
    }

    /// Draws the bar over everything else at the top of the screen.
    pub fn draw(&self, rpass: &mut wgpu::RenderPass<'_>) {
        let Some((content, bind_group)) = &self.shown else {
            return;
        };
        let height = (HEIGHT * content.scale).round();
        rpass.set_viewport(0.0, 0.0, content.width as f32, height, 0.0, 1.0);
        rpass.set_pipeline(&self.pipeline);
        rpass.set_bind_group(2, bind_group, &[]);
        rpass.draw(0..6, 0..1);
    }
}

impl SpheradianRenderer {
    /// Whether a point of the screen, in pixels, is on the bar. A click there keeps the focus
    /// where it is.
    pub fn is_on_menu_bar(&self, (_, y): (f32, f32)) -> bool {
        let height = HEIGHT * self.window.scale_factor() as f32;
        self.presentation_mode == PresentationMode::Planisphere2D && y < height
    }

    fn menu_bar_content(&self) -> Content {
        let workspace = self.galaxies.get(self.current_galaxy);
        Content {
            workspace: workspace.map_or_else(String::new, |galaxy| galaxy.name.clone()),
            clock: local_clock(),
            width: self.config.width,
            scale: self.window.scale_factor() as f32,
        }
    }

    /// Whether the bar is on the screen and the minute has changed.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn menu_bar_is_late(&self) -> bool {
        let shown = self.menu_bar.shown.as_ref();
        self.presentation_mode == PresentationMode::Planisphere2D
            && shown.is_some_and(|(content, _)| content.clock != local_clock())
    }

    /// Paints the bar again if it no longer says the right thing.
    pub fn refresh_menu_bar(&mut self) {
        if self.presentation_mode != PresentationMode::Planisphere2D {
            return;
        }
        let content = self.menu_bar_content();
        let shown = self.menu_bar.shown.as_ref();
        if shown.is_some_and(|(shown, _)| *shown == content) {
            return;
        }
        let painting = paint(&self.text_painter.font, &content);
        let bind_group = self
            .text_painter
            .upload(&self.device, &self.queue, &painting);
        self.menu_bar.shown = Some((content, bind_group));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::load_font;

    fn painted(workspace: &str, clock: &str) -> Painting {
        let content = Content {
            workspace: workspace.to_string(),
            clock: clock.to_string(),
            width: 1000,
            scale: 1.0,
        };
        paint(&load_font().expect("the font"), &content)
    }

    #[test]
    fn clock_has_two_digits_for_hours_and_minutes() {
        assert_eq!(clock(7, 5), "07:05");
        assert_eq!(clock(23, 59), "23:59");
    }

    #[test]
    fn workspace_is_on_the_left_and_the_clock_on_the_right() {
        let has_ink = |bytes: &[u8]| bytes.iter().any(|byte| *byte > 0);
        let (left, right) = painted("Prime", "").split(500);
        assert!(has_ink(&left) && !has_ink(&right));
        let (left, right) = painted("", "23:59").split(900);
        assert!(!has_ink(&left) && has_ink(&right));
        let (_, margin) = painted("", "23:59").split(1000 - GAP as usize + 1);
        assert!(!has_ink(&margin), "the clock leaves its margin free");
    }
}
