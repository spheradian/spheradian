#![forbid(unsafe_code)]

mod bar;
mod camera;
#[cfg(not(target_arch = "wasm32"))]
mod client_cursor;
#[cfg(not(target_arch = "wasm32"))]
mod client_windows;
mod flat_desktop;
mod galaxy;
#[cfg(not(target_arch = "wasm32"))]
mod gles_desktop;
mod menu_bar;
mod minimap;
mod overview;
mod security;
mod sphere_env;
mod taskbar;
mod text;
mod title_strip;
mod warp;
#[cfg(not(target_arch = "wasm32"))]
mod wayland;
mod window3d;
mod window_drag;
mod window_frame;

use bar::BarRenderer;
use bytemuck::{Pod, Zeroable};
use camera::SphereCamera;
use galaxy::{
    cycle_galaxy, demo_universe, galaxy_at, spherical_to_local, Galaxy, GalaxyId, GalaxyVisibility,
    HaloStyle, ViewContext, GALAXY_RADIUS, PRIME_GALAXY, UNIVERSE_RADIUS,
};
use menu_bar::MenuBar;
use minimap::MiniGlobeHud;
use overview::{pick_galaxy, trust_links, CosmicOverview};
use security::{
    validate_surface_buffer, verify_shader_source_integrity, SecureClipboardVault,
    SecurityAuditReport, SecurityPolicy, TrustDomain,
};
use spheradian_core::{
    desktop::Desktop,
    domain::{PresentationMode, WindowId, WorkspaceId},
    focus::FocusHistory,
    planisphere::FlatCardRect,
    search::{SearchItem, SearchKind, UniversalSearchIndex},
};
use sphere_env::{generate_halo_grid, generate_matrix_code_volume, GridVertex, MatrixVertex};
use std::collections::HashSet;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
// `std::time::Instant` is unavailable on `wasm32-unknown-unknown`; `web-time` wraps
// `performance.now()` there and re-exports the std type everywhere else.
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use taskbar::Taskbar;
use text::TextPainter;
use title_strip::TitleStrip;
use warp::{aim_target, WarpGesture, WarpJump};
#[cfg(target_arch = "wasm32")]
use web_time::Instant;
use wgpu::util::DeviceExt;
use window3d::{generate_demo_window_rgba, intersect_flat_rect, SphericalWindow, WindowVertex};
use window_frame::Frame;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId as WinitWindowId};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct GlobalsUniform {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    params: [f32; 4],
    camera_forward: [f32; 4],
    window_shields: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct WindowStateUniform {
    state: [f32; 4],
    trust_color: [f32; 4],
    frame: [f32; 4],
}

/// Session startup configuration parsed from CLI flags and environment variables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StartupConfig {
    initial_mode: PresentationMode,
    reduced_motion: bool,
    #[cfg(not(target_arch = "wasm32"))]
    spawn_command: Option<String>,
    /// Opens the fixed desktop, which Smithay draws. The other modes (`--mode=3d` and
    /// `--mode=planisphere`) open the scene instead.
    #[cfg(not(target_arch = "wasm32"))]
    fixed_desktop: bool,
}

impl StartupConfig {
    #[cfg(not(target_arch = "wasm32"))]
    fn from_env_and_args() -> Self {
        let legacy_auto_spawn = std::env::var_os("SPHERADIAN_AUTO_SPAWN").is_some();
        Self::parse_args(std::env::args().skip(1), legacy_auto_spawn)
    }

    #[cfg(target_arch = "wasm32")]
    fn from_env_and_args() -> Self {
        Self::default()
    }

    #[cfg(any(not(target_arch = "wasm32"), test))]
    fn parse_args<I, S>(args: I, legacy_auto_spawn: bool) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut cfg = Self::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            cfg.fixed_desktop = true;
            cfg.spawn_command = legacy_auto_spawn.then(|| "foot".to_string());
        }
        #[cfg(target_arch = "wasm32")]
        let _ = legacy_auto_spawn;

        for raw in args {
            let arg = raw.as_ref();
            #[cfg(not(target_arch = "wasm32"))]
            if arg.starts_with("--mode=") {
                let scene = ["--mode=3d", "--mode=sphere", "--mode=planisphere"];
                cfg.fixed_desktop = !scene.contains(&arg);
            }
            if arg == "--mode=2d" || arg == "--mode=planisphere" {
                cfg.initial_mode = PresentationMode::Planisphere2D;
            } else if arg == "--mode=3d" || arg == "--mode=sphere" {
                cfg.initial_mode = PresentationMode::Sphere3D;
            } else if arg == "--reduced-motion" {
                cfg.reduced_motion = true;
            } else if let Some(cmd) = arg.strip_prefix("--spawn=") {
                #[cfg(not(target_arch = "wasm32"))]
                if !cmd.trim().is_empty() {
                    cfg.spawn_command = Some(cmd.to_string());
                }
                #[cfg(target_arch = "wasm32")]
                let _ = cmd;
            }
        }
        cfg
    }
}

/// Windows in the sphere let a little of the scene shine through until they are used.
const SPHERE_OPACITY: f32 = 0.94;

struct WindowRenderEntry {
    win: SphericalWindow,
    state_buffer: wgpu::Buffer,
    strip: TitleStrip,
    #[cfg(not(target_arch = "wasm32"))]
    texture: wgpu::Texture,
    #[cfg(not(target_arch = "wasm32"))]
    tex_size: (u32, u32),
    #[cfg(not(target_arch = "wasm32"))]
    cached_rgba: Vec<u8>,
    #[cfg(not(target_arch = "wasm32"))]
    wayland_id: Option<u64>,
}

impl WindowRenderEntry {
    /// Whether an application draws this window. The others belong to the built-in demo.
    fn is_client(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.wayland_id.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }
}

/// Non-GPU pointer, keyboard, and window-interaction state carried across renderer rebuilds.
struct InteractionState {
    /// Pointer position in render-target pixels, as used for picking.
    cursor_pos: (f32, f32),
    /// Last pointer position in window pixels. Movement is measured here and only
    /// then scaled, so a change in the window-to-render scale cannot make a stale
    /// baseline jump.
    window_cursor_pos: Option<(f32, f32)>,
    right_mouse_down: bool,
    left_mouse_down: bool,
    middle_mouse_down: bool,
    free_look_mode: bool,
    shift_held: bool,
    ctrl_held: bool,
    keys_pressed: HashSet<KeyCode>,
    hovered_window: Option<usize>,
    hovered_uv: Option<(f32, f32)>,
    focused_window: Option<usize>,
    dragging_window: Option<usize>,
    window_drag: Option<window_drag::WindowDrag>,
    minimap_dragging: bool,
    minimap_drag_distance: f32,
    /// Left + right mouse chord for intergalactic travel.
    warp: WarpGesture,
    /// Button press in the Cosmic Zoom-Out overview, until it is released.
    overview_press: Option<OverviewPress>,
}

/// A pointer press inside the Cosmic Zoom-Out overview.
#[derive(Copy, Clone, Debug, PartialEq)]
struct OverviewPress {
    /// Window under the pointer when the left button was pressed: dragging moves it.
    window: Option<usize>,
    /// Pointer travel since the press, to tell a click from a drag.
    travel_px: f32,
}

/// Pointer travel below which a press and release count as a click.
const CLICK_SLOP_PX: f32 = 6.0;

impl InteractionState {
    fn new(width: u32, height: u32) -> Self {
        Self {
            cursor_pos: (width as f32 * 0.5, height as f32 * 0.5),
            window_cursor_pos: None,
            right_mouse_down: false,
            left_mouse_down: false,
            middle_mouse_down: false,
            free_look_mode: false,
            shift_held: false,
            ctrl_held: false,
            keys_pressed: HashSet::new(),
            hovered_window: None,
            hovered_uv: None,
            focused_window: Some(0),
            dragging_window: None,
            window_drag: None,
            minimap_dragging: false,
            minimap_drag_distance: 0.0,
            warp: WarpGesture::default(),
            overview_press: None,
        }
    }

    /// Records a pointer move at `window_pos` (window pixels) and returns the movement
    /// since the previous one in render-target pixels, using `scale` (render pixels per
    /// window pixel). Returns `None` for the first move.
    fn pointer_moved(&mut self, window_pos: (f32, f32), scale: (f32, f32)) -> Option<(f32, f32)> {
        let delta = self.window_cursor_pos.map(|last| {
            (
                (window_pos.0 - last.0) * scale.0,
                (window_pos.1 - last.1) * scale.1,
            )
        });
        self.window_cursor_pos = Some(window_pos);
        self.cursor_pos = (window_pos.0 * scale.0, window_pos.1 * scale.1);
        delta
    }

    /// Re-projects the cursor into render-target pixels after the scale changed.
    fn rescale_cursor(&mut self, scale: (f32, f32)) {
        if let Some(pos) = self.window_cursor_pos {
            self.cursor_pos = (pos.0 * scale.0, pos.1 * scale.1);
        }
    }

    /// Releases held keys, modifiers, mouse buttons, and active drags so they are not
    /// carried over as stuck if release events are missed while rendering is suspended.
    fn release_held(&mut self) {
        self.keys_pressed.clear();
        self.left_mouse_down = false;
        self.right_mouse_down = false;
        self.middle_mouse_down = false;
        self.shift_held = false;
        self.ctrl_held = false;
        self.dragging_window = None;
        self.window_drag = None;
        self.minimap_dragging = false;
        self.hovered_uv = None;
        self.warp.cancel();
        self.overview_press = None;
    }
}

/// Scales `width` x `height` down uniformly so neither side exceeds `max_dim`.
///
/// Browser canvases follow the page size times the device pixel ratio, which can
/// exceed the device's texture limit on large high-DPI screens. Scaling both sides by
/// the same factor keeps the aspect ratio, so the image is stretched evenly back to
/// the canvas and pointer positions map back with one factor.
fn fit_within_texture_limit(width: u32, height: u32, max_dim: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= max_dim || max_dim == 0 {
        return (width, height);
    }
    let scale = f64::from(max_dim) / f64::from(longest);
    let fit = |side: u32| ((f64::from(side) * scale).round() as u32).clamp(1, max_dim);
    (fit(width), fit(height))
}

/// Returns `true` when enough time has elapsed since `last_attempt` to retry recovery.
fn should_attempt_recovery(
    last_attempt: Option<Instant>,
    now: Instant,
    interval: Duration,
) -> bool {
    last_attempt.is_none_or(|last| now.duration_since(last) >= interval)
}

struct SpheradianRenderer {
    window: Arc<Window>,
    instance: wgpu::Instance,
    /// `None` only between losing the surface and successfully recreating it.
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    /// Graphics API in use, shown in the browser build (WebGPU or WebGL2).
    #[cfg(target_arch = "wasm32")]
    adapter_backend: wgpu::Backend,
    /// Set by wgpu when the device is lost. Every GPU resource in this renderer is
    /// then invalid and the renderer must be rebuilt (see `SpheradianApp::recover_from_device_loss`).
    device_lost: Arc<AtomicBool>,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth_view: wgpu::TextureView,

    camera: SphereCamera,
    globals_buffer: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,

    // 3D Mini-Globe HUD (in the bottom-right corner)
    minimap: MiniGlobeHud,
    minimap_globals_buffer: wgpu::Buffer,
    minimap_globals_bind_group: wgpu::BindGroup,
    minimap_bg_pipeline: wgpu::RenderPipeline,

    grid_pipeline: wgpu::RenderPipeline,
    grid_vertex_buffer: wgpu::Buffer,
    /// Vertex range of the universe boundary in `grid_vertex_buffer`.
    universe_grid_range: Range<u32>,
    /// Vertex range of each galaxy's halo in `grid_vertex_buffer`, indexed by galaxy id.
    galaxy_grid_ranges: Vec<Range<u32>>,
    /// Vertex range of each galaxy's sparse, faint beacon outline, indexed by galaxy id.
    galaxy_beacon_ranges: Vec<Range<u32>>,

    matrix_pipeline: wgpu::RenderPipeline,
    matrix_vertex_buffer: wgpu::Buffer,
    matrix_index_buffer: wgpu::Buffer,
    /// Index range of each galaxy's code rain in `matrix_index_buffer`, indexed by galaxy id.
    galaxy_matrix_ranges: Vec<Range<u32>>,

    window_pipeline: wgpu::RenderPipeline,
    text_painter: TextPainter,
    bars: BarRenderer,
    menu_bar: MenuBar,
    taskbar: Taskbar,
    #[cfg(not(target_arch = "wasm32"))]
    window_bgl: wgpu::BindGroupLayout,
    #[cfg(not(target_arch = "wasm32"))]
    window_sampler: wgpu::Sampler,
    windows: Vec<WindowRenderEntry>,
    #[cfg(not(target_arch = "wasm32"))]
    wayland: Option<wayland::WaylandServer>,
    #[cfg(not(target_arch = "wasm32"))]
    wayland_demo_cleared: bool,
    /// The cursor last given to the host window. `None` until the first one.
    #[cfg(not(target_arch = "wasm32"))]
    shown_cursor: Option<wayland::cursor::ClientCursor>,

    /// Clusters of windows inside the universe (the outer sphere is the shape of the universe).
    galaxies: Vec<Galaxy>,
    /// Galaxy the viewer is currently in.
    current_galaxy: GalaxyId,
    /// Destination of the intergalactic flight in progress, if any.
    travel_destination: Option<GalaxyId>,
    /// Window carried along by the current warp; it moves to the destination on arrival.
    travel_cargo: Option<usize>,
    /// How much of each galaxy the main view draws, refreshed every frame.
    galaxy_visibility: Vec<GalaxyVisibility>,
    /// Whether the main view shows the universe boundary and other galaxies.
    universe_revealed: bool,
    /// Window to focus when the current flight arrives (picked in the overview).
    travel_focus: Option<usize>,
    /// The Cosmic Zoom-Out overview of the whole universe.
    overview: CosmicOverview,
    /// Galaxy under the pointer in the overview; the others are dimmed.
    overview_spotlight: Option<GalaxyId>,
    /// Trust links between windows, drawn as lines in the overview.
    constellation_buffer: wgpu::Buffer,
    constellation_vertex_count: u32,
    /// Armed state last shown in the space warp hint, to avoid retitling every frame.
    warp_hint_shown: Option<bool>,

    // Hardened Security Subsystem (secureblue + Qubes OS policies)
    security_policy: SecurityPolicy,
    clipboard_vault: SecureClipboardVault,
    lockdown_active: bool,

    start_time: Instant,
    last_frame: Instant,
    matrix_speed_mult: f32,
    dirty: bool,
    reduced_motion: bool,

    // Presentation mode (3D Sphere vs. 2D Planisphere), MRU focus, and universal search
    presentation_mode: PresentationMode,
    focus_history: FocusHistory,
    planisphere_cards: Vec<FlatCardRect>,
    desktop: Desktop,
    search_active: bool,
    search_query: String,
    search_selection: usize,
    search_index: UniversalSearchIndex,

    // 3D spatial and Mini-Globe interaction state
    interaction: InteractionState,
}

impl SpheradianRenderer {
    const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

    fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Spheradian Depth Buffer"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    /// Device limits to request. Native GPUs get the wgpu defaults; the browser build
    /// asks only for what WebGL2 guarantees, raised to the adapter's texture size so
    /// full-screen canvases still fit.
    fn required_limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
        #[cfg(target_arch = "wasm32")]
        {
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = adapter;
            wgpu::Limits::default()
        }
    }

    /// Builds the renderer and every GPU resource it owns for `window`.
    ///
    /// Returns an error when the GPU cannot be initialized or a security check fails.
    async fn new(
        window: Arc<Window>,
        config_args: &StartupConfig,
        #[cfg(not(target_arch = "wasm32"))] existing_wayland: Option<wayland::WaylandServer>,
    ) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance_desc = wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()))
        };
        // In the browser, prefer WebGPU but fall back to WebGL2 when `navigator.gpu`
        // exists without a usable adapter (common on Linux browsers).
        #[cfg(target_arch = "wasm32")]
        let instance = wgpu::util::new_instance_with_webgpu_detection(instance_desc).await;
        #[cfg(not(target_arch = "wasm32"))]
        let instance = wgpu::Instance::new(instance_desc);

        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("Failed to create wgpu surface: {e}"))?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| format!("No compatible GPU adapter found: {e}"))?;

        let adapter_info = adapter.get_info();
        log::info!(
            "Selected GPU for Spheradian: {:?} (backend: {:?})",
            adapter_info.name,
            adapter_info.backend
        );

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Spheradian Device"),
                required_features: wgpu::Features::empty(),
                required_limits: Self::required_limits(&adapter),
                default_queue: wgpu::QueueDescriptor::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| format!("Failed to initialize graphics device: {e}"))?;

        // Size the surface and depth buffer within the device's texture limit from
        // the start; `resize` applies the same rule later.
        let (width, height) =
            fit_within_texture_limit(width, height, device.limits().max_texture_dimension_2d);

        let device_lost = Arc::new(AtomicBool::new(false));
        {
            let device_lost = device_lost.clone();
            device.set_device_lost_callback(move |reason, message| {
                log::error!("GPU device lost ({reason:?}): {message}");
                device_lost.store(true, Ordering::Release);
            });
        }

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.has_srgb_suffix())
            .unwrap_or(surface_caps.formats[0]);

        let present_mode = if surface_caps
            .present_modes
            .contains(&wgpu::PresentMode::Mailbox)
        {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let depth_view = Self::create_depth_view(&device, width, height);
        let mut camera = SphereCamera::new(width, height);
        // The camera must see across the whole universe and never leave it.
        camera.far = UNIVERSE_RADIUS * 2.5;
        camera.bounds_radius = UNIVERSE_RADIUS - 4.0;
        let minimap = MiniGlobeHud::new(GALAXY_RADIUS);

        // Enforce pragmatic hardened security policy (R-1 isolated XWayland, R-2 IPC-only extensions)
        let security_policy = SecurityPolicy::default();
        if !security_policy.is_pragmatic_hardened() {
            return Err("Spheradian requires hardened security policies to be enabled".to_string());
        }

        let shader_source = include_str!("shader.wgsl");
        if security_policy.verify_shader_integrity {
            let digest = verify_shader_source_integrity(shader_source)
                .map_err(|err| format!("CRITICAL SECURITY ALERT: {err}"))?;
            log::info!(
                "Verified WGSL shader SHA-256 cryptographic integrity: {}",
                digest
            );
        }

        let audit_report = SecurityAuditReport::run_audit(&security_policy, shader_source);
        log::info!("[SECURITY AUDIT] {}", audit_report.summary_line());
        if !audit_report.dangerous_env_detected.is_empty() {
            log::warn!(
                "[SECURITY AUDIT] Untrusted/injectable environment variables detected: {:?}",
                audit_report.dangerous_env_detected
            );
        }

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spheradian Unified Shader"),
            source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        });

        // Global uniform (main camera + elapsed time)
        let globals_uniform = GlobalsUniform {
            view_proj: camera.view_proj_matrix().to_cols_array_2d(),
            camera_pos: [0.0, 0.0, 0.0, 1.0],
            params: [0.0, -1.0, -1.0, 1.0],
            camera_forward: [0.0, 0.0, -1.0, 11.8],
            window_shields: [[0.0, 0.0, -10.0, 0.95]; 4],
        };

        let globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Globals Uniform Buffer"),
            contents: bytemuck::cast_slice(&[globals_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let minimap_eye = minimap.eye_position();
        let minimap_globals_uniform = GlobalsUniform {
            view_proj: minimap.view_proj_matrix().to_cols_array_2d(),
            camera_pos: [minimap_eye.x, minimap_eye.y, minimap_eye.z, 1.0],
            params: [0.0, 0.0, 0.0, 1.0],
            camera_forward: [0.0, 0.0, -1.0, 11.8],
            window_shields: [[0.0, 0.0, -10.0, 0.95]; 4],
        };

        let minimap_globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Minimap Globals Uniform Buffer"),
            contents: bytemuck::cast_slice(&[minimap_globals_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let globals_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Globals BindGroupLayout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Globals BindGroup"),
            layout: &globals_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buffer.as_entire_binding(),
            }],
        });

        let minimap_globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Minimap Globals BindGroup"),
            layout: &globals_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: minimap_globals_buffer.as_entire_binding(),
            }],
        });

        // BindGroupLayout for curved 3D windows
        let window_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SphericalWindow BindGroupLayout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let text_painter = TextPainter::new(&device)
            .map_err(|err| format!("The built-in font is damaged: {err}"))?;
        let bars = BarRenderer::new(
            &device,
            &shader,
            &text_painter,
            config.format,
            Self::DEPTH_FORMAT,
        );
        let scale_factor = window.scale_factor() as f32;

        let basic_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Basic Pipeline Layout"),
                bind_group_layouts: &[Some(&globals_bgl)],
                immediate_size: 0,
            });

        let window_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Window Pipeline Layout"),
                bind_group_layouts: &[
                    Some(&globals_bgl),
                    Some(&window_bgl),
                    Some(&text_painter.layout),
                ],
                immediate_size: 0,
            });

        // 1. Spherical Grid Pipeline (SphereXP Wireframe)
        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SphereXP Grid Pipeline"),
            layout: Some(&basic_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_grid"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_grid"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: Self::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // 2. 3D Volumetric Matrix Code Pipeline (Additive + Alpha Blend)
        let matrix_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Matrix Volumetric Code Pipeline"),
            layout: Some(&basic_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_matrix"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<MatrixVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x2,
                        2 => Float32x4
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_matrix"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: Self::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // 3. Curved 3D Spherical Windows Pipeline
        let window_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spherical 3D Window Pipeline"),
            layout: Some(&window_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_window"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<WindowVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x2,
                        2 => Float32x3
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_window"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: Self::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // 4. Holographic Mini-Globe Background Pipeline (draws the orb and clears the HUD depth buffer)
        let minimap_bg_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("MiniGlobe Orb Background Pipeline"),
            layout: Some(&basic_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_minimap_bg"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_minimap_bg"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: Self::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // Sphere Grid and Matrix Code Volume Geometry
        let galaxies = demo_universe();
        let galaxy_count = galaxies.len();

        // The universe boundary first, then one halo per galaxy (ranges kept for the Mini-Globe).
        let mut grid_vertices =
            generate_halo_grid(glam::Vec3::ZERO, UNIVERSE_RADIUS, 24, 14, None, 0.45);
        let universe_grid_range = 0..grid_vertices.len() as u32;
        let mut galaxy_grid_ranges = Vec::with_capacity(galaxies.len());
        let mut galaxy_beacon_ranges = Vec::with_capacity(galaxies.len());
        for galaxy in &galaxies {
            let start = grid_vertices.len() as u32;
            grid_vertices.extend(generate_halo_grid(
                galaxy.center,
                GALAXY_RADIUS,
                24,
                14,
                galaxy.halo_tint,
                1.0,
            ));
            galaxy_grid_ranges.push(start..grid_vertices.len() as u32);
        }
        for galaxy in &galaxies {
            let start = grid_vertices.len() as u32;
            grid_vertices.extend(generate_halo_grid(
                galaxy.center,
                GALAXY_RADIUS,
                12,
                6,
                galaxy.halo_tint,
                0.4,
            ));
            galaxy_beacon_ranges.push(start..grid_vertices.len() as u32);
        }
        let grid_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Sphere Grid Vertex Buffer"),
            contents: bytemuck::cast_slice(&grid_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let mut matrix_vertices = Vec::new();
        let mut matrix_indices = Vec::new();
        let mut galaxy_matrix_ranges = Vec::with_capacity(galaxies.len());
        for galaxy in &galaxies {
            let start = matrix_indices.len() as u32;
            let (verts, idxs) = generate_matrix_code_volume(
                GALAXY_RADIUS,
                galaxy.center,
                galaxy.id as u32,
                matrix_vertices.len() as u32,
            );
            matrix_vertices.extend(verts);
            matrix_indices.extend(idxs);
            galaxy_matrix_ranges.push(start..matrix_indices.len() as u32);
        }
        let matrix_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Matrix Volume Vertex Buffer"),
            contents: bytemuck::cast_slice(&matrix_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let matrix_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Matrix Volume Index Buffer"),
            contents: bytemuck::cast_slice(&matrix_indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        // Demo windows, grouped into the galaxies of the demo universe
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Window Texture Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let demo_specs = [
            (
                PRIME_GALAXY,
                "Matrix Vault Terminal // run0",
                TrustDomain::CoreVault,
                -0.45_f32,
                0.12_f32,
                9.5_f32,
                0.56_f32,
                0.36_f32,
                0usize,
            ),
            (
                PRIME_GALAXY,
                "3D Security & Kernel Auditor",
                TrustDomain::TrustedWork,
                0.48_f32,
                0.15_f32,
                10.5_f32,
                0.54_f32,
                0.35_f32,
                1usize,
            ),
            (
                PRIME_GALAXY,
                "Spatial File Navigator (No-Thumbnails)",
                TrustDomain::IsolatedApp,
                -0.02_f32,
                -0.34_f32,
                8.8_f32,
                0.58_f32,
                0.36_f32,
                2usize,
            ),
            (
                PRIME_GALAXY,
                "Disposable Quarantine Sandbox (Rear)",
                TrustDomain::DisposableRed,
                2.55_f32,
                0.08_f32,
                10.2_f32,
                0.54_f32,
                0.38_f32,
                3usize,
            ),
            (
                1,
                "Andromeda Build Console",
                TrustDomain::TrustedWork,
                0.0_f32,
                0.10_f32,
                9.8_f32,
                0.56_f32,
                0.36_f32,
                0usize,
            ),
            (
                1,
                "Andromeda Telemetry Scope",
                TrustDomain::IsolatedApp,
                0.62_f32,
                -0.18_f32,
                10.6_f32,
                0.52_f32,
                0.34_f32,
                1usize,
            ),
            (
                2,
                "Triangulum Research Browser",
                TrustDomain::UntrustedNet,
                0.0_f32,
                0.05_f32,
                9.6_f32,
                0.58_f32,
                0.38_f32,
                2usize,
            ),
            (
                2,
                "Triangulum Download Quarantine",
                TrustDomain::DisposableRed,
                -0.60_f32,
                0.22_f32,
                10.8_f32,
                0.50_f32,
                0.34_f32,
                3usize,
            ),
            (
                3,
                "Sombrero Key Vault",
                TrustDomain::CoreVault,
                0.0_f32,
                -0.06_f32,
                9.2_f32,
                0.54_f32,
                0.36_f32,
                0usize,
            ),
        ];

        log::info!(
            "Universe initialized with {} galaxies; viewer starts in galaxy #{} '{}'",
            galaxies.len(),
            galaxies[PRIME_GALAXY].id,
            galaxies[PRIME_GALAXY].name
        );

        let mut windows = Vec::new();
        for (
            id,
            (galaxy_id, title, trust_domain, azimuth, elevation, radius, ang_w, ang_h, variant),
        ) in demo_specs.into_iter().enumerate()
        {
            let home_galaxy = &galaxies[galaxy_id];
            let tex_w = 512;
            let tex_h = 340;
            let rgba = generate_demo_window_rgba(tex_w, tex_h, variant, trust_domain);
            validate_surface_buffer(tex_w, tex_h, &rgba)
                .map_err(|err| format!("Demo surface buffer validation failed: {err}"))?;

            let texture = device.create_texture_with_data(
                &queue,
                &wgpu::TextureDescriptor {
                    label: Some(title),
                    size: wgpu::Extent3d {
                        width: tex_w,
                        height: tex_h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &rgba,
            );
            let tex_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

            let [tr, tg, tb] = trust_domain.border_color_rgb();
            let state_uniform = WindowStateUniform {
                state: [
                    id as f32,
                    0.0,
                    if id == 0 { 1.0 } else { 0.0 },
                    SPHERE_OPACITY,
                ],
                trust_color: [tr, tg, tb, 0.0],
                frame: Frame::SPHERE.uniform(),
            };
            let state_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Window State Uniform"),
                contents: bytemuck::cast_slice(&[state_uniform]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Window Bind Group"),
                layout: &window_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&tex_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: state_buffer.as_entire_binding(),
                    },
                ],
            });

            let (verts, idxs) = SphericalWindow::build_curved_mesh(
                home_galaxy.center,
                azimuth,
                elevation,
                radius,
                ang_w,
                ang_h,
            );

            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Window Curved Mesh VB"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
            let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Window Curved Mesh IB"),
                contents: bytemuck::cast_slice(&idxs),
                usage: wgpu::BufferUsages::INDEX,
            });

            let strip = TitleStrip::new(
                &text_painter,
                &device,
                &queue,
                title,
                trust_domain,
                scale_factor,
            );
            windows.push(WindowRenderEntry {
                win: SphericalWindow {
                    id,
                    title: title.to_string(),
                    trust_domain,
                    galaxy: home_galaxy.id,
                    origin: home_galaxy.center,
                    azimuth,
                    elevation,
                    radius,
                    angular_width: ang_w,
                    angular_height: ang_h,
                    hovered: false,
                    focused: id == 0,
                    vertex_buffer,
                    index_buffer,
                    index_count: idxs.len() as u32,
                    bind_group,
                },
                state_buffer,
                strip,
                #[cfg(not(target_arch = "wasm32"))]
                texture,
                #[cfg(not(target_arch = "wasm32"))]
                tex_size: (tex_w, tex_h),
                #[cfg(not(target_arch = "wasm32"))]
                cached_rgba: Vec::new(),
                #[cfg(not(target_arch = "wasm32"))]
                wayland_id: None,
            });
        }

        let now = Instant::now();
        // Room for one trust link per window (a chain has fewer links than windows).
        let constellation_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Trust Constellation Vertex Buffer"),
            size: (windows.len().max(1) * 2 * std::mem::size_of::<GridVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        #[cfg(not(target_arch = "wasm32"))]
        let wayland = match existing_wayland {
            Some(server) => Some(server),
            None => match wayland::WaylandServer::start(wayland::title_bars::TitleBars::Clients) {
                Ok(server) => Some(server),
                Err(err) => {
                    log::warn!("Wayland compositor server disabled: {err}");
                    None
                }
            },
        };

        let mut focus_history = FocusHistory::new();
        if let Some(first) = windows.first() {
            focus_history.record_focus(WindowId(first.win.id as u64));
        }

        let mut renderer = Self {
            window,
            instance,
            surface: Some(surface),
            device,
            #[cfg(target_arch = "wasm32")]
            adapter_backend: adapter_info.backend,
            device_lost,
            queue,
            config,
            depth_view,
            camera,
            globals_buffer,
            globals_bind_group,
            minimap,
            minimap_globals_buffer,
            minimap_globals_bind_group,
            minimap_bg_pipeline,
            grid_pipeline,
            grid_vertex_buffer,
            universe_grid_range,
            galaxy_grid_ranges,
            galaxy_beacon_ranges,
            matrix_pipeline,
            matrix_vertex_buffer,
            matrix_index_buffer,
            galaxy_matrix_ranges,
            window_pipeline,
            text_painter,
            bars,
            menu_bar: MenuBar::default(),
            taskbar: Taskbar::default(),
            #[cfg(not(target_arch = "wasm32"))]
            window_bgl,
            #[cfg(not(target_arch = "wasm32"))]
            window_sampler: sampler,
            windows,
            #[cfg(not(target_arch = "wasm32"))]
            wayland,
            #[cfg(not(target_arch = "wasm32"))]
            wayland_demo_cleared: false,
            #[cfg(not(target_arch = "wasm32"))]
            shown_cursor: None,
            galaxies,
            current_galaxy: PRIME_GALAXY,
            travel_destination: None,
            travel_cargo: None,
            galaxy_visibility: ViewContext {
                current: PRIME_GALAXY,
                home: Some(PRIME_GALAXY),
                ..ViewContext::default()
            }
            .galaxy_visibility(galaxy_count),
            universe_revealed: false,
            travel_focus: None,
            overview: CosmicOverview::default(),
            overview_spotlight: None,
            constellation_buffer,
            constellation_vertex_count: 0,
            warp_hint_shown: None,
            security_policy,
            clipboard_vault: SecureClipboardVault::new(),
            lockdown_active: false,
            start_time: now,
            last_frame: now,
            matrix_speed_mult: if config_args.reduced_motion { 0.0 } else { 1.0 },
            dirty: true,
            reduced_motion: config_args.reduced_motion,
            presentation_mode: config_args.initial_mode,
            focus_history,
            planisphere_cards: Vec::new(),
            desktop: Desktop::default(),
            search_active: false,
            search_query: String::new(),
            search_selection: 0,
            search_index: UniversalSearchIndex::new(),
            interaction: InteractionState::new(width, height),
        };
        if renderer.presentation_mode == PresentationMode::Planisphere2D {
            renderer.sync_presentation_geometry();
        }
        Ok(renderer)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn wayland_socket_name(&self) -> Option<&str> {
        self.wayland.as_ref().map(|wl| wl.socket_name())
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[allow(clippy::too_many_arguments)]
    fn build_wayland_window_entry(
        &self,
        id: usize,
        title: String,
        trust_domain: TrustDomain,
        galaxy: GalaxyId,
        origin: glam::Vec3,
        azimuth: f32,
        elevation: f32,
        radius: f32,
        ang_w: f32,
        ang_h: f32,
        hovered: bool,
        focused: bool,
        tex_w: u32,
        tex_h: u32,
        rgba: Vec<u8>,
        wayland_id: u64,
    ) -> WindowRenderEntry {
        let texture = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some(&title),
                size: wgpu::Extent3d {
                    width: tex_w,
                    height: tex_h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &rgba,
        );
        let tex_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let [tr, tg, tb] = trust_domain.border_color_rgb();
        let state_uniform = WindowStateUniform {
            state: [
                id as f32,
                if hovered { 1.0 } else { 0.0 },
                if focused { 1.0 } else { 0.0 },
                SPHERE_OPACITY,
            ],
            trust_color: [tr, tg, tb, 0.0],
            frame: Frame::SPHERE.uniform(),
        };
        let state_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Wayland Window State Uniform"),
                contents: bytemuck::cast_slice(&[state_uniform]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Wayland Window Bind Group"),
            layout: &self.window_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.window_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: state_buffer.as_entire_binding(),
                },
            ],
        });
        let (verts, idxs) =
            SphericalWindow::build_curved_mesh(origin, azimuth, elevation, radius, ang_w, ang_h);
        let vertex_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Wayland Window VB"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
        let index_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Wayland Window IB"),
                contents: bytemuck::cast_slice(&idxs),
                usage: wgpu::BufferUsages::INDEX,
            });
        let scale = self.window.scale_factor() as f32;
        let strip = TitleStrip::new(
            &self.text_painter,
            &self.device,
            &self.queue,
            &title,
            trust_domain,
            scale,
        );
        WindowRenderEntry {
            win: SphericalWindow {
                id,
                title,
                trust_domain,
                galaxy,
                origin,
                azimuth,
                elevation,
                radius,
                angular_width: ang_w,
                angular_height: ang_h,
                hovered,
                focused,
                vertex_buffer,
                index_buffer,
                index_count: idxs.len() as u32,
                bind_group,
            },
            state_buffer,
            strip,
            texture,
            tex_size: (tex_w, tex_h),
            cached_rgba: rgba,
            wayland_id: Some(wayland_id),
        }
    }

    /// Carries the session over from `previous` into this freshly built renderer:
    /// camera, window placement, Mini-Globe, security state, and live Wayland clients.
    ///
    /// GPU resources are not carried over; this renderer keeps the ones it created.
    fn adopt_session_state(
        &mut self,
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))] mut previous: SpheradianRenderer,
    ) {
        self.camera = previous.camera;
        self.minimap = previous.minimap;

        self.galaxies = previous.galaxies;
        self.current_galaxy = previous.current_galaxy;
        self.travel_destination = previous.travel_destination;
        self.travel_cargo = previous.travel_cargo;
        self.travel_focus = previous.travel_focus;
        self.overview = previous.overview;

        #[cfg(not(target_arch = "wasm32"))]
        if previous.wayland_demo_cleared {
            self.wayland_demo_cleared = true;
            self.windows.clear();
            for old in previous.windows.drain(..) {
                if let Some(wid) = old.wayland_id {
                    let rebuilt_entry = self.build_wayland_window_entry(
                        old.win.id,
                        old.win.title,
                        old.win.trust_domain,
                        old.win.galaxy,
                        old.win.origin,
                        old.win.azimuth,
                        old.win.elevation,
                        old.win.radius,
                        old.win.angular_width,
                        old.win.angular_height,
                        old.win.hovered,
                        old.win.focused,
                        old.tex_size.0,
                        old.tex_size.1,
                        old.cached_rgba,
                        wid,
                    );
                    self.windows.push(rebuilt_entry);
                }
            }
        } else {
            for (entry, old) in self.windows.iter_mut().zip(&previous.windows) {
                entry.win.galaxy = old.win.galaxy;
                entry.win.origin = old.win.origin;
                entry.win.azimuth = old.win.azimuth;
                entry.win.elevation = old.win.elevation;
                entry.win.radius = old.win.radius;
                entry.win.angular_width = old.win.angular_width;
                entry.win.angular_height = old.win.angular_height;
                entry.win.hovered = old.win.hovered;
                entry.win.focused = old.win.focused;
                entry.win.update_geometry(&self.queue);
            }
        }

        #[cfg(target_arch = "wasm32")]
        for (entry, old) in self.windows.iter_mut().zip(&previous.windows) {
            entry.win.galaxy = old.win.galaxy;
            entry.win.origin = old.win.origin;
            entry.win.azimuth = old.win.azimuth;
            entry.win.elevation = old.win.elevation;
            entry.win.radius = old.win.radius;
            entry.win.angular_width = old.win.angular_width;
            entry.win.angular_height = old.win.angular_height;
            entry.win.hovered = old.win.hovered;
            entry.win.focused = old.win.focused;
            entry.win.update_geometry(&self.queue);
        }

        self.security_policy = previous.security_policy;
        self.clipboard_vault = previous.clipboard_vault;
        self.lockdown_active = previous.lockdown_active;

        self.start_time = previous.start_time;
        self.last_frame = previous.last_frame;
        self.matrix_speed_mult = previous.matrix_speed_mult;
        self.reduced_motion = previous.reduced_motion;
        self.dirty = true;

        self.presentation_mode = previous.presentation_mode;
        self.focus_history = previous.focus_history;
        self.desktop = previous.desktop;
        self.search_active = previous.search_active;
        self.search_query = previous.search_query;
        self.search_selection = previous.search_selection;

        self.interaction = previous.interaction;
        self.sync_presentation_geometry();
    }

    /// Shows a one-line status message: the window title natively, or the page's
    /// status bar in the browser build (so the page title is left alone).
    fn set_status(&self, msg: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        self.window.set_title(msg);
        #[cfg(target_arch = "wasm32")]
        web::set_status(msg);
    }

    /// Center of the galaxy the viewer is currently in, in universe coordinates.
    fn current_galaxy_center(&self) -> glam::Vec3 {
        self.galaxies
            .get(self.current_galaxy)
            .map_or(glam::Vec3::ZERO, |galaxy| galaxy.center)
    }

    /// Short "Name (i/n)" label of the current galaxy for the window title.
    fn galaxy_label(&self, id: GalaxyId) -> String {
        self.galaxies.get(id).map_or_else(
            || "deep space".to_string(),
            |galaxy| {
                format!(
                    "{} ({}/{})",
                    galaxy.name,
                    galaxy.id + 1,
                    self.galaxies.len()
                )
            },
        )
    }

    /// Title shown when nothing is hovered.
    fn idle_title(&self) -> String {
        format!(
            "Spheradian v{} [{}] — Galaxy {} | F2: 2D/3D | Alt+Tab: Switch | Alt+Space: Search | U: Overview | 'L': Lockdown",
            env!("CARGO_PKG_VERSION"),
            self.presentation_mode.label(),
            self.galaxy_label(self.current_galaxy)
        )
    }

    /// Synchronizes GPU window vertex buffers with the active `PresentationMode`.
    fn sync_presentation_geometry(&mut self) {
        match self.presentation_mode {
            PresentationMode::Sphere3D => {
                self.planisphere_cards.clear();
                for entry in &self.windows {
                    entry.win.update_geometry(&self.queue);
                }
            }
            PresentationMode::Planisphere2D => {
                self.planisphere_cards = self.arrange_flat_desktop();
                for card in &self.planisphere_cards {
                    if let Some(entry) = self
                        .windows
                        .iter()
                        .find(|e| WindowId(e.win.id as u64) == card.id)
                    {
                        entry.win.update_flat_geometry(
                            &self.queue,
                            card.center_x,
                            card.center_y,
                            card.width,
                            card.height,
                            card.z_depth,
                        );
                    }
                }
                let center = self.current_galaxy_center();
                self.camera.cancel_flight();
                self.camera.position = center;
                self.camera.target_position = center;
                self.camera.look_at_spherical(0.0, 0.0);
                self.camera.yaw = 0.0;
                self.camera.pitch = 0.0;
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.resize_clients();
    }

    /// Toggles between 3D Sphere and 2D Planisphere without losing windows, focus, or workspace.
    fn toggle_presentation_mode(&mut self) {
        self.leave_overview();
        self.interaction.warp.cancel();
        self.interaction.dragging_window = None;
        self.interaction.window_drag = None;
        self.minimap.expanded = false;
        self.presentation_mode = self.presentation_mode.toggle();
        self.sync_presentation_geometry();
        let msg = format!(
            "Spheradian [{}] — Active in Galaxy {}",
            self.presentation_mode.label(),
            self.galaxy_label(self.current_galaxy)
        );
        log::info!("{}", msg);
        self.set_status(&msg);
    }

    /// Focuses window `idx` deterministically, updates MRU history, and aligns view if requested.
    fn focus_window_by_idx(&mut self, idx: usize, face_camera: bool) {
        let Some(entry) = self.windows.get(idx) else {
            return;
        };
        let win_id = WindowId(entry.win.id as u64);
        let win_galaxy = entry.win.galaxy;
        let win_title = entry.win.title.clone();
        let domain_label = entry.win.trust_domain.badge_label();
        let target = entry.win.world_center();

        if win_galaxy != self.current_galaxy {
            self.set_current_galaxy(win_galaxy);
        }
        self.interaction.focused_window = Some(idx);
        self.focus_history.record_focus(win_id);
        #[cfg(not(target_arch = "wasm32"))]
        self.sync_wayland_focus();

        match self.presentation_mode {
            PresentationMode::Sphere3D => {
                if face_camera {
                    self.camera.look_at_point(target);
                }
            }
            PresentationMode::Planisphere2D => {
                self.sync_presentation_geometry();
            }
        }

        self.set_status(&format!(
            "Spheradian [{}] — Focused [{}] {} in {}",
            self.presentation_mode.label(),
            domain_label,
            win_title,
            self.galaxy_label(self.current_galaxy)
        ));
    }

    /// Cycles focus deterministically via MRU history (`Alt+Tab` / `Alt+Shift+Tab`).
    fn cycle_focus(&mut self, reverse: bool) {
        if self.windows.is_empty() {
            return;
        }
        let mut visible: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|e| e.win.galaxy == self.current_galaxy)
            .map(|e| WindowId(e.win.id as u64))
            .collect();
        if visible.len() <= 1 {
            visible = self
                .windows
                .iter()
                .map(|e| WindowId(e.win.id as u64))
                .collect();
        }
        let current_id = self
            .interaction
            .focused_window
            .and_then(|idx| self.windows.get(idx))
            .map(|e| WindowId(e.win.id as u64));
        let next_id = if reverse {
            self.focus_history.cycle_prev(current_id, &visible)
        } else {
            self.focus_history.cycle_next(current_id, &visible)
        };
        if let Some(target_id) = next_id {
            if let Some(idx) = self
                .windows
                .iter()
                .position(|e| WindowId(e.win.id as u64) == target_id)
            {
                self.focus_window_by_idx(idx, true);
            }
        }
    }

    /// Rebuilds the universal search index from current windows, workspaces, and commands.
    fn rebuild_search_index(&mut self) {
        self.search_index.clear();
        let all_ids: Vec<WindowId> = self
            .windows
            .iter()
            .map(|e| WindowId(e.win.id as u64))
            .collect();
        for win_id in self.focus_history.ordered_visible(&all_ids) {
            if let Some(entry) = self
                .windows
                .iter()
                .find(|e| WindowId(e.win.id as u64) == win_id)
            {
                let g_name = self
                    .galaxies
                    .get(entry.win.galaxy)
                    .map_or("Deep Space", |g| g.name.as_str());
                self.search_index.add(SearchItem {
                    kind: SearchKind::Window(win_id),
                    title: entry.win.title.clone(),
                    subtitle: format!("{} | {}", entry.win.trust_domain.badge_label(), g_name),
                    keywords: vec![g_name.to_string(), "window".to_string()],
                });
            }
        }
        for galaxy in &self.galaxies {
            self.search_index.add(SearchItem {
                kind: SearchKind::Workspace(WorkspaceId(galaxy.id)),
                title: galaxy.name.clone(),
                subtitle: format!("Workspace ({}/{})", galaxy.id + 1, self.galaxies.len()),
                keywords: vec!["galaxy".to_string(), "workspace".to_string()],
            });
        }
        let commands = [
            (
                "toggle_mode",
                "Toggle 2D Planisphere / 3D Sphere",
                "f2 2d 3d flat sphere",
            ),
            (
                "return_home",
                "Return Home (Recenter Camera)",
                "home reset center",
            ),
            (
                "toggle_overview",
                "Toggle Cosmic Zoom-Out Overview",
                "overview galaxies",
            ),
            ("toggle_miniglobe", "Toggle Mini-Globe", "minimap globe"),
            (
                "toggle_lockdown",
                "Toggle Lockdown Mode",
                "lockdown security",
            ),
            (
                "security_audit",
                "Run Host Security Audit",
                "audit f12 policy",
            ),
            #[cfg(not(target_arch = "wasm32"))]
            (
                "spawn_terminal",
                "Launch Terminal (foot)",
                "terminal shell foot",
            ),
        ];
        for (id, title, kw) in commands {
            self.search_index.add(SearchItem {
                kind: SearchKind::Command(id),
                title: title.to_string(),
                subtitle: "Command".to_string(),
                keywords: kw.split_whitespace().map(str::to_string).collect(),
            });
        }
    }

    fn open_search(&mut self) {
        self.rebuild_search_index();
        self.search_active = true;
        self.search_query.clear();
        self.search_selection = 0;
        self.update_search_status();
    }

    fn close_search(&mut self) {
        self.search_active = false;
        self.search_query.clear();
        self.search_selection = 0;
        self.set_status(&self.idle_title());
    }

    fn update_search_status(&mut self) {
        let matches = self.search_index.query(&self.search_query, 5);
        if matches.is_empty() {
            self.search_selection = 0;
            self.set_status(&format!(
                "Spheradian [SEARCH: {}_] — No matches (Esc to cancel)",
                self.search_query
            ));
            return;
        }
        if self.search_selection >= matches.len() {
            self.search_selection = 0;
        }
        let preview: Vec<String> = matches
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, m)| {
                if i == self.search_selection {
                    format!(">[{}] ({})", m.item.title, m.item.subtitle)
                } else {
                    format!("{} ({})", m.item.title, m.item.subtitle)
                }
            })
            .collect();
        self.set_status(&format!(
            "Spheradian [SEARCH: {}_] — {} | Enter: Go | Up/Down: Select | Esc: Close",
            self.search_query,
            preview.join("  |  ")
        ));
    }

    fn execute_selected_search_result(&mut self) {
        let matches = self.search_index.query(&self.search_query, 5);
        let chosen = matches
            .get(self.search_selection)
            .map(|m| m.item.kind.clone());
        self.search_active = false;
        self.search_query.clear();
        self.search_selection = 0;

        let Some(kind) = chosen else {
            self.set_status(&self.idle_title());
            return;
        };

        match kind {
            SearchKind::Window(win_id) => {
                if let Some(idx) = self
                    .windows
                    .iter()
                    .position(|e| WindowId(e.win.id as u64) == win_id)
                {
                    self.focus_window_by_idx(idx, true);
                }
            }
            SearchKind::Workspace(ws_id) => {
                self.travel_to_galaxy(ws_id.0);
            }
            SearchKind::Command(cmd) => match cmd {
                "toggle_mode" => self.toggle_presentation_mode(),
                "return_home" => {
                    let home = self.current_galaxy_center();
                    self.camera.reset_to(home);
                    if self.presentation_mode == PresentationMode::Planisphere2D {
                        self.sync_presentation_geometry();
                    }
                    self.set_status(&self.idle_title());
                }
                "toggle_overview" => {
                    if self.overview.is_active() {
                        let home = self.current_galaxy;
                        self.travel_to_galaxy(home);
                    } else {
                        if self.presentation_mode == PresentationMode::Planisphere2D {
                            self.toggle_presentation_mode();
                        }
                        self.open_overview();
                    }
                }
                "toggle_miniglobe" => {
                    self.minimap.toggle_expanded();
                    self.set_status(&self.idle_title());
                }
                "toggle_lockdown" => {
                    self.lockdown_active = !self.lockdown_active;
                    if self.lockdown_active {
                        self.wipe_clipboards();
                        self.interaction.dragging_window = None;
                    }
                    self.set_status(&self.idle_title());
                }
                "security_audit" => {
                    let report = SecurityAuditReport::run_audit(
                        &self.security_policy,
                        include_str!("shader.wgsl"),
                    );
                    let summary = report.summary_line();
                    log::info!("[SECURITY AUDIT] {}", summary);
                    self.set_status(&format!("Spheradian [SECURITY AUDIT] — {}", summary));
                }
                #[cfg(not(target_arch = "wasm32"))]
                "spawn_terminal" => {
                    self.spawn_terminal();
                    self.set_status(&self.idle_title());
                }
                _ => self.set_status(&self.idle_title()),
            },
            SearchKind::Application(_) => self.set_status(&self.idle_title()),
        }
    }

    /// Starts an intergalactic flight to the center of `destination`.
    fn travel_to_galaxy(&mut self, destination: GalaxyId) {
        let Some(center) = self.galaxies.get(destination).map(|galaxy| galaxy.center) else {
            return;
        };
        self.leave_overview();
        self.travel_focus = None;
        let msg = format!(
            "Spheradian — Traveling to galaxy {}…",
            self.galaxy_label(destination)
        );
        log::info!("{}", msg);
        self.set_status(&msg);
        self.interaction.dragging_window = None;
        self.travel_destination = Some(destination);
        self.travel_cargo = None;
        self.camera.fly_to(center);
    }

    /// Performs a space warp requested by the left + right mouse chord.
    fn warp(&mut self, jump: WarpJump) {
        self.travel_to_galaxy(jump.destination);
        if self.travel_destination == Some(jump.destination) {
            self.travel_cargo = jump.cargo.filter(|&idx| idx < self.windows.len());
        }
    }

    /// Starts the space warp chord when both left and right buttons are now held.
    /// The chord never starts on the Mini-Globe, which has its own drag gestures.
    /// A window being dragged when the chord starts is carried to the destination.
    fn try_begin_warp_chord(&mut self, on_minimap: bool) -> bool {
        let input = &mut self.interaction;
        if !(input.left_mouse_down && input.right_mouse_down)
            || on_minimap
            || input.minimap_dragging
            || input.warp.is_active()
            || self.overview.is_active()
        {
            return false;
        }
        let cargo = input.dragging_window.take();
        input.warp.begin(cargo);
        self.warp_hint_shown = None;
        true
    }

    /// Abandons the chord without traveling.
    fn cancel_warp_chord(&mut self) {
        self.interaction.warp.cancel();
        let msg = "Spheradian [SPACE WARP] — Cancelled";
        log::info!("{}", msg);
        self.set_status(msg);
    }

    /// Ends the chord gesture: warps when it was armed and aimed, otherwise cancels it.
    fn release_warp_chord(&mut self) {
        match self.interaction.warp.release() {
            Some(jump) => self.warp(jump),
            None => self.set_status(&self.idle_title()),
        }
    }

    /// Re-aims the chord at the galaxy under the center of the view and shows the result.
    fn update_warp_aim(&mut self) {
        if !self.interaction.warp.is_active() {
            return;
        }
        let target = aim_target(&self.galaxies, self.camera.position, self.camera.forward());
        let armed = self.interaction.warp.is_armed();
        let was_shown = self.warp_hint_shown;
        let changed = self.interaction.warp.set_target(target);
        if !changed && was_shown == Some(armed) {
            return;
        }
        self.warp_hint_shown = Some(armed);
        let cargo = self
            .interaction
            .warp
            .cargo()
            .and_then(|idx| self.windows.get(idx))
            .map(|entry| format!(" carrying '{}'", entry.win.title))
            .unwrap_or_default();
        let msg = match (target, armed) {
            (Some(galaxy), true) => format!(
                "Spheradian [SPACE WARP] — Locked on galaxy {}{} | Release to warp, Esc to cancel",
                self.galaxy_label(galaxy),
                cargo
            ),
            (Some(galaxy), false) => format!(
                "Spheradian [SPACE WARP] — Aiming at galaxy {}{} | Keep dragging to lock, Esc to cancel",
                self.galaxy_label(galaxy),
                cargo
            ),
            (None, _) => format!(
                "Spheradian [SPACE WARP] — Drag to aim at a galaxy halo{} | Esc to cancel",
                cargo
            ),
        };
        self.set_status(&msg);
    }

    /// Completes a flight: the viewer now lives in `galaxy` and faces its first window.
    ///
    /// Focus is cleared on arrival rather than handed to a window of the new galaxy, so
    /// that traveling never silently moves keyboard or clipboard focus across trust domains.
    /// The only exceptions are windows the user explicitly chose: `cargo`, carried along by
    /// the warp chord, and `chosen`, clicked in the overview.
    fn arrive_at_galaxy(&mut self, galaxy: GalaxyId, cargo: Option<usize>, chosen: Option<usize>) {
        self.set_current_galaxy(galaxy);
        self.interaction.focused_window = None;
        // A carried window keeps its trust domain and its spherical placement; only its
        // galaxy changes.
        if let Some(idx) = cargo {
            self.move_window_to_galaxy(idx, galaxy);
        }
        let chosen = cargo.or(chosen).filter(|&idx| {
            self.windows
                .get(idx)
                .is_some_and(|e| e.win.galaxy == galaxy)
        });
        if let Some(idx) = chosen {
            self.interaction.focused_window = Some(idx);
            if let Some(entry) = self.windows.get(idx) {
                self.focus_history
                    .record_focus(WindowId(entry.win.id as u64));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.sync_wayland_focus();
        if self.presentation_mode == PresentationMode::Planisphere2D {
            self.sync_presentation_geometry();
        } else {
            let look_at = chosen
                .and_then(|idx| self.windows.get(idx))
                .or_else(|| self.windows.iter().find(|entry| entry.win.galaxy == galaxy))
                .map(|entry| entry.win.world_center());
            if let Some(target) = look_at {
                self.camera.look_at_point(target);
            }
        }
        let msg = format!(
            "Spheradian [{}] — Arrived at galaxy {}",
            self.presentation_mode.label(),
            self.galaxy_label(galaxy)
        );
        log::info!("{}", msg);
        self.set_status(&msg);
    }

    /// Moves a window into another galaxy. It keeps its trust domain and its spherical
    /// placement around the galaxy center.
    fn move_window_to_galaxy(&mut self, idx: usize, galaxy: GalaxyId) -> bool {
        let Some(center) = self.galaxies.get(galaxy).map(|g| g.center) else {
            return false;
        };
        let Some(entry) = self.windows.get_mut(idx) else {
            return false;
        };
        entry.win.galaxy = galaxy;
        entry.win.origin = center;
        if self.presentation_mode == PresentationMode::Planisphere2D {
            self.sync_presentation_geometry();
        } else {
            entry.win.update_geometry(&self.queue);
        }
        true
    }

    /// Opens the Cosmic Zoom-Out: the camera pulls straight back until every galaxy is in view.
    fn open_overview(&mut self) {
        if self.overview.is_active() {
            return;
        }
        self.interaction.warp.cancel();
        self.interaction.dragging_window = None;
        self.interaction.overview_press = None;
        self.travel_destination = None;
        self.travel_cargo = None;
        self.travel_focus = None;
        self.minimap.expanded = false;
        self.overview.open(
            &self.galaxies,
            self.camera.target_yaw,
            self.camera.target_pitch,
            self.camera.base_fov_y_radians,
            self.camera.aspect,
        );
        let reach = self.overview.max_reach() + GALAXY_RADIUS;
        self.camera.bounds_radius = reach;
        self.camera.far = reach * 2.0 + UNIVERSE_RADIUS;
        self.camera.near = 0.5;
        self.camera.fly_to(self.overview.eye());
        self.overview_spotlight = None;
        log::info!("Cosmic Zoom-Out opened");
        self.set_status(&self.overview_title());
    }

    /// Closes the overview and restores the camera limits used inside the universe.
    /// Callers then fly somewhere, usually into a galaxy.
    fn leave_overview(&mut self) {
        if !self.overview.is_active() {
            return;
        }
        self.overview.close();
        self.overview_spotlight = None;
        self.interaction.overview_press = None;
        self.interaction.hovered_window = None;
        self.camera.bounds_radius = UNIVERSE_RADIUS - 4.0;
        self.camera.far = UNIVERSE_RADIUS * 2.5;
        self.camera.near = 0.1;
    }

    /// Title bar text for the overview, describing what is under the pointer.
    fn overview_title(&self) -> String {
        let prefix = "Spheradian [COSMIC ZOOM-OUT]";
        let dragged = self
            .interaction
            .overview_press
            .filter(|press| press.travel_px >= CLICK_SLOP_PX)
            .and_then(|press| press.window)
            .and_then(|idx| self.windows.get(idx));
        if let Some(entry) = dragged {
            let drop = match self.overview_spotlight {
                Some(g) if g != entry.win.galaxy => {
                    format!("release to move it to {}", self.galaxy_label(g))
                }
                _ => "release over another galaxy to move it there".to_string(),
            };
            return format!(
                "{prefix} — Moving [{}] {} | {drop}",
                entry.win.trust_domain.badge_label(),
                entry.win.title
            );
        }
        if let Some(entry) = self
            .interaction
            .hovered_window
            .and_then(|idx| self.windows.get(idx))
        {
            return format!(
                "{prefix} — [{}] {} in {} | Click: dive in and focus it · Drag onto a galaxy: move it",
                entry.win.trust_domain.badge_label(),
                entry.win.title,
                self.galaxy_label(entry.win.galaxy)
            );
        }
        if let Some(galaxy) = self.overview_spotlight {
            let mut domains: Vec<_> = self
                .windows
                .iter()
                .filter(|entry| entry.win.galaxy == galaxy)
                .map(|entry| entry.win.trust_domain)
                .collect();
            let count = domains.len();
            domains.sort();
            domains.dedup();
            let badges: Vec<_> = domains.iter().rev().map(|d| d.badge_label()).collect();
            return format!(
                "{prefix} — Galaxy {}: {count} window(s) · {} | Click: dive in",
                self.galaxy_label(galaxy),
                if badges.is_empty() {
                    "empty".to_string()
                } else {
                    badges.join(" ")
                }
            );
        }
        format!(
            "{prefix} — {} galaxies | Drag: orbit · Scroll: zoom · Click a galaxy: dive in · U/Esc: back",
            self.galaxies.len()
        )
    }

    /// Pointer motion in the overview: orbits, or drags a window toward another galaxy.
    fn overview_pointer_moved(&mut self, dx: f32, dy: f32) {
        let Some(press) = self.interaction.overview_press.as_mut() else {
            return;
        };
        press.travel_px += (dx * dx + dy * dy).sqrt();
        if press.window.is_none() {
            self.overview.orbit(dx, dy);
        } else if press.travel_px >= CLICK_SLOP_PX {
            self.set_status(&self.overview_title());
        }
    }

    /// Mouse buttons in the overview. A click dives into a galaxy (focusing the clicked
    /// window, if any); dragging empty space orbits; dragging a window onto another
    /// galaxy moves it there.
    fn overview_button(&mut self, button: MouseButton, pressed: bool) {
        match button {
            MouseButton::Left => self.interaction.left_mouse_down = pressed,
            MouseButton::Right => self.interaction.right_mouse_down = pressed,
            MouseButton::Middle => self.interaction.middle_mouse_down = pressed,
            _ => return,
        }
        if pressed {
            if self.interaction.overview_press.is_none() {
                let window = if button == MouseButton::Left {
                    self.interaction.hovered_window
                } else {
                    None
                };
                self.interaction.overview_press = Some(OverviewPress {
                    window,
                    travel_px: 0.0,
                });
            }
            return;
        }
        let Some(press) = self.interaction.overview_press.take() else {
            return;
        };
        if press.travel_px < CLICK_SLOP_PX {
            if let Some(idx) = self.interaction.hovered_window {
                let galaxy = self.windows[idx].win.galaxy;
                self.travel_to_galaxy(galaxy);
                self.travel_focus = Some(idx);
            } else if let Some(galaxy) = self.overview_spotlight {
                self.travel_to_galaxy(galaxy);
            }
        } else if let Some(idx) = press.window {
            let from = self.windows[idx].win.galaxy;
            if let Some(to) = self.overview_spotlight.filter(|&g| g != from) {
                if self.move_window_to_galaxy(idx, to) {
                    log::info!(
                        "Moved window '{}' from {} to {}",
                        self.windows[idx].win.title,
                        self.galaxy_label(from),
                        self.galaxy_label(to)
                    );
                }
            }
            self.set_status(&self.overview_title());
        }
    }

    /// Rebuilds the trust constellation lines between windows of the same trust domain.
    fn update_constellations(&mut self) {
        let nodes: Vec<_> = self
            .windows
            .iter()
            .map(|entry| (entry.win.trust_domain, entry.win.galaxy))
            .collect();
        let spotlight = self.overview_spotlight;
        let mut vertices = Vec::new();
        for (a, b) in trust_links(&nodes) {
            let (wa, wb) = (&self.windows[a].win, &self.windows[b].win);
            let [r, g, bl] = wa.trust_domain.border_color_rgb();
            let alpha = match spotlight {
                None => 0.7,
                Some(spot) if wa.galaxy == spot || wb.galaxy == spot => 0.95,
                Some(_) => 0.08,
            };
            for point in [wa.world_center(), wb.world_center()] {
                vertices.push(GridVertex {
                    position: point.to_array(),
                    color: [r, g, bl, alpha],
                });
            }
        }
        let capacity =
            (self.constellation_buffer.size() / std::mem::size_of::<GridVertex>() as u64) as usize;
        if vertices.len() > capacity {
            let new_bytes = (vertices.len().max(2) * std::mem::size_of::<GridVertex>()) as u64;
            self.constellation_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Trust Constellation Vertex Buffer"),
                size: new_bytes,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !vertices.is_empty() {
            self.queue.write_buffer(
                &self.constellation_buffer,
                0,
                bytemuck::cast_slice(&vertices),
            );
        }
        self.constellation_vertex_count = vertices.len() as u32;
    }

    /// Decides how much of each galaxy the main view draws this frame.
    fn update_galaxy_visibility(&mut self) {
        let view = ViewContext {
            current: self.current_galaxy,
            home: galaxy_at(&self.galaxies, self.camera.position),
            aiming: self.interaction.warp.is_active(),
            aim: self.interaction.warp.target(),
            destination: self.travel_destination,
            overview: self.overview.is_active(),
            spotlight: self.overview_spotlight,
        };
        self.universe_revealed = view.reveals_universe();
        self.galaxy_visibility = view.galaxy_visibility(self.galaxies.len());
    }

    /// Whether the windows of `galaxy` are drawn (and can be pointed at) in the main view.
    fn shows_galaxy_windows(&self, galaxy: GalaxyId) -> bool {
        self.galaxy_visibility
            .get(galaxy)
            .is_some_and(|visibility| visibility.windows)
    }

    /// Makes `galaxy` the current one and points the Mini-Globe at it.
    fn set_current_galaxy(&mut self, galaxy: GalaxyId) {
        if let Some(center) = self.galaxies.get(galaxy).map(|g| g.center) {
            self.current_galaxy = galaxy;
            self.minimap.target_focus = center;
            if self.presentation_mode == PresentationMode::Planisphere2D {
                self.sync_presentation_geometry();
            }
        }
    }

    fn resize(&mut self, new_size: PhysicalSize<u32>) {
        let (width, height) = fit_within_texture_limit(
            new_size.width,
            new_size.height,
            self.device.limits().max_texture_dimension_2d,
        );
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            if let Some(surface) = &self.surface {
                surface.configure(&self.device, &self.config);
            }
            self.depth_view = Self::create_depth_view(&self.device, width, height);
            self.camera.resize(width, height);
            self.interaction.rescale_cursor(self.pointer_scale());
            if self.presentation_mode == PresentationMode::Planisphere2D {
                self.sync_presentation_geometry();
            }
        }
    }

    /// Render-target pixels per window pixel. Below 1 only when the render target was
    /// scaled down to fit the device's texture limit.
    fn pointer_scale(&self) -> (f32, f32) {
        let inner = self.window.inner_size();
        (
            self.config.width as f32 / inner.width.max(1) as f32,
            self.config.height as f32 / inner.height.max(1) as f32,
        )
    }

    /// Performs 3D raycasting against the windows (at their true radial depths `radius`) using the Mini-Globe ray.
    fn raycast_window_in_minimap(&self, px: f32, py: f32) -> Option<usize> {
        let (ray_origin, ray_dir) =
            self.minimap
                .screen_ray(px, py, self.config.width, self.config.height)?;
        let mut best_hit: Option<(usize, f32)> = None;
        for (idx, entry) in self.windows.iter().enumerate() {
            // The Mini-Globe shows only the current galaxy.
            if entry.win.galaxy != self.current_galaxy {
                continue;
            }
            if let Some(t) = entry.win.intersect_ray(ray_origin, ray_dir) {
                if best_hit.is_none_or(|(_, best_t)| t < best_t) {
                    best_hit = Some((idx, t));
                }
            }
        }
        best_hit.map(|(idx, _)| idx)
    }

    /// When the user clicks inside the Mini-Globe, smoothly directs the 3D environment there.
    fn jump_to_minimap_point(&mut self, px: f32, py: f32) {
        if let Some(win_idx) = self.raycast_window_in_minimap(px, py) {
            self.interaction.focused_window = Some(win_idx);
            let target = self.windows[win_idx].win.world_center();
            self.camera.look_at_point(target);
            if self.minimap.expanded {
                self.minimap.expanded = false;
            }
        } else if let Some((click_az, click_el)) =
            self.minimap
                .pick_spherical_point(px, py, self.config.width, self.config.height)
        {
            let target = self.minimap.target_focus
                + spherical_to_local(click_az, click_el, self.minimap.sphere_radius);
            self.camera.look_at_point(target);
            if self.minimap.expanded {
                self.minimap.expanded = false;
            }
        }
    }

    /// Converts the current mouse position into NDC `[-1, 1]` coordinates and performs 3D raycasting
    /// against windows (both in the main view and at their true radial depths inside the Mini-Globe).
    fn update_raycast_hover(&mut self) {
        let w = self.config.width.max(1);
        let h = self.config.height.max(1);

        // 1. First check whether the mouse cursor is hovering over the Mini-Globe (3D Sphere only)
        self.minimap.is_hovered = self.presentation_mode == PresentationMode::Sphere3D
            && !self.overview.is_active()
            && self.minimap.contains_cursor(
                self.interaction.cursor_pos.0,
                self.interaction.cursor_pos.1,
                w,
                h,
            );

        if self.minimap.is_hovered {
            self.interaction.hovered_uv = None;
            let hovered_win = self.raycast_window_in_minimap(
                self.interaction.cursor_pos.0,
                self.interaction.cursor_pos.1,
            );
            self.interaction.hovered_window = hovered_win;
            if let Some(idx) = hovered_win {
                let win = &self.windows[idx].win;
                self.set_status(&format!(
                    "Spheradian v{} [Mini-Globe] — [{}] {} (Depth R: {:.1}m — Scroll to adjust depth!)",
                    env!("CARGO_PKG_VERSION"),
                    win.trust_domain.badge_label(),
                    win.title,
                    win.radius
                ));
            } else if let Some((az, el)) = self.minimap.pick_spherical_point(
                self.interaction.cursor_pos.0,
                self.interaction.cursor_pos.1,
                w,
                h,
            ) {
                self.set_status(&format!(
                    "Spheradian v{} [Mini-Globe] — Left Click: Jump to ({:.0}°, {:.0}°) | Right Click or 'G': Expand/Collapse Globe",
                    env!("CARGO_PKG_VERSION"),
                    az.to_degrees(),
                    el.to_degrees()
                ));
            }
        } else if self.presentation_mode == PresentationMode::Planisphere2D {
            // 2a. Flat 2D Planisphere card raycasting
            let ndc_x = (self.interaction.cursor_pos.0 / w as f32) * 2.0 - 1.0;
            let ndc_y = 1.0 - (self.interaction.cursor_pos.1 / h as f32) * 2.0;
            let (ray_origin, ray_dir) = self.camera.screen_ray(ndc_x, ndc_y);
            let mut best_hit: Option<(usize, f32, (f32, f32))> = None;
            for card in &self.planisphere_cards {
                if let Some((idx, entry)) = self
                    .windows
                    .iter()
                    .enumerate()
                    .find(|(_, e)| WindowId(e.win.id as u64) == card.id)
                {
                    if let Some((t, u, v)) =
                        intersect_flat_rect(entry.win.origin, card, ray_origin, ray_dir)
                    {
                        if best_hit.is_none_or(|(_, best_t, _)| t < best_t) {
                            best_hit = Some((idx, t, (u, v)));
                        }
                    }
                }
            }
            let hit = best_hit.map(|(idx, _, _)| idx);
            self.interaction.hovered_uv = best_hit.map(|(_, _, uv)| uv);
            if self.interaction.hovered_window != hit {
                self.interaction.hovered_window = hit;
                if !self.search_active {
                    if let Some(idx) = hit {
                        let win = &self.windows[idx].win;
                        self.set_status(&format!(
                            "Spheradian v{} [2D PLANISPHERE] — [{}] {} in {}",
                            env!("CARGO_PKG_VERSION"),
                            win.trust_domain.badge_label(),
                            win.title,
                            self.galaxy_label(win.galaxy)
                        ));
                    } else {
                        self.set_status(&self.idle_title());
                    }
                }
            }
        } else {
            // 2b. Standard 3D window raycasting in the main scene
            let ndc_x = (self.interaction.cursor_pos.0 / w as f32) * 2.0 - 1.0;
            let ndc_y = 1.0 - (self.interaction.cursor_pos.1 / h as f32) * 2.0;
            let (ray_origin, ray_dir) = self.camera.screen_ray(ndc_x, ndc_y);

            let mut best_hit: Option<(usize, f32, (f32, f32))> = None;
            for (idx, entry) in self.windows.iter().enumerate() {
                // Windows that are not drawn cannot be hovered or clicked.
                if !self.shows_galaxy_windows(entry.win.galaxy) {
                    continue;
                }
                if let Some((t, u, v)) = entry.win.intersect_ray_uv(ray_origin, ray_dir) {
                    if best_hit.is_none_or(|(_, best_t, _)| t < best_t) {
                        best_hit = Some((idx, t, (u, v)));
                    }
                }
            }

            let hit = best_hit.map(|(idx, _, _)| idx);
            self.interaction.hovered_uv = best_hit.map(|(_, _, uv)| uv);
            if self.overview.is_active() {
                let spotlight = hit
                    .map(|idx| self.windows[idx].win.galaxy)
                    .or_else(|| pick_galaxy(&self.galaxies, ray_origin, ray_dir));
                if hit != self.interaction.hovered_window || spotlight != self.overview_spotlight {
                    self.interaction.hovered_window = hit;
                    self.overview_spotlight = spotlight;
                    self.set_status(&self.overview_title());
                }
            } else if self.interaction.hovered_window != hit {
                self.interaction.hovered_window = hit;
                if self.interaction.warp.is_active() {
                    // The space warp hint owns the title while the chord is held.
                } else if let Some(idx) = self.interaction.hovered_window {
                    let win = &self.windows[idx].win;
                    let net_tag = if win.trust_domain.allows_network() {
                        "simulated policy: network allowed"
                    } else {
                        "simulated policy: no network"
                    };
                    self.set_status(&format!(
                        "Spheradian v{} — [{} | {}] {} in {} (Azimuth: {:.1}°, Elevation: {:.1}°, Depth R: {:.1}m)",
                        env!("CARGO_PKG_VERSION"),
                        win.trust_domain.badge_label(),
                        net_tag,
                        win.title,
                        self.galaxies.get(win.galaxy).map_or("deep space", |g| g.name.as_str()),
                        win.azimuth.to_degrees(),
                        win.elevation.to_degrees(),
                        win.radius
                    ));
                } else {
                    self.set_status(&self.idle_title());
                }
            }
        }

        let lockdown_flag = if self.lockdown_active { 1.0 } else { 0.0 };
        let opacity = match self.presentation_mode {
            PresentationMode::Sphere3D => SPHERE_OPACITY,
            PresentationMode::Planisphere2D => 1.0,
        };
        let scale = self.window.scale_factor() as f32;
        let frames: Vec<Frame> = self.windows.iter().map(|e| self.frame_of(e)).collect();
        for ((idx, entry), frame) in self.windows.iter_mut().enumerate().zip(frames) {
            entry.win.hovered = self.interaction.hovered_window == Some(idx);
            entry.win.focused = self.interaction.focused_window == Some(idx);
            let (title, domain) = (entry.win.title.as_str(), entry.win.trust_domain);
            if !entry.strip.shows(title, domain, scale) {
                let painter = &self.text_painter;
                entry.strip =
                    TitleStrip::new(painter, &self.device, &self.queue, title, domain, scale);
            }
            let [tr, tg, tb] = entry.win.trust_domain.border_color_rgb();
            let uniform = WindowStateUniform {
                state: [
                    entry.win.id as f32,
                    if entry.win.hovered { 1.0 } else { 0.0 },
                    if entry.win.focused { 1.0 } else { 0.0 },
                    opacity,
                ],
                trust_color: [tr, tg, tb, lockdown_flag],
                frame: frame.uniform(),
            };
            self.queue
                .write_buffer(&entry.state_buffer, 0, bytemuck::cast_slice(&[uniform]));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn focused_wayland_id(&self) -> Option<u64> {
        self.interaction
            .focused_window
            .and_then(|idx| self.windows.get(idx))
            .and_then(|e| e.wayland_id)
    }

    #[cfg(target_arch = "wasm32")]
    fn focused_wayland_id(&self) -> Option<u64> {
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn sync_wayland_focus(&mut self) {
        let wid = self.focused_wayland_id();
        if let Some(wl) = self.wayland.as_mut() {
            wl.focus_window(wid);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pointer_surface_coords(&self, win_idx: usize) -> Option<(u64, f64, f64)> {
        let entry = self.windows.get(win_idx)?;
        let wid = entry.wayland_id?;
        let hovered = self.interaction.hovered_window == Some(win_idx);
        let point = self.interaction.hovered_uv.filter(|_| hovered);
        let (x, y) = self
            .frame_of(entry)
            .content_point(point.unwrap_or((0.5, 0.5)))?;
        let x_px = f64::from(x) * f64::from(entry.tex_size.0.max(1));
        let y_px = f64::from(y) * f64::from(entry.tex_size.1.max(1));
        Some((wid, x_px, y_px))
    }

    /// Moves the client's pointer to where the cursor is, if it is over a client window.
    #[cfg(not(target_arch = "wasm32"))]
    fn point_at_hovered_client(&mut self) -> bool {
        let target = self
            .interaction
            .hovered_window
            .and_then(|hovered| self.pointer_surface_coords(hovered));
        let (Some((wid, x_px, y_px)), Some(wl)) = (target, self.wayland.as_mut()) else {
            return false;
        };
        wl.send_pointer_motion(wid, x_px, y_px);
        true
    }

    /// Passes a button on to the client window below the cursor. A release always goes to the
    /// client that saw the press.
    #[cfg(not(target_arch = "wasm32"))]
    fn send_client_button(&mut self, button: MouseButton, pressed: bool) {
        let Some(code) = wayland::pointer::evdev_button(button) else {
            return;
        };
        if pressed && !self.point_at_hovered_client() {
            return;
        }
        if let Some(wl) = self.wayland.as_mut() {
            wl.send_pointer_button(code, pressed);
        }
    }

    /// Focuses and presses the client window below the cursor with the right or middle button.
    /// Only the flat desktop does this, because the sphere uses both buttons for the camera.
    #[cfg(not(target_arch = "wasm32"))]
    fn press_hovered_client(&mut self, button: MouseButton) {
        let hovered = self.interaction.hovered_window;
        if let Some(idx) = hovered.filter(|idx| self.pointer_surface_coords(*idx).is_some()) {
            self.focus_window_by_idx(idx, false);
            self.send_client_button(button, true);
        }
    }

    /// Shows the client's cursor while the pointer is over its window, and the usual one
    /// everywhere else.
    #[cfg(not(target_arch = "wasm32"))]
    fn update_cursor(&mut self, event_loop: &ActiveEventLoop) {
        let over_client = !self.overview.is_active()
            && self.interaction.window_drag.is_none()
            && self
                .interaction
                .hovered_window
                .is_some_and(|hovered| self.pointer_surface_coords(hovered).is_some());
        let cursor = match self.wayland.as_ref() {
            Some(wl) if over_client => wl.cursor().clone(),
            _ => wayland::cursor::ClientCursor::Named(self.frame_cursor()),
        };
        if self.shown_cursor.as_ref() != Some(&cursor) {
            client_cursor::show(event_loop, &self.window, &cursor);
            self.shown_cursor = Some(cursor);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn scroll_hovered_client(&mut self, scroll: wayland::pointer::Scroll) {
        let over_client = self.point_at_hovered_client();
        if over_client || scroll == wayland::pointer::Scroll::Stop {
            if let Some(wl) = self.wayland.as_mut() {
                wl.send_scroll(scroll);
            }
        }
    }

    /// Empties the inter-domain vault and the clipboard shared by Wayland clients.
    fn wipe_clipboards(&mut self) {
        self.clipboard_vault.wipe();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(wl) = self.wayland.as_mut() {
            wl.clear_clipboard();
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    fn has_held_movement_keys(&self) -> bool {
        if self.search_active || self.presentation_mode == PresentationMode::Planisphere2D {
            return false;
        }
        let typing_in_wayland =
            self.focused_wayland_id().is_some() && !self.interaction.free_look_mode;
        if typing_in_wayland {
            return false;
        }
        [
            KeyCode::KeyW,
            KeyCode::KeyS,
            KeyCode::KeyA,
            KeyCode::KeyD,
            KeyCode::KeyQ,
            KeyCode::KeyE,
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
        ]
        .iter()
        .any(|k| self.interaction.keys_pressed.contains(k))
    }

    fn needs_continuous_redraw(&self) -> bool {
        self.dirty
            || self.camera.is_animating()
            || self.minimap.is_animating()
            || self.has_held_movement_keys()
            || (self.presentation_mode == PresentationMode::Sphere3D
                && !self.reduced_motion
                && self.matrix_speed_mult > 0.0
                && !self.overview.is_active())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn spawn_command(&self, command: &str) {
        if let Some(wl) = &self.wayland {
            wl.spawn(command);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn spawn_terminal(&mut self) {
        self.spawn_command("foot");
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn poll_wayland_events(&mut self) -> bool {
        let events = match self.wayland.as_mut() {
            Some(wl) => wl.poll_events(),
            None => return false,
        };
        if events.is_empty() {
            return false;
        }
        self.dirty = true;
        for ev in events {
            match ev {
                wayland::WaylandWindowEvent::Created { id, title } => {
                    if !self.wayland_demo_cleared {
                        self.windows.retain(|e| e.wayland_id.is_some());
                        self.desktop.clear();
                        self.wayland_demo_cleared = true;
                        self.interaction.focused_window = None;
                        self.interaction.hovered_window = None;
                    }
                    let slot = self.windows.len();
                    let azimuth = match slot {
                        0 => 0.0,
                        n => {
                            let step = n.div_ceil(2) as f32 * 0.72;
                            if n % 2 == 1 {
                                -step
                            } else {
                                step
                            }
                        }
                    };
                    let home_galaxy = &self.galaxies[self.current_galaxy];
                    let trust_domain = TrustDomain::NoIsolation;
                    let tex_w = 512_u32;
                    let tex_h = 340_u32;
                    let rgba = vec![16_u8; (tex_w * tex_h * 4) as usize];
                    let new_id = self
                        .windows
                        .iter()
                        .map(|e| e.win.id)
                        .max()
                        .map_or(1, |m| m + 1);
                    let entry = self.build_wayland_window_entry(
                        new_id,
                        title,
                        trust_domain,
                        home_galaxy.id,
                        home_galaxy.center,
                        azimuth,
                        0.0,
                        14.5_f32,
                        0.68_f32,
                        0.44_f32,
                        false,
                        true,
                        tex_w,
                        tex_h,
                        rgba,
                        id,
                    );
                    let idx = self.windows.len();
                    self.windows.push(entry);
                    self.interaction.focused_window = Some(idx);
                    self.focus_history.record_focus(WindowId(new_id as u64));
                    self.sync_wayland_focus();
                    if self.presentation_mode == PresentationMode::Planisphere2D {
                        self.sync_presentation_geometry();
                    }
                }
                wayland::WaylandWindowEvent::Committed {
                    id,
                    title,
                    width,
                    height,
                    rgba,
                } => {
                    if let Some(entry) = self.windows.iter_mut().find(|e| e.wayland_id == Some(id))
                    {
                        entry.win.title = title;
                        if entry.tex_size == (width, height) {
                            self.queue.write_texture(
                                wgpu::TexelCopyTextureInfo {
                                    texture: &entry.texture,
                                    mip_level: 0,
                                    origin: wgpu::Origin3d::ZERO,
                                    aspect: wgpu::TextureAspect::All,
                                },
                                &rgba,
                                wgpu::TexelCopyBufferLayout {
                                    offset: 0,
                                    bytes_per_row: Some(width * 4),
                                    rows_per_image: Some(height),
                                },
                                wgpu::Extent3d {
                                    width,
                                    height,
                                    depth_or_array_layers: 1,
                                },
                            );
                        } else {
                            let texture = self.device.create_texture_with_data(
                                &self.queue,
                                &wgpu::TextureDescriptor {
                                    label: Some(&entry.win.title),
                                    size: wgpu::Extent3d {
                                        width,
                                        height,
                                        depth_or_array_layers: 1,
                                    },
                                    mip_level_count: 1,
                                    sample_count: 1,
                                    dimension: wgpu::TextureDimension::D2,
                                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                                        | wgpu::TextureUsages::COPY_DST,
                                    view_formats: &[],
                                    texture_binding_view_dimension: None,
                                },
                                wgpu::util::TextureDataOrder::LayerMajor,
                                &rgba,
                            );
                            let tex_view =
                                texture.create_view(&wgpu::TextureViewDescriptor::default());
                            entry.win.bind_group =
                                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                                    label: Some("Wayland Window Bind Group"),
                                    layout: &self.window_bgl,
                                    entries: &[
                                        wgpu::BindGroupEntry {
                                            binding: 0,
                                            resource: wgpu::BindingResource::TextureView(&tex_view),
                                        },
                                        wgpu::BindGroupEntry {
                                            binding: 1,
                                            resource: wgpu::BindingResource::Sampler(
                                                &self.window_sampler,
                                            ),
                                        },
                                        wgpu::BindGroupEntry {
                                            binding: 2,
                                            resource: entry.state_buffer.as_entire_binding(),
                                        },
                                    ],
                                });
                            entry.texture = texture;
                            entry.tex_size = (width, height);
                        }
                        entry.cached_rgba = rgba;
                    }
                }
                wayland::WaylandWindowEvent::Rearranged => self.sync_presentation_geometry(),
                wayland::WaylandWindowEvent::DragRequested { id, edges } => {
                    let window = self.windows.iter().position(|e| e.wayland_id == Some(id));
                    if let Some(idx) = window {
                        self.begin_window_drag(idx, edges);
                    }
                }
                wayland::WaylandWindowEvent::Destroyed { id } => {
                    if let Some(pos) = self.windows.iter().position(|e| e.wayland_id == Some(id)) {
                        let removed = self.windows.remove(pos);
                        self.focus_history.remove(WindowId(removed.win.id as u64));
                        self.desktop.close(WindowId(removed.win.id as u64));
                        self.interaction.focused_window = self
                            .focus_history
                            .current()
                            .and_then(|wid| {
                                self.windows
                                    .iter()
                                    .position(|e| WindowId(e.win.id as u64) == wid)
                            })
                            .or_else(|| (!self.windows.is_empty()).then_some(0));
                        self.interaction.hovered_window = None;
                        self.interaction.hovered_uv = None;
                        self.sync_wayland_focus();
                        if self.presentation_mode == PresentationMode::Planisphere2D {
                            self.sync_presentation_geometry();
                        }
                    }
                }
            }
        }
        true
    }

    fn update(&mut self) {
        // Non-blocking. Lets wgpu run pending callbacks, including the device-lost
        // callback, which some loss paths only deliver from a poll.
        let _ = self.device.poll(wgpu::PollType::Poll);
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_wayland_events();
        self.update_window_drag();

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;

        // Continuous spatial movement (W/A/S/D + Q/E), paused when typing in a Wayland app,
        // searching, or in flat 2D Planisphere mode.
        let typing_in_wayland = self.search_active
            || self.presentation_mode == PresentationMode::Planisphere2D
            || (self.focused_wayland_id().is_some() && !self.interaction.free_look_mode);
        let speed = if self.interaction.shift_held {
            18.0
        } else {
            9.5
        } * dt;
        let mut fwd = 0.0;
        let mut right = 0.0;
        let mut up = 0.0;

        if !typing_in_wayland
            && (self.interaction.keys_pressed.contains(&KeyCode::KeyW)
                || self.interaction.keys_pressed.contains(&KeyCode::ArrowUp))
        {
            fwd += speed;
        }
        if !typing_in_wayland
            && (self.interaction.keys_pressed.contains(&KeyCode::KeyS)
                || self.interaction.keys_pressed.contains(&KeyCode::ArrowDown))
        {
            fwd -= speed;
        }
        if !typing_in_wayland
            && (self.interaction.keys_pressed.contains(&KeyCode::KeyD)
                || self.interaction.keys_pressed.contains(&KeyCode::ArrowRight))
        {
            right += speed;
        }
        if !typing_in_wayland
            && (self.interaction.keys_pressed.contains(&KeyCode::KeyA)
                || self.interaction.keys_pressed.contains(&KeyCode::ArrowLeft))
        {
            right -= speed;
        }
        if !typing_in_wayland && self.interaction.keys_pressed.contains(&KeyCode::KeyE) {
            up += speed;
        }
        if !typing_in_wayland && self.interaction.keys_pressed.contains(&KeyCode::KeyQ) {
            up -= speed;
        }

        if self.overview.is_active() {
            // The overview camera orbits the universe; it looks along the orbit direction.
            self.camera.target_yaw = self.overview.yaw;
            self.camera.target_pitch = self.overview.pitch;
            if !self.camera.is_flying() {
                self.camera.target_position = self.overview.eye();
            }
        } else if fwd != 0.0 || right != 0.0 || up != 0.0 {
            self.camera.translate_local(fwd, right, up);
        }

        self.camera.update(dt);
        if !self.camera.is_flying() && !self.overview.is_active() {
            if let Some(destination) = self.travel_destination.take() {
                let cargo = self.travel_cargo.take();
                let chosen = self.travel_focus.take();
                let center = self.galaxies.get(destination).map(|g| g.center);
                // A flight interrupted by manual movement does not count as an arrival,
                // and a carried window stays where it was.
                if center.is_some_and(|c| c.distance(self.camera.position) < 0.5) {
                    self.arrive_at_galaxy(destination, cargo, chosen);
                }
            }
            // Flying by hand into another galaxy's halo makes it the current galaxy.
            if let Some(galaxy) = galaxy_at(&self.galaxies, self.camera.position) {
                if galaxy != self.current_galaxy {
                    self.set_current_galaxy(galaxy);
                    self.set_status(&self.idle_title());
                }
            }
        }
        self.minimap.update(dt);
        self.update_warp_aim();
        self.update_galaxy_visibility();
        self.update_raycast_hover();
        if self.overview.is_active() {
            self.update_constellations();
        }

        let elapsed = (now - self.start_time).as_secs_f32();
        let cam_fwd = self.camera.forward();
        // Frontal clear field-of-view reach: guarantees a 100% clear corridor past the focused window
        let active_clear_dist = self
            .interaction
            .hovered_window
            .or(self.interaction.focused_window)
            .and_then(|idx| self.windows.get(idx))
            .map(|entry| (entry.win.world_center() - self.camera.position).length() + 1.5)
            .unwrap_or(11.8)
            .max(11.5);

        // The shader shields up to four windows from the code rain: use the closest ones.
        let mut nearest: Vec<(f32, glam::Vec3, f32)> = self
            .windows
            .iter()
            .map(|entry| {
                let center = entry.win.world_center();
                (
                    center.distance_squared(self.camera.position),
                    center,
                    entry.win.shield_cos(),
                )
            })
            .collect();
        nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut window_shields = [[0.0_f32, 0.0, -10.0, 1.0]; 4];
        for (slot, (_, center, shield_cos)) in window_shields.iter_mut().zip(nearest) {
            *slot = [center.x, center.y, center.z, shield_cos];
        }

        let globals_uniform = GlobalsUniform {
            view_proj: self.camera.view_proj_matrix().to_cols_array_2d(),
            camera_pos: [
                self.camera.position.x,
                self.camera.position.y,
                self.camera.position.z,
                1.0,
            ],
            params: [
                elapsed,
                self.interaction
                    .focused_window
                    .map(|i| i as f32)
                    .unwrap_or(-1.0),
                self.interaction
                    .hovered_window
                    .map(|i| i as f32)
                    .unwrap_or(-1.0),
                self.matrix_speed_mult,
            ],
            camera_forward: [cam_fwd.x, cam_fwd.y, cam_fwd.z, active_clear_dist],
            window_shields,
        };
        self.queue.write_buffer(
            &self.globals_buffer,
            0,
            bytemuck::cast_slice(&[globals_uniform]),
        );

        // Update Mini-Globe HUD uniform (windows are rendered at their true radial depths!)
        let minimap_eye = self.minimap.eye_position();
        let minimap_globals = GlobalsUniform {
            view_proj: self.minimap.view_proj_matrix().to_cols_array_2d(),
            camera_pos: [minimap_eye.x, minimap_eye.y, minimap_eye.z, 1.0],
            params: [
                elapsed,
                0.0,
                if self.minimap.is_hovered { 1.0 } else { 0.0 },
                self.minimap.expansion_anim,
            ],
            camera_forward: [cam_fwd.x, cam_fwd.y, cam_fwd.z, active_clear_dist],
            window_shields,
        };
        self.queue.write_buffer(
            &self.minimap_globals_buffer,
            0,
            bytemuck::cast_slice(&[minimap_globals]),
        );
    }

    /// Replaces a lost surface with a new one for the same window and configures it.
    ///
    /// The old surface is dropped first, because a window can back only one surface
    /// at a time. On failure `self.surface` stays `None` and `render` retries on the
    /// next frame.
    fn recreate_surface(&mut self) {
        drop(self.surface.take());
        match self.instance.create_surface(self.window.clone()) {
            Ok(surface) => {
                surface.configure(&self.device, &self.config);
                self.surface = Some(surface);
            }
            Err(e) => log::debug!("Surface recreation failed, will retry: {e}"),
        }
    }

    /// Renders one frame. Returns `true` when the surface must be reconfigured
    /// before the next frame.
    fn render(&mut self) -> bool {
        self.refresh_menu_bar();
        self.refresh_taskbar();
        let Some(surface) = &self.surface else {
            // The surface was lost and could not be recreated yet: try again this frame.
            self.recreate_surface();
            return false;
        };
        let (output, needs_reconfigure) = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Outdated => return true,
            wgpu::CurrentSurfaceTexture::Lost => {
                log::warn!("Surface lost; recreating it");
                self.recreate_surface();
                return false;
            }
            // Nothing to draw to right now: skip this frame and try again on the next one.
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return false;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                log::warn!("Surface texture acquisition failed validation; frame skipped");
                return false;
            }
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Spheradian Frame Encoder"),
            });

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Spheradian Main Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Deep abyssal Matrix-green background
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.004,
                            g: 0.016,
                            b: 0.008,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            let is_sphere = self.presentation_mode == PresentationMode::Sphere3D;

            // ================================================================
            // MAIN SCENE (Full Screen: 3D Sphere or 2D Planisphere)
            // ================================================================
            // 1. Draw the SphereXP wireframe grid (3D Sphere mode only)
            if is_sphere {
                rpass.set_pipeline(&self.grid_pipeline);
                rpass.set_bind_group(0, &self.globals_bind_group, &[]);
                rpass.set_vertex_buffer(0, self.grid_vertex_buffer.slice(..));
                // Inside a galaxy only its own halo is drawn; the rest of the universe
                // appears while aiming a warp, while flying, or in deep space.
                if self.universe_revealed {
                    rpass.draw(self.universe_grid_range.clone(), 0..1);
                }
                for (id, visibility) in self.galaxy_visibility.iter().enumerate() {
                    let range = match visibility.halo {
                        HaloStyle::Hidden => None,
                        HaloStyle::Beacon => self.galaxy_beacon_ranges.get(id),
                        HaloStyle::Full => self.galaxy_grid_ranges.get(id),
                    };
                    if let Some(range) = range {
                        rpass.draw(range.clone(), 0..1);
                    }
                }
                // Trust constellations: windows of one trust domain linked across the universe.
                if self.overview.is_active() && self.constellation_vertex_count > 0 {
                    rpass.set_vertex_buffer(0, self.constellation_buffer.slice(..));
                    rpass.draw(0..self.constellation_vertex_count, 0..1);
                }
            }

            // 2. Draw windows (curved in 3D Sphere, flat cards in 2D Planisphere)
            rpass.set_pipeline(&self.window_pipeline);
            rpass.set_bind_group(0, &self.globals_bind_group, &[]);
            for entry in &self.windows {
                if !self.shows_galaxy_windows(entry.win.galaxy) {
                    continue;
                }
                rpass.set_bind_group(1, &entry.win.bind_group, &[]);
                rpass.set_bind_group(2, &entry.strip.bind_group, &[]);
                rpass.set_vertex_buffer(0, entry.win.vertex_buffer.slice(..));
                rpass.set_index_buffer(entry.win.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                rpass.draw_indexed(0..entry.win.index_count, 0, 0..1);
            }

            if !is_sphere {
                self.draw_bars(&mut rpass);
            }

            // 3. Draw the 3D volumetric Matrix code streams (3D Sphere mode only)
            if is_sphere {
                rpass.set_pipeline(&self.matrix_pipeline);
                rpass.set_bind_group(0, &self.globals_bind_group, &[]);
                rpass.set_vertex_buffer(0, self.matrix_vertex_buffer.slice(..));
                rpass.set_index_buffer(
                    self.matrix_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                for (id, range) in self.galaxy_matrix_ranges.iter().enumerate() {
                    if self.galaxy_visibility.get(id).is_some_and(|v| v.rain) {
                        rpass.draw_indexed(range.clone(), 0, 0..1);
                    }
                }
            }

            // ================================================================
            // 4. INTERACTIVE 3D MINI-GLOBE HUD (Bottom-Right / Overview, 3D only)
            // ================================================================
            let (hx, hy, hsize) = self
                .minimap
                .viewport_rect(self.config.width, self.config.height);
            // The Mini-Globe shows one galaxy, so it steps aside in the overview and 2D mode.
            if is_sphere
                && !self.overview.is_active()
                && hx + hsize <= self.config.width as f32
                && hy + hsize <= self.config.height as f32
            {
                rpass.set_viewport(hx, hy, hsize, hsize, 0.0, 1.0);

                // 4a. Background holographic orb (also resets the Mini-Globe depth buffer to 0.999)
                rpass.set_pipeline(&self.minimap_bg_pipeline);
                rpass.set_bind_group(0, &self.minimap_globals_bind_group, &[]);
                rpass.draw(0..6, 0..1);

                // 4b. 3D spherical grid viewed from the outside inside the Mini-Globe
                rpass.set_pipeline(&self.grid_pipeline);
                rpass.set_bind_group(0, &self.minimap_globals_bind_group, &[]);
                rpass.set_vertex_buffer(0, self.grid_vertex_buffer.slice(..));
                if let Some(range) = self.galaxy_grid_ranges.get(self.current_galaxy) {
                    rpass.draw(range.clone(), 0..1);
                }

                // 4c. 3D windows rendered at their true radial depths inside the Mini-Globe!
                rpass.set_pipeline(&self.window_pipeline);
                rpass.set_bind_group(0, &self.minimap_globals_bind_group, &[]);
                for entry in self
                    .windows
                    .iter()
                    .filter(|entry| entry.win.galaxy == self.current_galaxy)
                {
                    rpass.set_bind_group(1, &entry.win.bind_group, &[]);
                    rpass.set_bind_group(2, &entry.strip.bind_group, &[]);
                    rpass.set_vertex_buffer(0, entry.win.vertex_buffer.slice(..));
                    rpass.set_index_buffer(
                        entry.win.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    rpass.draw_indexed(0..entry.win.index_count, 0, 0..1);
                }
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(output);
        needs_reconfigure
    }
}

/// Outcome of building a renderer, delivered to [`SpheradianApp::integrate_built`].
type BuildResult = Result<SpheradianRenderer, String>;

#[derive(Default)]
struct SpheradianApp {
    config: StartupConfig,
    window: Option<Arc<Window>>,
    renderer: Option<SpheradianRenderer>,
    fatal_error: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    initial_spawn_done: bool,
    /// When the last rebuild after a device loss was attempted, to space out retries.
    last_recovery_attempt: Option<Instant>,
    /// A finished build waiting to be installed. Native builds complete synchronously.
    #[cfg(not(target_arch = "wasm32"))]
    built: Option<BuildResult>,
    /// Browser builds complete asynchronously and land here; `None` inside means
    /// the build is still in flight.
    #[cfg(target_arch = "wasm32")]
    pending: Option<std::rc::Rc<std::cell::RefCell<Option<BuildResult>>>>,
}

impl SpheradianApp {
    const RECOVERY_RETRY_INTERVAL: Duration = Duration::from_secs(1);

    fn new(config: StartupConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// Starts building a renderer for `window`. Natively this blocks until the GPU is
    /// ready; in the browser, where blocking is impossible, the build runs as a task
    /// and requests a redraw when done.
    #[cfg(not(target_arch = "wasm32"))]
    fn start_build(
        &mut self,
        window: Arc<Window>,
        existing_wayland: Option<wayland::WaylandServer>,
    ) {
        self.built = Some(pollster::block_on(SpheradianRenderer::new(
            window,
            &self.config,
            existing_wayland,
        )));
    }

    #[cfg(target_arch = "wasm32")]
    fn start_build(&mut self, window: Arc<Window>) {
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        self.pending = Some(slot.clone());
        let config = self.config.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let result = SpheradianRenderer::new(window.clone(), &config).await;
            *slot.borrow_mut() = Some(result);
            window.request_redraw();
        });
    }

    /// Returns `true` while a browser build has not finished yet.
    fn build_in_flight(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            self.pending
                .as_ref()
                .is_some_and(|slot| slot.borrow().is_none())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            false
        }
    }

    fn take_built(&mut self) -> Option<BuildResult> {
        #[cfg(target_arch = "wasm32")]
        {
            let result = self.pending.as_ref()?.borrow_mut().take()?;
            self.pending = None;
            Some(result)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.built.take()
        }
    }

    /// Installs a finished build. A rebuild after device loss adopts the previous
    /// session; a failed rebuild is retried, and a failed first build is fatal.
    fn integrate_built(&mut self) {
        let Some(result) = self.take_built() else {
            return;
        };
        match result {
            Ok(mut rebuilt) => {
                // A build that finished after the context was lost has unusable resources.
                #[cfg(target_arch = "wasm32")]
                if web::webgl_context_lost() {
                    rebuilt.device_lost.store(true, Ordering::Release);
                }
                if let Some(previous) = self.renderer.take() {
                    rebuilt.adopt_session_state(previous);
                    rebuilt.resize(rebuilt.window.inner_size());
                    self.last_recovery_attempt = None;
                    log::info!("GPU device recovered; renderer rebuilt");
                } else {
                    // The browser build waits asynchronously for the GPU; resizes in
                    // the meantime reached no renderer, so pick up the current size.
                    rebuilt.resize(rebuilt.window.inner_size());
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        if !self.initial_spawn_done {
                            self.initial_spawn_done = true;
                            if let Some(cmd) = self.config.spawn_command.as_deref() {
                                if rebuilt.wayland_socket_name().is_some() {
                                    rebuilt.spawn_command(cmd);
                                }
                            }
                        }
                        rebuilt.set_status(&rebuilt.idle_title());
                    }
                    #[cfg(target_arch = "wasm32")]
                    rebuilt.set_status(&format!(
                        "Spheradian v{} running on {}. Click the scene to focus it, then use the controls below.",
                        env!("CARGO_PKG_VERSION"),
                        match rebuilt.adapter_backend {
                            wgpu::Backend::BrowserWebGpu => "WebGPU",
                            wgpu::Backend::Gl => "WebGL2",
                            _ => "an unknown graphics API",
                        }
                    ));
                }
                self.renderer = Some(rebuilt);
            }
            Err(e) => match self.renderer.as_mut() {
                Some(renderer) => {
                    log::error!("Renderer rebuild after device loss failed, will retry: {e}");
                    // Input events are ignored while suspended, so releases would be missed:
                    // drop held keys and buttons instead of carrying them over as stuck.
                    renderer.interaction.release_held();
                }
                None => {
                    log::error!("{e}");
                    #[cfg(target_arch = "wasm32")]
                    web::show_fatal(&e);
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        self.fatal_error = Some(e);
                    }
                }
            },
        }
    }

    /// If the GPU device was lost, rebuilds the renderer on a new device and carries
    /// the session over. Returns `true` when the renderer is usable for this frame.
    ///
    /// When the rebuild fails (for example while the driver is still resetting), the
    /// lost renderer is kept only for its session state, drawing is suspended, and the
    /// rebuild is retried once per `RECOVERY_RETRY_INTERVAL`.
    fn recover_from_device_loss(&mut self) -> bool {
        self.integrate_built();
        let in_flight = self.build_in_flight();
        let Some(renderer) = self.renderer.as_mut() else {
            return false;
        };
        if !renderer.device_lost.load(Ordering::Acquire) {
            return true;
        }
        if in_flight {
            return false;
        }
        // A rebuild cannot succeed until the browser gives the WebGL2 context back.
        #[cfg(target_arch = "wasm32")]
        if web::webgl_context_lost() {
            return false;
        }

        let now = Instant::now();
        if !should_attempt_recovery(
            self.last_recovery_attempt,
            now,
            Self::RECOVERY_RETRY_INTERVAL,
        ) {
            return false;
        }
        self.last_recovery_attempt = Some(now);

        // Input events are ignored until the rebuild lands, so releases would be
        // missed: drop held keys, buttons, and drags now instead of carrying them over.
        renderer.interaction.release_held();
        // A window backs only one surface at a time: release the old one first.
        drop(renderer.surface.take());
        let window = renderer.window.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let existing_wayland = renderer.wayland.take();

        #[cfg(not(target_arch = "wasm32"))]
        self.start_build(window, existing_wayland);
        #[cfg(target_arch = "wasm32")]
        self.start_build(window);
        self.integrate_built();
        self.renderer
            .as_ref()
            .is_some_and(|renderer| !renderer.device_lost.load(Ordering::Acquire))
    }

    fn window_attributes() -> winit::window::WindowAttributes {
        let attrs = Window::default_attributes().with_title(concat!(
            "Spheradian v",
            env!("CARGO_PKG_VERSION"),
            " [Rust + wgpu] — Mini-Globe in bottom-right (Rotate / Click) | Scroll/WASD: Fly through Matrix Code"
        ));
        #[cfg(target_arch = "wasm32")]
        {
            // Render into the page's canvas, sized by the page's CSS.
            use winit::platform::web::WindowAttributesExtWebSys;
            let canvas = web::canvas();
            let append = canvas.is_none();
            attrs.with_canvas(canvas).with_append(append)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            attrs.with_inner_size(PhysicalSize::new(1366, 840))
        }
    }
}

/// Converts a pixel scroll delta into wheel lines.
///
/// Natively pixel deltas come from touchpads. In the browser every wheel reports
/// pixels, about 100 CSS pixels per notch, so the delta is converted from physical to
/// CSS pixels and scaled to keep one notch close to one native wheel line.
fn pixel_scroll_to_lines(physical_dy: f64, scale_factor: f64) -> f32 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = scale_factor;
        physical_dy as f32 * 0.04
    }
    #[cfg(target_arch = "wasm32")]
    {
        browser_pixels_to_lines(physical_dy, scale_factor)
    }
}

/// Converts a browser wheel delta in physical pixels into wheel lines. The scale
/// factor is the device pixel ratio, which page zoom can push below 1.0; a factor
/// that is not a positive finite number is treated as 1.0.
#[cfg(any(target_arch = "wasm32", test))]
fn browser_pixels_to_lines(physical_dy: f64, scale_factor: f64) -> f32 {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    (physical_dy / scale) as f32 * 0.01
}

/// Quits the application. In the browser there is nothing to quit: the page owns
/// the canvas, so this is a no-op.
fn request_exit(event_loop: &ActiveEventLoop) {
    #[cfg(not(target_arch = "wasm32"))]
    event_loop.exit();
    #[cfg(target_arch = "wasm32")]
    let _ = event_loop;
}

impl ApplicationHandler for SpheradianApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let window = match event_loop.create_window(Self::window_attributes()) {
                Ok(w) => Arc::new(w),
                Err(err) => {
                    let msg = format!("Failed to create Spheradian window: {err}");
                    log::error!("{msg}");
                    self.fatal_error = Some(msg);
                    request_exit(event_loop);
                    return;
                }
            };
            self.window = Some(window.clone());
            #[cfg(target_arch = "wasm32")]
            {
                use winit::platform::web::WindowExtWebSys;
                if let Some(canvas) = window.canvas() {
                    web::watch_webgl_context(&canvas);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.start_build(window.clone(), None);
            #[cfg(target_arch = "wasm32")]
            self.start_build(window.clone());
            self.integrate_built();
            if self.fatal_error.is_some() {
                request_exit(event_loop);
                return;
            }
            if let Some(renderer) = &self.renderer {
                renderer.window.request_redraw();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WinitWindowId,
        event: WindowEvent,
    ) {
        self.integrate_built();

        // A lost WebGL2 context invalidates the device just like a lost GPU device.
        #[cfg(target_arch = "wasm32")]
        if let Some(renderer) = self.renderer.as_ref() {
            if web::take_webgl_context_loss() {
                renderer.device_lost.store(true, Ordering::Release);
            }
        }

        // Every GPU resource is invalid once the device is lost, so nothing may touch
        // the renderer until it has been rebuilt. Recovery runs on the next redraw.
        let device_lost = self
            .renderer
            .as_ref()
            .is_some_and(|renderer| renderer.device_lost.load(Ordering::Acquire));
        if device_lost {
            match event {
                WindowEvent::CloseRequested => {
                    request_exit(event_loop);
                    return;
                }
                WindowEvent::RedrawRequested => {
                    if !self.recover_from_device_loss() {
                        // No usable device yet: keep the redraw loop alive to retry.
                        if let Some(renderer) = &self.renderer {
                            renderer.window.request_redraw();
                        }
                        return;
                    }
                }
                _ => return,
            }
        }

        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };

        if matches!(
            event,
            WindowEvent::Resized(_)
                | WindowEvent::Focused(_)
                | WindowEvent::ModifiersChanged(_)
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseWheel { .. }
        ) {
            renderer.mark_dirty();
        }

        match event {
            WindowEvent::CloseRequested => request_exit(event_loop),
            WindowEvent::Resized(size) => renderer.resize(size),
            // Button releases are not delivered while unfocused: a chord that loses focus
            // is cancelled so it can never fire later by surprise.
            WindowEvent::Focused(false) if renderer.interaction.warp.is_active() => {
                renderer.cancel_warp_chord();
            }
            WindowEvent::ModifiersChanged(mods) => {
                renderer.interaction.shift_held = mods.state().shift_key();
                renderer.interaction.ctrl_held = mods.state().control_key();
            }
            WindowEvent::KeyboardInput { ref event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    if pressed {
                        renderer.interaction.keys_pressed.insert(code);
                    } else {
                        renderer.interaction.keys_pressed.remove(&code);
                    }

                    let alt_held = renderer
                        .interaction
                        .keys_pressed
                        .contains(&KeyCode::AltLeft)
                        || renderer
                            .interaction
                            .keys_pressed
                            .contains(&KeyCode::AltRight);
                    let typing_in_wayland = renderer.focused_wayland_id().is_some()
                        && !renderer.interaction.free_look_mode
                        && !renderer.overview.is_active();

                    let vault_chords_active =
                        vault_owns_copy_chords(typing_in_wayland, renderer.lockdown_active);

                    #[cfg(not(target_arch = "wasm32"))]
                    let window_shortcut = pressed
                        && alt_held
                        && typing_in_wayland
                        && !renderer.search_active
                        && renderer.window_shortcut(code, event.repeat);
                    #[cfg(target_arch = "wasm32")]
                    let window_shortcut = false;

                    let mut handled_by_compositor = false;
                    if pressed {
                        if alt_held && code == KeyCode::Space {
                            if renderer.search_active {
                                renderer.close_search();
                            } else {
                                renderer.open_search();
                            }
                            handled_by_compositor = true;
                        } else if renderer.search_active {
                            match code {
                                KeyCode::Escape => renderer.close_search(),
                                KeyCode::Enter | KeyCode::NumpadEnter => {
                                    renderer.execute_selected_search_result();
                                }
                                KeyCode::ArrowDown | KeyCode::Tab => {
                                    let count = renderer
                                        .search_index
                                        .query(&renderer.search_query, 5)
                                        .len();
                                    if count > 0 {
                                        renderer.search_selection =
                                            (renderer.search_selection + 1) % count;
                                    }
                                    renderer.update_search_status();
                                }
                                KeyCode::ArrowUp => {
                                    let count = renderer
                                        .search_index
                                        .query(&renderer.search_query, 5)
                                        .len();
                                    if count > 0 {
                                        renderer.search_selection =
                                            if renderer.search_selection == 0 {
                                                count - 1
                                            } else {
                                                renderer.search_selection - 1
                                            };
                                    }
                                    renderer.update_search_status();
                                }
                                KeyCode::Backspace => {
                                    renderer.search_query.pop();
                                    renderer.search_selection = 0;
                                    renderer.update_search_status();
                                }
                                _ => {
                                    if !renderer.interaction.ctrl_held && !alt_held {
                                        if let Some(text) = &event.text {
                                            let filtered: String =
                                                text.chars().filter(|c| !c.is_control()).collect();
                                            if !filtered.is_empty() {
                                                renderer.search_query.push_str(&filtered);
                                                renderer.search_selection = 0;
                                                renderer.update_search_status();
                                            }
                                        }
                                    }
                                }
                            }
                            handled_by_compositor = true;
                        } else if alt_held && code == KeyCode::Tab {
                            renderer.cycle_focus(renderer.interaction.shift_held);
                            handled_by_compositor = true;
                        } else if window_shortcut {
                            handled_by_compositor = true;
                        } else if code == KeyCode::F2 {
                            renderer.toggle_presentation_mode();
                            handled_by_compositor = true;
                        } else {
                            match code {
                                #[cfg(not(target_arch = "wasm32"))]
                                KeyCode::KeyT if renderer.interaction.ctrl_held && alt_held => {
                                    renderer.spawn_terminal();
                                    handled_by_compositor = true;
                                }
                                KeyCode::Escape if !typing_in_wayland => {
                                    if renderer.overview.is_active() {
                                        let home = renderer.current_galaxy;
                                        renderer.travel_to_galaxy(home);
                                    } else if renderer.interaction.warp.is_active() {
                                        renderer.cancel_warp_chord();
                                    } else if renderer.minimap.expanded {
                                        renderer.minimap.expanded = false;
                                    } else {
                                        request_exit(event_loop);
                                    }
                                    handled_by_compositor = true;
                                }
                                // Qubes OS Secure Inter-Domain Clipboard: Ctrl + Shift + C (Copy to Vault)
                                KeyCode::KeyC
                                    if renderer.interaction.ctrl_held
                                        && renderer.interaction.shift_held
                                        && vault_chords_active =>
                                {
                                    if renderer.lockdown_active {
                                        log::warn!(
                                            "[SECURITY] Clipboard copy blocked: Lockdown active"
                                        );
                                    } else if let Some(idx) = renderer.interaction.focused_window {
                                        let win = &renderer.windows[idx].win;
                                        renderer.clipboard_vault.seal_from_window(
                                            win.trust_domain,
                                            &win.title,
                                            format!("sealed-buffer-from-window-{}", win.id),
                                        );
                                        let msg = format!(
                                        "Spheradian [CLIPBOARD VAULT] — Copied & Sealed from [{}] ({}) | Focus target & press Ctrl+Shift+V",
                                        win.trust_domain.badge_label(),
                                        win.title
                                    );
                                        log::info!("{}", msg);
                                        renderer.set_status(&msg);
                                    }
                                    handled_by_compositor = true;
                                }
                                // Qubes OS Secure Inter-Domain Clipboard: Ctrl + Shift + V (Paste & Auto-Wipe)
                                KeyCode::KeyV
                                    if renderer.interaction.ctrl_held
                                        && renderer.interaction.shift_held
                                        && vault_chords_active =>
                                {
                                    if renderer.lockdown_active {
                                        log::warn!(
                                            "[SECURITY] Clipboard paste blocked: Lockdown active"
                                        );
                                    } else if let Some(idx) = renderer.interaction.focused_window {
                                        let dest_win = &renderer.windows[idx].win;
                                        match renderer
                                            .clipboard_vault
                                            .unseal_to_window(dest_win.trust_domain)
                                        {
                                            Ok((src_dom, src_title, _payload)) => {
                                                let msg = format!(
                                                "Spheradian [CLIPBOARD VAULT] — Transfer APPROVED: [{}] ({}) -> [{}] ({}) (Vault auto-wiped!)",
                                                src_dom.badge_label(),
                                                src_title,
                                                dest_win.trust_domain.badge_label(),
                                                dest_win.title
                                            );
                                                log::info!("{}", msg);
                                                renderer.set_status(&msg);
                                            }
                                            Err(violation) => {
                                                let msg = format!(
                                                    "Spheradian [SECURITY ALERT] — {}",
                                                    violation
                                                );
                                                log::warn!("{}", msg);
                                                renderer.set_status(&msg);
                                            }
                                        }
                                    }
                                    handled_by_compositor = true;
                                }
                                // Instant Sphere Lockdown Mode ('L'): Blanks all window textures & wipes clipboard
                                KeyCode::KeyL if !typing_in_wayland => {
                                    renderer.lockdown_active = !renderer.lockdown_active;
                                    if renderer.lockdown_active {
                                        renderer.wipe_clipboards();
                                        renderer.interaction.dragging_window = None;
                                        let msg = "Spheradian [LOCKDOWN ACTIVE] — All 3D window surfaces blanked & Clipboard vault wiped (Press 'L' to unlock)";
                                        log::warn!("{}", msg);
                                        renderer.set_status(msg);
                                    } else {
                                        let msg = "Spheradian [LOCKDOWN LIFTED] — Trusted 3D workspace restored";
                                        log::info!("{}", msg);
                                        renderer.set_status(msg);
                                    }
                                    handled_by_compositor = true;
                                }
                                // Runtime Security Audit Report ('F12')
                                KeyCode::F12 => {
                                    let report = SecurityAuditReport::run_audit(
                                        &renderer.security_policy,
                                        include_str!("shader.wgsl"),
                                    );
                                    let summary = report.summary_line();
                                    log::info!("[SECURITY AUDIT] {}", summary);
                                    renderer.set_status(&format!(
                                        "Spheradian [SECURITY AUDIT] — {}",
                                        summary
                                    ));
                                    handled_by_compositor = true;
                                }
                                KeyCode::KeyG if !typing_in_wayland => {
                                    renderer.minimap.toggle_expanded();
                                    handled_by_compositor = true;
                                }
                                KeyCode::KeyU if !typing_in_wayland => {
                                    if renderer.overview.is_active() {
                                        let home = renderer.current_galaxy;
                                        renderer.travel_to_galaxy(home);
                                    } else {
                                        renderer.open_overview();
                                    }
                                    handled_by_compositor = true;
                                }
                                // Intergalactic travel: Ctrl + PageUp / PageDown cycles galaxies
                                KeyCode::PageUp | KeyCode::PageDown
                                    if renderer.interaction.ctrl_held =>
                                {
                                    let step = if code == KeyCode::PageDown { 1 } else { -1 };
                                    let destination = cycle_galaxy(
                                        renderer.current_galaxy,
                                        renderer.galaxies.len(),
                                        step,
                                    );
                                    renderer.travel_to_galaxy(destination);
                                    handled_by_compositor = true;
                                }
                                // Intergalactic travel: Ctrl + 1..9 jumps to a galaxy directly
                                _ if renderer.interaction.ctrl_held
                                    && galaxy_hotkey_index(code).is_some() =>
                                {
                                    if let Some(destination) = galaxy_hotkey_index(code) {
                                        renderer.travel_to_galaxy(destination);
                                    }
                                    handled_by_compositor = true;
                                }
                                KeyCode::Space | KeyCode::Tab if !typing_in_wayland => {
                                    renderer.interaction.free_look_mode =
                                        !renderer.interaction.free_look_mode;
                                    handled_by_compositor = true;
                                }
                                KeyCode::KeyR | KeyCode::Home if !typing_in_wayland => {
                                    let home = renderer.current_galaxy_center();
                                    renderer.camera.reset_to(home);
                                    renderer.minimap.target_orb_yaw = 0.0;
                                    renderer.minimap.target_orb_pitch = 0.32;
                                    handled_by_compositor = true;
                                }
                                KeyCode::KeyM if !typing_in_wayland => {
                                    renderer.matrix_speed_mult = if renderer.matrix_speed_mult > 0.2
                                    {
                                        0.0
                                    } else {
                                        1.0
                                    };
                                    handled_by_compositor = true;
                                }
                                KeyCode::F11 => {
                                    let is_fs = renderer.window.fullscreen().is_some();
                                    renderer.window.set_fullscreen(if is_fs {
                                        None
                                    } else {
                                        Some(Fullscreen::Borderless(None))
                                    });
                                    handled_by_compositor = true;
                                }
                                KeyCode::KeyF if !typing_in_wayland => {
                                    let is_fs = renderer.window.fullscreen().is_some();
                                    renderer.window.set_fullscreen(if is_fs {
                                        None
                                    } else {
                                        Some(Fullscreen::Borderless(None))
                                    });
                                    handled_by_compositor = true;
                                }
                                _ => {}
                            }
                        }
                    }

                    #[cfg(not(target_arch = "wasm32"))]
                    if typing_in_wayland
                        && !renderer.search_active
                        && forwards_key_to_client(handled_by_compositor, event.repeat)
                    {
                        if let Some(wl) = renderer.wayland.as_mut() {
                            wl.send_key(code, pressed);
                        }
                    }
                    let _ = handled_by_compositor;
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let (px, py) = renderer.interaction.cursor_pos;
                let is_sphere = renderer.presentation_mode == PresentationMode::Sphere3D;
                let on_minimap = is_sphere
                    && renderer.minimap.contains_cursor(
                        px,
                        py,
                        renderer.config.width,
                        renderer.config.height,
                    );

                let pressed = state == ElementState::Pressed;
                let on_minimap = on_minimap && !renderer.overview.is_active();

                #[cfg(not(target_arch = "wasm32"))]
                if !pressed {
                    renderer.send_client_button(button, false);
                } else if !is_sphere
                    && !renderer.overview.is_active()
                    && button != MouseButton::Left
                {
                    renderer.press_hovered_client(button);
                }

                match button {
                    _ if renderer.overview.is_active() => renderer.overview_button(button, pressed),
                    _ if pressed && renderer.press_bar((px, py), button == MouseButton::Left) => {}
                    MouseButton::Middle => {
                        if pressed && on_minimap {
                            renderer.minimap.toggle_expanded();
                        } else {
                            renderer.interaction.middle_mouse_down = pressed;
                        }
                    }
                    MouseButton::Right => {
                        renderer.interaction.right_mouse_down = pressed;
                        if pressed && is_sphere && renderer.try_begin_warp_chord(on_minimap) {
                            // Left was already held: the space warp chord has started.
                        } else if pressed && on_minimap {
                            renderer.interaction.minimap_dragging = true;
                            renderer.interaction.minimap_drag_distance = 0.0;
                        } else if !pressed && renderer.interaction.warp.is_active() {
                            renderer.release_warp_chord();
                        } else if !pressed && renderer.interaction.minimap_dragging {
                            renderer.interaction.minimap_dragging = false;
                            // Quick right-click on the Mini-Globe expands/collapses the Globe on screen
                            if renderer.interaction.minimap_drag_distance < 6.0 && on_minimap {
                                renderer.minimap.toggle_expanded();
                            }
                        }
                    }
                    MouseButton::Left => {
                        renderer.interaction.left_mouse_down = pressed;
                        if pressed {
                            if is_sphere && renderer.try_begin_warp_chord(on_minimap) {
                                // Right was already held: the space warp chord has started.
                            } else if on_minimap {
                                renderer.interaction.minimap_dragging = true;
                                renderer.interaction.minimap_drag_distance = 0.0;
                                renderer.interaction.dragging_window = None;
                            } else if let Some(hovered) = renderer.interaction.hovered_window {
                                renderer.focus_window_by_idx(hovered, false);
                                renderer.interaction.dragging_window = is_sphere.then_some(hovered);
                                #[cfg(not(target_arch = "wasm32"))]
                                renderer.send_client_button(button, true);
                                renderer.press_window_frame(hovered);
                            } else {
                                renderer.interaction.focused_window = None;
                                renderer.interaction.dragging_window = None;
                                #[cfg(not(target_arch = "wasm32"))]
                                renderer.sync_wayland_focus();
                                if !is_sphere {
                                    renderer.sync_presentation_geometry();
                                }
                            }
                        } else {
                            renderer.end_window_drag();
                            if renderer.interaction.warp.is_active() {
                                renderer.release_warp_chord();
                            } else if renderer.interaction.minimap_dragging {
                                // Quick click on the Mini-Globe rotates the view there
                                renderer.interaction.minimap_dragging = false;
                                if renderer.interaction.minimap_drag_distance < 6.0 {
                                    renderer.jump_to_minimap_point(px, py);
                                }
                            }
                            renderer.interaction.dragging_window = None;
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                // Pointer positions arrive in window pixels; the render target may be
                // scaled down to fit the texture limit, so map them into its pixels.
                let scale = renderer.pointer_scale();
                let window_pos = (position.x as f32, position.y as f32);
                if let Some((dx, dy)) = renderer.interaction.pointer_moved(window_pos, scale) {
                    renderer.interaction.warp.add_drag(dx, dy);

                    if renderer.overview.is_active() {
                        renderer.overview_pointer_moved(dx, dy);
                    } else if renderer.interaction.minimap_dragging {
                        let step_dist = (dx * dx + dy * dy).sqrt();
                        renderer.interaction.minimap_drag_distance += step_dist;
                        // Dragging inside the Mini-Globe rotates the 3D globe
                        renderer.minimap.rotate_globe(dx, dy);
                    } else if renderer.interaction.window_drag.is_some() {
                        // The next frame brings the window to the pointer.
                    } else if let Some(win_idx) = renderer.interaction.dragging_window {
                        if renderer.presentation_mode == PresentationMode::Sphere3D {
                            // Drag the 3D window along the curved surface of the sphere (azimuth, elevation)
                            let entry = &mut renderer.windows[win_idx];
                            entry.win.azimuth += dx * 0.0032;
                            entry.win.elevation =
                                (entry.win.elevation - dy * 0.0032).clamp(-1.15, 1.15);
                            entry.win.update_geometry(&renderer.queue);
                        }
                    } else if renderer.presentation_mode == PresentationMode::Sphere3D
                        && (renderer.interaction.right_mouse_down
                            || renderer.interaction.middle_mouse_down
                            || renderer.interaction.free_look_mode
                            || renderer.interaction.left_mouse_down)
                    {
                        renderer.camera.rotate(dx, dy, 0.0038);
                    } else {
                        #[cfg(not(target_arch = "wasm32"))]
                        renderer.point_at_hovered_client();
                    }
                }
                renderer.mark_dirty();
                renderer.window.request_redraw();
            }
            #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
            WindowEvent::MouseWheel { delta, phase, .. } => {
                if renderer.presentation_mode == PresentationMode::Planisphere2D {
                    // The flat desktop does not use the wheel itself, so it goes to the client.
                    #[cfg(not(target_arch = "wasm32"))]
                    if !renderer.overview.is_active() {
                        let scale_factor = renderer.window.scale_factor();
                        renderer.scroll_hovered_client(wayland::pointer::Scroll::from_host(
                            delta,
                            phase,
                            scale_factor,
                        ));
                    }
                    return;
                }
                let scroll_y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => {
                        pixel_scroll_to_lines(pos.y, renderer.window.scale_factor())
                    }
                };

                let (px, py) = renderer.interaction.cursor_pos;
                let on_minimap = renderer.minimap.contains_cursor(
                    px,
                    py,
                    renderer.config.width,
                    renderer.config.height,
                );

                // If the cursor is over a window (in the main scene OR inside the Mini-Globe)
                // or if Shift is held, scrolling adjusts the radial depth of the window inside the globe
                if renderer.overview.is_active() {
                    renderer.overview.zoom_by(scroll_y);
                } else if let Some(win_idx) =
                    renderer
                        .interaction
                        .hovered_window
                        .or(if renderer.interaction.shift_held {
                            renderer.interaction.focused_window
                        } else {
                            None
                        })
                {
                    let entry = &mut renderer.windows[win_idx];
                    entry.win.radius = (entry.win.radius - scroll_y * 0.95).clamp(4.0, 24.5);
                    entry.win.update_geometry(&renderer.queue);
                } else if on_minimap {
                    // Scrolling over empty area of the Mini-Globe rotates the globe horizontally
                    renderer.minimap.rotate_globe(scroll_y * 28.0, 0.0);
                } else {
                    // Scrolling over empty space in the sphere flies forward/backward
                    renderer.camera.translate_local(scroll_y * 1.65, 0.0, 0.0);
                }
                renderer.mark_dirty();
                renderer.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                renderer.dirty = false;
                renderer.update();
                if renderer.render() {
                    let size = renderer.window.inner_size();
                    renderer.resize(size);
                    renderer.mark_dirty();
                }
                if renderer.needs_continuous_redraw() {
                    renderer.window.request_redraw();
                }
            }
            _ => {}
        }

        if let Some(renderer) = self.renderer.as_mut() {
            if !matches!(event, WindowEvent::RedrawRequested) && renderer.needs_continuous_redraw()
            {
                renderer.window.request_redraw();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.fatal_error.is_some() {
            request_exit(event_loop);
            return;
        }
        self.integrate_built();
        if self.fatal_error.is_some() {
            request_exit(event_loop);
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.poll_wayland_events();
            renderer.update_cursor(event_loop);
            renderer.dirty |= renderer.menu_bar_is_late();
            if renderer.needs_continuous_redraw() || renderer.device_lost.load(Ordering::Acquire) {
                event_loop.set_control_flow(ControlFlow::Poll);
                renderer.window.request_redraw();
            } else if renderer.wayland.is_some() {
                event_loop.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(16),
                ));
            } else {
                event_loop.set_control_flow(ControlFlow::Wait);
            }
        }

        #[cfg(target_arch = "wasm32")]
        if let Some(renderer) = &self.renderer {
            if renderer.needs_continuous_redraw() || renderer.device_lost.load(Ordering::Acquire) {
                renderer.window.request_redraw();
            }
        }
    }
}

/// Whether a key event goes on to the focused Wayland client. Clients repeat held keys
/// themselves, so repeats from the host would type every character twice.
#[cfg(not(target_arch = "wasm32"))]
fn forwards_key_to_client(handled_by_compositor: bool, is_repeat: bool) -> bool {
    !handled_by_compositor && !is_repeat
}

/// Whether `Ctrl+Shift+C` / `Ctrl+Shift+V` act on the inter-domain vault. Terminals use the
/// same chords for copy and paste, and all Wayland clients share one trust domain today, so a
/// focused client receives them. Lockdown keeps them in the compositor, which blocks them.
fn vault_owns_copy_chords(typing_in_wayland: bool, lockdown_active: bool) -> bool {
    lockdown_active || !typing_in_wayland
}

/// Maps `1`..`9` (top row or keypad) to galaxy ids `0`..`8`.
fn galaxy_hotkey_index(code: KeyCode) -> Option<GalaxyId> {
    let index = match code {
        KeyCode::Digit1 | KeyCode::Numpad1 => 0,
        KeyCode::Digit2 | KeyCode::Numpad2 => 1,
        KeyCode::Digit3 | KeyCode::Numpad3 => 2,
        KeyCode::Digit4 | KeyCode::Numpad4 => 3,
        KeyCode::Digit5 | KeyCode::Numpad5 => 4,
        KeyCode::Digit6 | KeyCode::Numpad6 => 5,
        KeyCode::Digit7 | KeyCode::Numpad7 => 6,
        KeyCode::Digit8 | KeyCode::Numpad8 => 7,
        KeyCode::Digit9 | KeyCode::Numpad9 => 8,
        _ => return None,
    };
    Some(index)
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,smithay=warn,tracing::span=warn"),
    )
    .init();
    let config = StartupConfig::from_env_and_args();
    let desktop = if config.fixed_desktop {
        "FIXED DESKTOP"
    } else {
        config.initial_mode.label()
    };
    log::info!(
        "Starting Spheradian v{} [{desktop}]",
        env!("CARGO_PKG_VERSION")
    );
    if config.fixed_desktop {
        return match gles_desktop::run(config.spawn_command.as_deref()) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                log::error!("Error while running the fixed desktop: {err}");
                std::process::ExitCode::FAILURE
            }
        };
    }

    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(err) => {
            log::error!("Failed to create EventLoop: {err}");
            return std::process::ExitCode::FAILURE;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = SpheradianApp::new(config);
    if let Err(err) = event_loop.run_app(&mut app) {
        log::error!("Error while running Spheradian: {err}");
        return std::process::ExitCode::FAILURE;
    }
    if let Some(fatal) = &app.fatal_error {
        log::error!("Spheradian terminated with fatal startup error: {fatal}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use winit::platform::web::EventLoopExtWebSys;

    console_error_panic_hook::set_once();
    let _ = console_log::init_with_level(log::Level::Info);
    let config = StartupConfig::from_env_and_args();
    log::info!(
        "Starting Spheradian v{} in the browser (WebAssembly)...",
        env!("CARGO_PKG_VERSION")
    );

    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(err) => {
            let msg = format!("Failed to create EventLoop: {err}");
            log::error!("{msg}");
            web::show_fatal(&msg);
            return;
        }
    };
    // The redraw loop keeps itself running through `request_redraw`, which the
    // browser paces with `requestAnimationFrame`; polling would only spin the CPU.
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.spawn_app(SpheradianApp::new(config));
}

/// Page integration for the browser build: the canvas to render into and the
/// status line that stands in for the native window title.
#[cfg(target_arch = "wasm32")]
mod web {
    use std::sync::atomic::{AtomicBool, Ordering};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    /// The WebGL2 context is lost and has not been restored yet.
    static WEBGL_CONTEXT_LOST: AtomicBool = AtomicBool::new(false);
    /// A context loss happened that the app has not handled yet.
    static WEBGL_LOSS_UNHANDLED: AtomicBool = AtomicBool::new(false);

    /// Lets the browser restore a lost WebGL2 context and records the loss, so the
    /// app can rebuild the renderer once the context is back. WebGPU reports device
    /// loss through wgpu instead, and its canvas never fires these events.
    pub fn watch_webgl_context(canvas: &web_sys::HtmlCanvasElement) {
        let lost = Closure::<dyn FnMut(web_sys::Event)>::new(|event: web_sys::Event| {
            // Without this the browser never restores the context.
            event.prevent_default();
            WEBGL_CONTEXT_LOST.store(true, Ordering::Release);
            WEBGL_LOSS_UNHANDLED.store(true, Ordering::Release);
            log::warn!("WebGL2 context lost; waiting for the browser to restore it");
        });
        let restored = Closure::<dyn FnMut(web_sys::Event)>::new(|_: web_sys::Event| {
            WEBGL_CONTEXT_LOST.store(false, Ordering::Release);
            log::info!("WebGL2 context restored; rebuilding the renderer");
        });
        for (name, handler) in [
            ("webglcontextlost", lost),
            ("webglcontextrestored", restored),
        ] {
            if canvas
                .add_event_listener_with_callback(name, handler.as_ref().unchecked_ref())
                .is_err()
            {
                log::warn!("Could not listen for {name} events");
            }
            // The listeners live as long as the page.
            handler.forget();
        }
    }

    /// Whether the WebGL2 context is currently lost.
    pub fn webgl_context_lost() -> bool {
        WEBGL_CONTEXT_LOST.load(Ordering::Acquire)
    }

    /// Returns `true` once per context loss, so the app can mark its device lost.
    pub fn take_webgl_context_loss() -> bool {
        WEBGL_LOSS_UNHANDLED.swap(false, Ordering::AcqRel)
    }

    const CANVAS_ID: &str = "spheradian-canvas";
    const STATUS_ID: &str = "spheradian-status";

    fn document() -> Option<web_sys::Document> {
        web_sys::window()?.document()
    }

    pub fn canvas() -> Option<web_sys::HtmlCanvasElement> {
        document()?
            .get_element_by_id(CANVAS_ID)?
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .ok()
    }

    pub fn set_status(msg: &str) {
        if let Some(el) = document().and_then(|doc| doc.get_element_by_id(STATUS_ID)) {
            el.set_text_content(Some(msg));
        }
    }

    pub fn show_fatal(msg: &str) {
        set_status(&format!("Spheradian could not start: {msg}"));
        if let Some(el) = document().and_then(|doc| doc.get_element_by_id(STATUS_ID)) {
            let _ = el.set_attribute("data-state", "error");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_galaxy_hotkeys_map_digits_to_galaxy_ids() {
        assert_eq!(galaxy_hotkey_index(KeyCode::Digit1), Some(0));
        assert_eq!(galaxy_hotkey_index(KeyCode::Numpad4), Some(3));
        assert_eq!(galaxy_hotkey_index(KeyCode::Digit9), Some(8));
        assert_eq!(galaxy_hotkey_index(KeyCode::Digit0), None);
        assert_eq!(galaxy_hotkey_index(KeyCode::KeyG), None);
    }

    #[test]
    fn test_browser_wheel_lines_follow_fractional_scale() {
        // One notch is about 100 CSS pixels at any page zoom.
        let line = |physical: f64, scale: f64| browser_pixels_to_lines(physical, scale);
        assert!((line(100.0, 1.0) - 1.0).abs() < 1e-6);
        assert!((line(50.0, 0.5) - 1.0).abs() < 1e-6);
        assert!((line(200.0, 2.0) - 1.0).abs() < 1e-6);
        // Invalid factors fall back to treating the delta as CSS pixels.
        assert!((line(100.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((line(100.0, f64::NAN) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_pointer_delta_stays_small_when_render_scale_changes() {
        let mut state = InteractionState::new(4096, 2048);

        // A 5000-pixel window rendered at the 4096-pixel texture limit.
        let clamped = (4096.0 / 5000.0, 4096.0 / 5000.0);
        assert_eq!(state.pointer_moved((2500.0, 100.0), clamped), None);
        assert_eq!(state.cursor_pos, (2048.0, 81.92));

        // The window shrinks below the limit, so the render scale becomes 1.
        state.rescale_cursor((1.0, 1.0));
        assert_eq!(state.cursor_pos, (2500.0, 100.0));

        // One window pixel of movement stays one pixel, not a jump of ~450.
        let (dx, dy) = state
            .pointer_moved((2501.0, 100.0), (1.0, 1.0))
            .expect("second move has a delta");
        assert!(
            (dx - 1.0).abs() < 1e-3 && dy.abs() < 1e-3,
            "delta was ({dx}, {dy})"
        );
        assert_eq!(state.cursor_pos, (2501.0, 100.0));
    }

    #[test]
    fn test_fit_within_texture_limit_scales_uniformly() {
        assert_eq!(fit_within_texture_limit(1920, 1080, 8192), (1920, 1080));
        assert_eq!(fit_within_texture_limit(8192, 2000, 8192), (8192, 2000));
        assert_eq!(fit_within_texture_limit(10000, 3000, 8192), (8192, 2458));
        assert_eq!(fit_within_texture_limit(3000, 16384, 8192), (1500, 8192));
        assert_eq!(fit_within_texture_limit(100_000, 1, 2048), (2048, 1));
    }

    #[test]
    fn test_should_attempt_recovery_respects_retry_interval() {
        let now = Instant::now();
        let interval = Duration::from_secs(1);

        assert!(should_attempt_recovery(None, now, interval));

        let too_soon = now;
        assert!(!should_attempt_recovery(
            Some(too_soon),
            now + Duration::from_millis(999),
            interval
        ));

        assert!(should_attempt_recovery(
            Some(too_soon),
            now + Duration::from_secs(1),
            interval
        ));
    }

    #[test]
    fn test_release_held_inputs_clears_held_state_and_preserves_session_toggles() {
        let mut state = InteractionState {
            cursor_pos: (320.0, 240.0),
            window_cursor_pos: Some((310.0, 235.0)),
            right_mouse_down: true,
            left_mouse_down: true,
            middle_mouse_down: true,
            free_look_mode: true,
            shift_held: true,
            ctrl_held: true,
            keys_pressed: HashSet::from([KeyCode::KeyW, KeyCode::KeyA]),
            hovered_window: Some(1),
            hovered_uv: Some((0.25, 0.75)),
            focused_window: Some(0),
            dragging_window: Some(1),
            window_drag: None,
            minimap_dragging: true,
            minimap_drag_distance: 42.0,
            warp: WarpGesture::default(),
            overview_press: Some(OverviewPress {
                window: Some(1),
                travel_px: 3.0,
            }),
        };
        state.warp.begin(Some(1));
        state.warp.add_drag(100.0, 0.0);

        state.release_held();

        assert!(state.keys_pressed.is_empty());
        assert!(!state.left_mouse_down);
        assert!(!state.right_mouse_down);
        assert!(!state.shift_held);
        assert!(!state.ctrl_held);
        assert_eq!(state.dragging_window, None);
        assert!(!state.minimap_dragging);
        assert!(!state.middle_mouse_down);
        // A chord interrupted by a lost device must never fire later.
        assert!(!state.warp.is_active());
        assert_eq!(state.overview_press, None);
        assert_eq!(state.warp.release(), None);

        // Session toggles and non-held pointer/focus state should remain intact.
        assert!(state.free_look_mode);
        assert_eq!(state.cursor_pos, (320.0, 240.0));
        assert_eq!(state.hovered_window, Some(1));
        assert_eq!(state.hovered_uv, None);
        assert_eq!(state.focused_window, Some(0));
    }

    #[test]
    fn test_startup_config_parses_mode_reduced_motion_and_spawn() {
        let cfg = StartupConfig::parse_args(
            [
                "--mode=planisphere",
                "--reduced-motion",
                "--spawn=weston-terminal",
            ],
            false,
        );
        assert_eq!(cfg.initial_mode, PresentationMode::Planisphere2D);
        assert!(cfg.reduced_motion);
        #[cfg(not(target_arch = "wasm32"))]
        assert_eq!(cfg.spawn_command.as_deref(), Some("weston-terminal"));
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn test_fixed_desktop_opens_unless_a_mode_of_the_scene_is_asked_for() {
        let fixed = |args: &[&str]| StartupConfig::parse_args(args, false).fixed_desktop;
        assert!(fixed(&["--mode=2d", "--reduced-motion"]));
        assert!(fixed(&[]));
        assert!(fixed(&["--mode=unknown"]));
        for scene in ["--mode=3d", "--mode=sphere", "--mode=planisphere"] {
            assert!(!fixed(&[scene]), "{scene}");
        }
        assert!(!fixed(&["--mode=2d", "--mode=3d"]), "the last mode counts");
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn test_client_keys_skip_repeats_and_compositor_shortcuts() {
        assert!(forwards_key_to_client(false, false));
        assert!(!forwards_key_to_client(false, true));
        assert!(!forwards_key_to_client(true, false));
    }

    #[test]
    fn test_vault_copy_chords_yield_to_clients_except_in_lockdown() {
        assert!(vault_owns_copy_chords(false, false));
        assert!(!vault_owns_copy_chords(true, false));
        assert!(vault_owns_copy_chords(true, true));
    }

    #[test]
    fn test_startup_config_legacy_auto_spawn_fallback() {
        let cfg = StartupConfig::parse_args(["--mode=3d"], true);
        assert_eq!(cfg.initial_mode, PresentationMode::Sphere3D);
        assert!(!cfg.reduced_motion);
        #[cfg(not(target_arch = "wasm32"))]
        assert_eq!(cfg.spawn_command.as_deref(), Some("foot"));
    }
}
