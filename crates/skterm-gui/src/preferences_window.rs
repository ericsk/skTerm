//! Dedicated Native Preferences Window adhering to macOS Human Interface Guidelines (HIG).
//! Features a left category sidebar, rounded grouped inset cards, native toggle switches,
//! auto-discovered system monospace fonts, color picker, and real-time live preview.

mod form;

use crate::config::{Config, ConfigManager};
use crate::i18n::preferences as text;
use egui::{
    Align, Color32, Context, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui,
    Visuals,
};
use form::PreferencesForm;
use std::sync::Arc;
use tracing::info;
use wgpu::{
    CompositeAlphaMode, Device, DeviceDescriptor, Features, Instance, InstanceDescriptor, Limits,
    PowerPreference, PresentMode, Queue, RequestAdapterOptions, Surface, SurfaceConfiguration,
    TextureUsages,
};
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes, WindowId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferencesCategory {
    Appearance,
    Colors,
    Terminal,
    Cursor,
    Keybindings,
}

/// Render a macOS Sonoma Inset Grouped Table card with subtle 1px internal dividers.
pub struct InsetCardBuilder<'a> {
    pub ui: &'a mut Ui,
    pub row_count: usize,
}

impl<'a> InsetCardBuilder<'a> {
    pub fn row<F>(&mut self, label: &str, subtitle: Option<&str>, content: F)
    where
        F: FnOnce(&mut Ui),
    {
        if self.row_count > 0 {
            // Subtle 1px horizontal divider between grouped rows
            self.ui.add_space(4.0);
            let avail_w = self.ui.available_width().max(10.0);
            let min_pos = self.ui.cursor().min;
            let end_pos = min_pos + egui::vec2(avail_w, 0.0);
            self.ui.painter().line_segment(
                [min_pos, end_pos],
                Stroke::new(1.0_f32, Color32::from_rgb(46, 49, 63)),
            );
            self.ui.add_space(8.0);
        } else {
            self.ui.add_space(2.0);
        }

        self.ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(label)
                        .color(Color32::from_rgb(230, 234, 242))
                        .size(13.5),
                );
                if let Some(sub) = subtitle {
                    ui.label(
                        RichText::new(sub)
                            .color(Color32::from_rgb(135, 142, 160))
                            .size(11.0),
                    );
                }
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                content(ui);
            });
        });

        self.ui.add_space(6.0);
        self.row_count += 1;
    }

    /// A row whose content spans the full card width, stacked under the label.
    ///
    /// `row` puts the content in a right-aligned column, which is fine for a
    /// slider or a checkbox but far too cramped for a font list.
    pub fn block<F>(&mut self, label: &str, subtitle: Option<&str>, content: F)
    where
        F: FnOnce(&mut Ui),
    {
        if self.row_count > 0 {
            self.ui.add_space(4.0);
            let avail_w = self.ui.available_width().max(10.0);
            let min_pos = self.ui.cursor().min;
            let end_pos = min_pos + egui::vec2(avail_w, 0.0);
            self.ui.painter().line_segment(
                [min_pos, end_pos],
                Stroke::new(1.0_f32, Color32::from_rgb(46, 49, 63)),
            );
            self.ui.add_space(8.0);
        } else {
            self.ui.add_space(2.0);
        }

        self.ui.vertical(|ui| {
            ui.label(
                RichText::new(label)
                    .color(Color32::from_rgb(230, 234, 242))
                    .size(13.5),
            );
            if let Some(sub) = subtitle {
                ui.label(
                    RichText::new(sub)
                        .color(Color32::from_rgb(135, 142, 160))
                        .size(11.0),
                );
            }
            ui.add_space(6.0);
            content(ui);
        });

        self.ui.add_space(6.0);
        self.row_count += 1;
    }
}

pub fn render_inset_card<F>(ui: &mut Ui, title: &str, add_rows: F)
where
    F: FnOnce(&mut InsetCardBuilder),
{
    // UPPERCASE subtle grey section header
    ui.label(
        RichText::new(title.to_uppercase())
            .size(11.5)
            .color(Color32::from_rgb(140, 148, 168))
            .strong(),
    );
    ui.add_space(4.0);

    Frame::new()
        .fill(Color32::from_rgb(34, 36, 48))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 55, 72)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            let mut builder = InsetCardBuilder { ui, row_count: 0 };
            add_rows(&mut builder);
        });

    ui.add_space(16.0);
}

/// Render native macOS Sonoma green toggle switch (#30D158) with animated knob
pub fn render_macos_toggle_switch(ui: &mut Ui, value: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::new(38.0, 22.0), Sense::click());
    let hover = resp.hovered();

    let bg_color = if *value {
        if hover {
            Color32::from_rgb(52, 219, 98)
        } else {
            Color32::from_rgb(48, 209, 88) // Sonoma Toggle Green
        }
    } else if hover {
        Color32::from_rgb(68, 71, 88)
    } else {
        Color32::from_rgb(55, 58, 74)
    };

    ui.painter()
        .rect_filled(rect, CornerRadius::same(11), bg_color);

    let knob_radius = 8.5;
    let knob_x = if *value {
        rect.right() - knob_radius - 2.5
    } else {
        rect.left() + knob_radius + 2.5
    };
    let knob_center = egui::Pos2::new(knob_x, rect.center().y);

    // Subtle drop shadow under knob
    ui.painter().circle_filled(
        knob_center + egui::vec2(0.0, 1.5),
        knob_radius,
        Color32::from_black_alpha(90),
    );
    ui.painter()
        .circle_filled(knob_center, knob_radius, Color32::WHITE);

    if resp.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

/// Render macOS Sonoma Segmented Control pill container
pub fn render_macos_segmented_control<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;

    Frame::new()
        .fill(Color32::from_rgb(25, 27, 36))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 49, 64)))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(3, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (opt_val, opt_label) in options {
                    let is_selected = *current == *opt_val;
                    let (bg_col, text_col, stroke) = if is_selected {
                        (
                            Color32::from_rgb(58, 62, 82),
                            Color32::WHITE,
                            Stroke::new(1.0_f32, Color32::from_rgb(82, 87, 112)),
                        )
                    } else {
                        (
                            Color32::TRANSPARENT,
                            Color32::from_rgb(145, 152, 172),
                            Stroke::NONE,
                        )
                    };

                    let btn = egui::Button::new(
                        RichText::new(*opt_label)
                            .color(text_col)
                            .size(12.0)
                            .strong(),
                    )
                    .fill(bg_col)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(5));

                    if ui.add(btn).clicked() && !is_selected {
                        *current = *opt_val;
                        changed = true;
                    }
                }
            });
        });

    changed
}

/// Render 5 color preview dots for preset themes
pub fn render_theme_color_preview(ui: &mut Ui, theme: &str) {
    let palette = match theme {
        "catppuccin-mocha" => [
            Color32::from_rgb(245, 224, 220),
            Color32::from_rgb(249, 226, 175),
            Color32::from_rgb(166, 227, 161),
            Color32::from_rgb(137, 220, 235),
            Color32::from_rgb(180, 190, 254),
        ],
        "tokyo-night" => [
            Color32::from_rgb(192, 202, 245),
            Color32::from_rgb(255, 158, 100),
            Color32::from_rgb(158, 206, 106),
            Color32::from_rgb(125, 205, 245),
            Color32::from_rgb(187, 154, 247),
        ],
        "dracula" => [
            Color32::from_rgb(248, 248, 242),
            Color32::from_rgb(241, 250, 140),
            Color32::from_rgb(80, 250, 123),
            Color32::from_rgb(139, 233, 253),
            Color32::from_rgb(189, 147, 249),
        ],
        "solarized-dark" => [
            Color32::from_rgb(131, 148, 150),
            Color32::from_rgb(181, 137, 0),
            Color32::from_rgb(133, 153, 0),
            Color32::from_rgb(42, 161, 152),
            Color32::from_rgb(108, 113, 196),
        ],
        "nord" => [
            Color32::from_rgb(216, 222, 233),
            Color32::from_rgb(235, 203, 139),
            Color32::from_rgb(163, 190, 140),
            Color32::from_rgb(136, 192, 208),
            Color32::from_rgb(180, 142, 173),
        ],
        _ => [
            Color32::from_rgb(220, 220, 220),
            Color32::from_rgb(245, 190, 80),
            Color32::from_rgb(120, 210, 110),
            Color32::from_rgb(110, 190, 240),
            Color32::from_rgb(170, 140, 230),
        ],
    };

    ui.horizontal(|ui| {
        for col in palette {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::new(14.0, 14.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 7.0, col);
            ui.painter().circle_stroke(
                rect.center(),
                7.0,
                Stroke::new(1.0_f32, Color32::from_black_alpha(100)),
            );
        }
    });
}

/// Render macOS keyboard badge pill (e.g. ⌘ Cmd, ⌥ Opt, ⌃ Ctrl, ⇧ Shift)
pub fn render_macos_keyboard_badge(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(Color32::from_rgb(42, 45, 58))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(68, 72, 92)))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .color(Color32::from_rgb(235, 240, 255))
                    .size(11.5)
                    .strong(),
            );
        });
}

pub fn render_color_row(ui: &mut Ui, label: &str, hex_val: &mut String) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .color(Color32::from_rgb(230, 234, 242))
                .size(13.5),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !hex_val.is_empty()
                && ui
                    .button("✖")
                    .on_hover_text(text::RESET_DEFAULT.get())
                    .clicked()
            {
                hex_val.clear();
            }

            let mut current_col =
                parse_hex_color(hex_val).unwrap_or(Color32::from_rgb(100, 100, 120));
            let resp = ui.color_edit_button_srgba(&mut current_col);
            if resp.changed() {
                *hex_val = format!(
                    "#{:02x}{:02x}{:02x}",
                    current_col.r(),
                    current_col.g(),
                    current_col.b()
                );
            }

            ui.add(
                egui::TextEdit::singleline(hex_val)
                    .hint_text(text::INHERIT_THEME.get())
                    .desired_width(110.0),
            );
        });
    });
}

pub fn rgba_to_color32(rgba: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (rgba[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        255,
    )
}

pub fn render_color_row_with_presets(
    ui: &mut Ui,
    fallback_col: Color32,
    hex_val: &mut String,
    presets: &[(&str, Color32, &str)],
) {
    // Called inside `b.row`, which uses `Layout::right_to_left`.
    // Wrapping in `ui.horizontal` restores natural left-to-right ordering inside the right-aligned slot.
    ui.horizontal(|ui| {
        for (code, col, tooltip) in presets {
            ui.push_id(code, |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(egui::Vec2::new(18.0, 18.0), Sense::click());
                let stroke = if hex_val.eq_ignore_ascii_case(code) {
                    Stroke::new(2.0_f32, Color32::from_rgb(10, 132, 255))
                } else if resp.hovered() {
                    Stroke::new(1.3_f32, Color32::WHITE)
                } else {
                    Stroke::new(0.8_f32, Color32::from_white_alpha(90))
                };
                ui.painter().circle_filled(rect.center(), 7.0, *col);
                ui.painter().circle_stroke(rect.center(), 7.0, stroke);
                let resp = resp.on_hover_text(format!("{} ({})", tooltip, code));
                if resp.clicked() {
                    *hex_val = code.to_string();
                }
            });
        }

        let mut current_col = parse_hex_color(hex_val).unwrap_or(fallback_col);
        let resp = ui
            .color_edit_button_srgba(&mut current_col)
            .on_hover_text(text::PICK_COLOR.get());
        if resp.changed() {
            *hex_val = format!(
                "#{:02x}{:02x}{:02x}",
                current_col.r(),
                current_col.g(),
                current_col.b()
            );
        }

        ui.add(
            egui::TextEdit::singleline(hex_val)
                .hint_text(text::INHERIT_THEME.get())
                .desired_width(96.0)
                .font(egui::TextStyle::Monospace),
        );

        if !hex_val.trim().is_empty()
            && ui
                .button("✖")
                .on_hover_text(text::CLEAR_OVERRIDE.get())
                .clicked()
        {
            hex_val.clear();
        }
    });
}

/// Standalone macOS HIG-compliant Preferences Window state and WGPU rendering context.
pub struct PreferencesWindow {
    pub window: Arc<Window>,
    pub surface: Surface<'static>,
    pub device: Device,
    pub queue: Queue,
    pub config: SurfaceConfiguration,
    pub egui_ctx: Context,
    pub egui_state: egui_winit::State,
    pub egui_renderer: egui_wgpu::Renderer,

    // Internal navigation & state
    pub active_category: PreferencesCategory,
    pub detected_fonts: Vec<String>,
    pub should_close: bool,
    pub needs_redraw: bool,
    pub is_occluded: bool,
    pub has_presented_first_frame: bool,
    pub initial_occlusion_retries: u8,
    pub next_repaint_at: Option<std::time::Instant>,
    pub show_all_fonts: bool,
    pub show_manual_font_input: bool,
    pub show_ansi_palette: bool,
    pub keybinding_filter: String,
    pub keybinding_os_mode: u8,

    form: PreferencesForm,
}

impl PreferencesWindow {
    pub const WINDOW_WIDTH: f64 = 820.0;
    pub const WINDOW_HEIGHT: f64 = 600.0;

    pub async fn create(
        event_loop: &ActiveEventLoop,
        initial_config: &Config,
    ) -> anyhow::Result<Self> {
        let window_attrs = WindowAttributes::default()
            .with_title(text::PREFERENCES_TITLE.get())
            .with_inner_size(LogicalSize::new(Self::WINDOW_WIDTH, Self::WINDOW_HEIGHT))
            .with_min_inner_size(LogicalSize::new(680.0, 460.0))
            .with_resizable(true);

        #[cfg(target_os = "macos")]
        let window_attrs = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            window_attrs.with_title_hidden(false)
        };

        let window_attrs = crate::icon::configure_window_attributes(window_attrs);

        let window = Arc::new(event_loop.create_window(window_attrs)?);
        crate::icon::apply_window_icon(&window);

        #[cfg(target_os = "macos")]
        {
            use objc2::msg_send;
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = window.window_handle() {
                if let RawWindowHandle::AppKit(appkit) = handle.as_raw() {
                    let view_ptr = appkit.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
                    if !view_ptr.is_null() {
                        unsafe {
                            let win_ptr: *mut objc2::runtime::AnyObject =
                                msg_send![view_ptr, window];
                            if !win_ptr.is_null() {
                                // NSWindowTabbingModeDisallowed = 2: keep Preferences as a
                                // standalone dialog even when macOS is set to "Always prefer tabs".
                                let _: () = msg_send![win_ptr, setTabbingMode: 2isize];
                                let _: () = msg_send![win_ptr, center];
                            }
                        }
                    }
                }
            }
        }

        let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone())?;

        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await?;

        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                label: Some("skterm_pref_device"),
                required_features: Features::empty(),
                required_limits: Limits::default(),
                memory_hints: Default::default(),
                ..Default::default()
            })
            .await?;

        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let surface_caps = surface.get_capabilities(&adapter);
        // egui-wgpu prefers non-sRGB (gamma-space) formats such as Bgra8Unorm / Rgba8Unorm.
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width,
            height,
            present_mode: PresentMode::AutoVsync,
            alpha_mode: CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let egui_ctx = Context::default();
        crate::egui_fonts::setup_egui_cjk_fonts(&egui_ctx);
        Self::apply_macos_hig_theme(&egui_ctx);

        let scale = window.scale_factor() as f32;
        let max_texture_side = device.limits().max_texture_dimension_2d as usize;
        let mut egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::viewport::ViewportId::ROOT,
            &window,
            Some(scale),
            None,
            Some(max_texture_side),
        );
        egui_state.egui_input_mut().focused = window.has_focus();

        let egui_renderer = egui_wgpu::Renderer::new(
            &device,
            surface_format,
            egui_wgpu::RendererOptions::default(),
        );

        let detected_fonts = skterm_render::atlas::installed_font_families();

        let instance = Self {
            window,
            surface,
            device,
            queue,
            config,
            egui_ctx,
            egui_state,
            egui_renderer,
            active_category: PreferencesCategory::Appearance,
            detected_fonts,
            should_close: false,
            needs_redraw: true,
            is_occluded: false,
            has_presented_first_frame: false,
            initial_occlusion_retries: 0,
            next_repaint_at: None,
            show_all_fonts: false,
            show_manual_font_input: false,
            show_ansi_palette: false,
            keybinding_filter: String::new(),
            keybinding_os_mode: 0,

            form: PreferencesForm::from_config(initial_config),
        };
        Ok(instance)
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Returns the form's configuration if it differs from what is currently applied.
    pub fn check_changed(&mut self, config_manager: &ConfigManager) -> Option<Config> {
        let cur = self.to_config(&config_manager.current_config);
        if cur != config_manager.current_config {
            Some(cur)
        } else {
            None
        }
    }

    /// Configure modern macOS HIG aesthetics with dark translucent tones & rounded elements.
    fn apply_macos_hig_theme(ctx: &Context) {
        let mut visuals = Visuals::dark();
        visuals.window_fill = Color32::from_rgb(26, 27, 34);
        visuals.panel_fill = Color32::from_rgb(28, 29, 38);
        visuals.override_text_color = Some(Color32::from_rgb(230, 234, 242));

        // Rounded styling
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);

        // macOS selection blue
        visuals.selection.bg_fill = Color32::from_rgb(10, 132, 255); // Sonoma Accent Blue
        visuals.selection.stroke = Stroke::NONE;

        ctx.set_visuals(visuals);
    }

    pub fn sync_window_geometry(&mut self, columns: u16, rows: u16) {
        self.form.sync_window_geometry(columns, rows);
    }

    pub fn load_from_config(&mut self, config: &Config) {
        self.form.load_from_config(config);
    }

    pub fn to_config(&self, base: &Config) -> Config {
        self.form.to_config(base)
    }

    /// Render Preferences Window UI and return Option<Config> if any values were modified (for Live Sync).
    pub fn render_frame(&mut self, config_manager: &ConfigManager) -> Option<Config> {
        let expected_title = text::PREFERENCES_TITLE.get();
        if self.window.title() != expected_title {
            self.window.set_title(expected_title);
        }

        let cur_size = self.window.inner_size();
        if cur_size.width == 0 || cur_size.height == 0 {
            self.needs_redraw = false;
            return self.check_changed(config_manager);
        }
        if cur_size.width != self.config.width || cur_size.height != self.config.height {
            self.resize(cur_size);
        }

        // IMPORTANT: Acquire the GPU surface texture BEFORE calling `take_egui_input` / `run_ui`.
        //
        // On macOS with wgpu 30+, a newly created NSWindow reports `CurrentSurfaceTexture::Occluded`
        // on its initial `drawRect:` before WindowServer finishes compositing it onscreen.
        // Running `egui_ctx.run_ui` before acquiring the surface drains `Fonts::font_image_delta()`
        // (`TextureId::Managed(0)`), and returning early on `Occluded` drops that initial
        // `TexturesDelta` forever — causing `egui_wgpu` to skip 100% of draw calls ("Missing texture:
        // Managed(0)") and leaving the Preferences window completely blank on all subsequent frames.
        let (output, suboptimal) = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => (t, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => (t, true),
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.resize(self.window.inner_size());
                self.needs_redraw = true;
                self.window.request_redraw();
                return self.check_changed(config_manager);
            }
            wgpu::CurrentSurfaceTexture::Timeout => {
                self.needs_redraw = false;
                self.next_repaint_at =
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(16));
                return self.check_changed(config_manager);
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                self.is_occluded = true;
                self.needs_redraw = false;
                if !self.has_presented_first_frame && self.initial_occlusion_retries < 60 {
                    self.initial_occlusion_retries += 1;
                    self.next_repaint_at =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(16));
                }
                return self.check_changed(config_manager);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                info!("Surface validation error in preferences window");
                self.needs_redraw = false;
                return self.check_changed(config_manager);
            }
        };

        self.is_occluded = false;
        self.needs_redraw = false;

        let raw_input = self.egui_state.take_egui_input(&self.window);

        let egui_ctx = self.egui_ctx.clone();
        let full_output = egui_ctx.run_ui(raw_input, |ui| {
            // Support closing the Preferences window via Esc (when no text box has focus) or Ctrl/Cmd+W
            let wants_kb = ui.ctx().egui_wants_keyboard_input();
            let close_shortcut = ui.ctx().input(|i| {
                let esc = i.key_pressed(egui::Key::Escape) && !wants_kb;
                let cmd_w =
                    i.key_pressed(egui::Key::W) && (i.modifiers.command || i.modifiers.ctrl);
                esc || cmd_w
            });
            if close_shortcut {
                self.should_close = true;
            }

            // macOS Sonoma Sidebar Navigation (with embedded bottom utility actions)
            egui::Panel::left("pref_sidebar")
                .exact_size(195.0)
                .frame(
                    Frame::new()
                        .fill(Color32::from_rgb(22, 23, 30))
                        .inner_margin(Margin::symmetric(14, 18)),
                )
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            // macOS green status dot + title
                            let (rect, _) =
                                ui.allocate_exact_size(egui::Vec2::new(9.0, 9.0), Sense::hover());
                            ui.painter().circle_filled(
                                rect.center(),
                                4.5,
                                Color32::from_rgb(48, 209, 88),
                            );
                            ui.label(
                                RichText::new(text::SETTINGS_TITLE.get())
                                    .size(15.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                        });

                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(text::SYNC_ACTIVE.get())
                                .size(11.0)
                                .color(Color32::from_rgb(120, 130, 155)),
                        );

                        ui.add_space(16.0);

                        self.render_sidebar_item(
                            ui,
                            PreferencesCategory::Appearance,
                            text::APPEARANCE.get(),
                            "Appearance",
                        );
                        self.render_sidebar_item(
                            ui,
                            PreferencesCategory::Colors,
                            text::COLORS.get(),
                            "Colors",
                        );
                        self.render_sidebar_item(
                            ui,
                            PreferencesCategory::Terminal,
                            text::TERMINAL.get(),
                            "Terminal",
                        );
                        self.render_sidebar_item(
                            ui,
                            PreferencesCategory::Cursor,
                            text::CURSOR.get(),
                            "Cursor",
                        );
                        self.render_sidebar_item(
                            ui,
                            PreferencesCategory::Keybindings,
                            text::KEYBINDINGS.get(),
                            "Keybindings",
                        );
                    });

                    // Bottom docked actions in Sidebar
                    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                        ui.add_space(2.0);
                        if ui
                            .button(
                                RichText::new(text::CLOSE_WINDOW.get())
                                    .size(12.0)
                                    .color(Color32::from_rgb(210, 155, 160)),
                            )
                            .on_hover_text(text::CLOSE_HINT.get())
                            .clicked()
                        {
                            self.should_close = true;
                        }
                        ui.add_space(4.0);
                        if ui
                            .button(
                                RichText::new(text::EDIT_CONFIG.get())
                                    .size(12.0)
                                    .color(Color32::from_rgb(180, 195, 225)),
                            )
                            .on_hover_text(text::EDIT_HINT.get())
                            .clicked()
                        {
                            config_manager.open_in_editor();
                        }
                        ui.add_space(4.0);
                        if ui
                            .button(
                                RichText::new(text::RESET_ALL.get())
                                    .size(12.0)
                                    .color(Color32::from_rgb(160, 165, 185)),
                            )
                            .on_hover_text(text::RESET_HINT.get())
                            .clicked()
                        {
                            self.load_from_config(&Config::default());
                        }
                        ui.add_space(8.0);
                        let (divider_rect, _) = ui.allocate_exact_size(
                            egui::Vec2::new(ui.available_width(), 1.0),
                            Sense::hover(),
                        );
                        ui.painter().line_segment(
                            [divider_rect.left_center(), divider_rect.right_center()],
                            Stroke::new(1.0_f32, Color32::from_rgb(42, 45, 60)),
                        );
                        ui.add_space(6.0);
                        self.render_sidebar_ota_card(ui);
                    });
                });

            // Right Main Content Panel (Grouped Inset Cards)
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(Color32::from_rgb(28, 29, 38))
                        .inner_margin(Margin::symmetric(26, 22)),
                )
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| match self.active_category {
                        PreferencesCategory::Appearance => self.render_appearance_view(ui),
                        PreferencesCategory::Colors => self.render_colors_view(ui),
                        PreferencesCategory::Terminal => self.render_terminal_view(ui),
                        PreferencesCategory::Cursor => self.render_cursor_view(ui),
                        PreferencesCategory::Keybindings => self.render_keybindings_view(ui),
                    });
                });
        });

        if let Some(vp_out) = full_output
            .viewport_output
            .get(&egui::viewport::ViewportId::ROOT)
        {
            if vp_out.repaint_delay.is_zero() {
                self.needs_redraw = true;
                self.next_repaint_at = None;
                self.window.request_redraw();
            } else if vp_out.repaint_delay < std::time::Duration::from_secs(3600) {
                self.next_repaint_at = std::time::Instant::now().checked_add(vp_out.repaint_delay);
            } else {
                self.next_repaint_at = None;
            }
        }

        self.egui_state
            .handle_platform_output(&self.window, full_output.platform_output);

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pref_encoder"),
            });

        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [output.texture.width(), output.texture.height()],
            pixels_per_point: full_output.pixels_per_point,
        };

        let clipped_primitives = self
            .egui_ctx
            .tessellate(full_output.shapes, screen_descriptor.pixels_per_point);

        let mut textures_delta = full_output.textures_delta;
        for (id, deltas) in textures_delta.set.drain() {
            for delta in &deltas {
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, id, delta);
            }
        }

        let user_cmd_bufs = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &clipped_primitives,
            &screen_descriptor,
        );

        {
            let mut render_pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("pref_render_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 28.0 / 255.0,
                                g: 29.0 / 255.0,
                                b: 38.0 / 255.0,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();

            self.egui_renderer
                .render(&mut render_pass, &clipped_primitives, &screen_descriptor);
        }

        for id in textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }

        self.queue.submit(
            user_cmd_bufs
                .into_iter()
                .chain(std::iter::once(encoder.finish())),
        );
        self.queue.present(output);

        self.has_presented_first_frame = true;
        self.initial_occlusion_retries = 0;

        if suboptimal {
            self.resize(self.window.inner_size());
            self.needs_redraw = true;
            self.window.request_redraw();
        }

        self.check_changed(config_manager)
    }

    fn render_sidebar_item(
        &mut self,
        ui: &mut Ui,
        cat: PreferencesCategory,
        label: &str,
        _sub: &str,
    ) {
        let is_selected = self.active_category == cat;
        let bg_color = if is_selected {
            Color32::from_rgb(50, 60, 85)
        } else {
            Color32::TRANSPARENT
        };
        let text_color = if is_selected {
            Color32::WHITE
        } else {
            Color32::from_rgb(180, 185, 200)
        };

        let frame = Frame::new()
            .fill(bg_color)
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(10, 8));

        let res = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).color(text_color).size(13.5).strong());
            });
        });

        if res.response.interact(Sense::click()).clicked() {
            self.active_category = cat;
        }
        ui.add_space(3.0);
    }

    fn render_sidebar_ota_card(&self, ui: &mut Ui) {
        use crate::updater::{
            current_update_status, restart_application, trigger_check_for_updates,
            trigger_download_and_install, UpdateStatus, CURRENT_VERSION, GITHUB_RELEASES_PAGE,
        };

        let status = current_update_status();
        Frame::new()
            .fill(Color32::from_rgb(28, 31, 42))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 50, 68)))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("skTerm v{}", CURRENT_VERSION))
                                .size(11.0)
                                .strong()
                                .color(Color32::from_rgb(190, 198, 220)),
                        );
                    });
                    ui.add_space(3.0);
                    match status {
                        UpdateStatus::Idle => {
                            if ui.small_button(text::CHECK_UPDATES.get()).clicked() {
                                trigger_check_for_updates(true);
                            }
                        }
                        UpdateStatus::Checking => {
                            ui.label(
                                RichText::new(text::CHECKING.get())
                                    .size(10.5)
                                    .color(Color32::from_rgb(140, 180, 250)),
                            );
                        }
                        UpdateStatus::UpToDate { .. } => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(text::UP_TO_DATE.get())
                                        .size(10.5)
                                        .color(Color32::from_rgb(80, 205, 120)),
                                );
                                if ui
                                    .small_button("↻")
                                    .on_hover_text(text::CHECK_AGAIN.get())
                                    .clicked()
                                {
                                    trigger_check_for_updates(true);
                                }
                            });
                        }
                        UpdateStatus::Available(info) => {
                            ui.label(
                                RichText::new(format!(
                                    "✨ {} {}",
                                    text::NEW_VERSION.get(),
                                    info.tag_name
                                ))
                                .size(11.0)
                                .strong()
                                .color(Color32::from_rgb(255, 205, 80)),
                            );
                            ui.add_space(2.0);
                            if ui.small_button(text::INSTALL_UPDATE.get()).clicked() {
                                trigger_download_and_install(info);
                            }
                        }
                        UpdateStatus::Downloading { stage, .. } => {
                            ui.label(
                                RichText::new(format!("⬇ {}: {}", text::DOWNLOADING.get(), stage))
                                    .size(10.5)
                                    .color(Color32::from_rgb(120, 185, 255)),
                            );
                        }
                        UpdateStatus::ReadyToRestart {
                            version,
                            target_path,
                        } => {
                            ui.label(
                                RichText::new(format!("✅ v{} {}", version, text::READY.get()))
                                    .size(10.5)
                                    .strong()
                                    .color(Color32::from_rgb(80, 215, 130)),
                            );
                            if ui.small_button(text::RESTART_NOW.get()).clicked() {
                                restart_application(&target_path);
                            }
                        }
                        UpdateStatus::Failed(err) => {
                            ui.label(
                                RichText::new(text::UPDATE_FAILED.get())
                                    .size(10.5)
                                    .color(Color32::from_rgb(235, 115, 110)),
                            )
                            .on_hover_text(&err);
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button(text::RETRY.get())
                                    .on_hover_text(&err)
                                    .clicked()
                                {
                                    trigger_check_for_updates(true);
                                }
                                if ui
                                    .small_button("GitHub")
                                    .on_hover_text(GITHUB_RELEASES_PAGE)
                                    .clicked()
                                {
                                    let _ = crate::app::open_url_in_browser(GITHUB_RELEASES_PAGE);
                                }
                            });
                        }
                    }
                });
            });
    }

    /// Resolve effective theme + custom overrides for live preview inside Preferences.
    fn effective_colors(&self) -> (Color32, Color32, Color32, Color32, [Color32; 16]) {
        let preset = crate::config::Theme::get(&self.form.theme);
        let bg = parse_hex_color(&self.form.bg_override)
            .unwrap_or_else(|| rgba_to_color32(preset.background));
        let fg = parse_hex_color(&self.form.fg_override)
            .unwrap_or_else(|| rgba_to_color32(preset.foreground));
        let cur = parse_hex_color(&self.form.cursor_override)
            .unwrap_or_else(|| rgba_to_color32(preset.cursor));
        let sel = parse_hex_color(&self.form.selection_override)
            .unwrap_or_else(|| rgba_to_color32(preset.selection));
        let pal = std::array::from_fn(|i| {
            parse_hex_color(&self.form.palette_overrides[i])
                .unwrap_or_else(|| rgba_to_color32(preset.palette[i]))
        });
        (bg, fg, cur, sel, pal)
    }

    /// Render a live terminal preview card reflecting current theme, overrides, cursor, and line height.
    fn render_terminal_live_preview(&self, ui: &mut Ui) {
        let (bg, fg, cur_col, sel_col, pal) = self.effective_colors();

        Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.2_f32, Color32::from_rgb(58, 62, 82)))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let row_spacing = ((self.form.line_height - 1.0).max(0.0) * 14.0).round();

                // Header bar inside preview
                ui.horizontal(|ui| {
                    for dot_col in [
                        Color32::from_rgb(255, 95, 86),
                        Color32::from_rgb(255, 189, 46),
                        Color32::from_rgb(39, 201, 63),
                    ] {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.5, dot_col);
                    }
                    ui.add_space(6.0);
                    let font_summary = if self.form.font_family.trim().is_empty() {
                        text::SYSTEM_MONOSPACE.get()
                        .to_string()
                    } else {
                        self.form.font_family
                            .split(',')
                            .next()
                            .unwrap_or(text::DEFAULT_VALUE.get())
                            .trim()
                            .to_string()
                    };
                    let preview_header = match crate::i18n::current_locale() {
                        crate::i18n::Locale::ZhTw => format!(
                            "即時預覽 — 主題: {} ｜ 字型: {} ({:.1}pt, 行高 {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                        crate::i18n::Locale::ZhCn => format!(
                            "实时预览 — 主题: {} ｜ 字体: {} ({:.1}pt, 行高 {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                        crate::i18n::Locale::En => format!(
                            "Live Preview — Theme: {} ｜ Font: {} ({:.1}pt, Line Height {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                        crate::i18n::Locale::Ja => format!(
                            "ライブプレビュー — テーマ: {} ｜ フォント: {} ({:.1}pt, 行の高さ {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                        crate::i18n::Locale::Ko => format!(
                            "실시간 미리보기 — 테마: {} ｜ 글꼴: {} ({:.1}pt, 줄 높이 {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                        crate::i18n::Locale::Es => format!(
                            "Vista previa — Tema: {} ｜ Fuente: {} ({:.1}pt, Interlineado {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                        crate::i18n::Locale::Fr => format!(
                            "Aperçu en direct — Thème : {} ｜ Police : {} ({:.1}pt, Interligne {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                        crate::i18n::Locale::De => format!(
                            "Live-Vorschau — Thema: {} ｜ Schrift: {} ({:.1}pt, Zeilenhöhe {:.2}x)",
                            self.form.theme, font_summary, self.form.font_size, self.form.line_height
                        ),
                    };
                    ui.label(
                        RichText::new(preview_header)
                            .size(11.0)
                            .color(fg.gamma_multiply(0.65)),
                    );
                });

                ui.add_space(6.0 + row_spacing * 0.5);

                // Line 1: Prompt + command
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(
                        RichText::new("ericsk@skterm")
                            .monospace()
                            .size(12.5)
                            .strong()
                            .color(pal[2]),
                    );
                    ui.label(RichText::new(":").monospace().size(12.5).color(fg));
                    ui.label(
                        RichText::new("~/Projects/skTerm")
                            .monospace()
                            .size(12.5)
                            .strong()
                            .color(pal[4]),
                    );
                    ui.label(
                        RichText::new(" (main) ")
                            .monospace()
                            .size(12.5)
                            .color(pal[3]),
                    );
                    ui.label(RichText::new("$ ").monospace().size(12.5).color(pal[6]));
                    ui.label(
                        RichText::new("cargo test --workspace")
                            .monospace()
                            .size(12.5)
                            .color(fg),
                    );
                });

                ui.add_space(row_spacing);

                // Line 2: Simulated selection highlight + ANSI status colors
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new("   Compiling")
                            .monospace()
                            .size(12.0)
                            .strong()
                            .color(pal[2]),
                    );
                    Frame::new()
                        .fill(sel_col)
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(4, 1))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(text::SELECTION_PREVIEW.get())
                                .monospace()
                                .size(12.0)
                                .color(fg),
                            );
                        });
                    ui.label(
                        RichText::new("WARN: 0")
                            .monospace()
                            .size(12.0)
                            .color(pal[3]),
                    );
                    ui.label(RichText::new("ERR: 0").monospace().size(12.0).color(pal[1]));
                });

                ui.add_space(row_spacing);

                // Line 3: Active cursor preview
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(
                        RichText::new("✓ 42 passed; 0 failed  $")
                            .monospace()
                            .size(12.5)
                            .color(pal[10]),
                    );
                    ui.add_space(6.0);
                    let (cur_rect, _) =
                        ui.allocate_exact_size(egui::vec2(9.0, 16.0), Sense::hover());
                    match self.form.cursor_shape.as_str() {
                        "beam" => {
                            let beam = egui::Rect::from_min_size(
                                cur_rect.min,
                                egui::vec2(2.2, cur_rect.height()),
                            );
                            ui.painter().rect_filled(beam, CornerRadius::ZERO, cur_col);
                        }
                        "underline" => {
                            let ul = egui::Rect::from_min_size(
                                egui::pos2(cur_rect.min.x, cur_rect.max.y - 2.5),
                                egui::vec2(cur_rect.width(), 2.5),
                            );
                            ui.painter().rect_filled(ul, CornerRadius::ZERO, cur_col);
                        }
                        _ => {
                            ui.painter()
                                .rect_filled(cur_rect, CornerRadius::same(1), cur_col);
                        }
                    }
                });
            });
        ui.add_space(12.0);
    }

    fn render_font_picker_popup(&mut self, ui: &mut Ui) -> Option<String> {
        ui.add(
            egui::TextEdit::singleline(&mut self.form.font_picker_filter)
                .hint_text(text::SEARCH_FONTS.get())
                .desired_width(250.0),
        );
        ui.add_space(4.0);
        let mut only_recommended = !self.show_all_fonts;
        if ui
            .checkbox(&mut only_recommended, text::FILTER_FONTS.get())
            .changed()
        {
            self.show_all_fonts = !only_recommended;
        }
        ui.add_space(4.0);

        let needle = self.form.font_picker_filter.to_lowercase();
        let matches: Vec<&String> = self
            .detected_fonts
            .iter()
            .filter(|f| {
                let name_match = needle.is_empty() || f.to_lowercase().contains(&needle);
                let type_match = self.show_all_fonts || skterm_render::is_terminal_friendly_font(f);
                name_match && type_match
            })
            .collect();

        let count_text = match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhTw => format!(
                "符合條件：{} / {} 個系統字型家族",
                matches.len(),
                self.detected_fonts.len()
            ),
            crate::i18n::Locale::ZhCn => format!(
                "符合条件：{} / {} 个系统字体家族",
                matches.len(),
                self.detected_fonts.len()
            ),
            crate::i18n::Locale::En => format!(
                "Matching: {} / {} system font families",
                matches.len(),
                self.detected_fonts.len()
            ),
            crate::i18n::Locale::Ja => format!(
                "一致：{} / {} システムフォントファミリー",
                matches.len(),
                self.detected_fonts.len()
            ),
            crate::i18n::Locale::Ko => format!(
                "일치: {} / {} 시스템 글꼴 패밀리",
                matches.len(),
                self.detected_fonts.len()
            ),
            crate::i18n::Locale::Es => format!(
                "Coincidencias: {} / {} familias de fuentes del sistema",
                matches.len(),
                self.detected_fonts.len()
            ),
            crate::i18n::Locale::Fr => format!(
                "Correspondances : {} / {} familles de polices système",
                matches.len(),
                self.detected_fonts.len()
            ),
            crate::i18n::Locale::De => format!(
                "Treffer: {} / {} System-Schriftfamilien",
                matches.len(),
                self.detected_fonts.len()
            ),
        };
        ui.label(
            RichText::new(count_text)
                .size(10.5)
                .color(Color32::from_rgb(120, 128, 145)),
        );
        ui.add_space(2.0);

        let mut pick: Option<String> = None;
        egui::ScrollArea::vertical()
            .max_height(250.0)
            .show(ui, |ui| {
                for f in matches {
                    if ui.selectable_label(false, f).clicked() {
                        pick = Some(f.clone());
                    }
                }
            });
        pick
    }

    // 1. Appearance Tab View
    fn render_appearance_view(&mut self, ui: &mut Ui) {
        render_inset_card(ui, text::TYPOGRAPHY.get(), |b| {
            b.block(
                text::FONT_ORDER.get(),
                Some(text::FALLBACK_HINT.get()),
                |ui| {
                    // Rebuild resolution preview only when committed font_family changes
                    if self.form.font_preview_src != self.form.font_family {
                        self.form.font_preview_src = self.form.font_family.clone();
                        self.form.font_preview = self
                            .form
                            .font_family
                            .split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|name| {
                                let resolved =
                                    skterm_render::atlas::resolve_font_path(name).map(|p| {
                                        p.file_name()
                                            .map(|f| f.to_string_lossy().into_owned())
                                            .unwrap_or_default()
                                    });
                                (name.to_string(), resolved)
                            })
                            .collect();
                    }

                    let mut chain: Vec<String> = self
                        .form
                        .font_family
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let mut chain_modified = false;

                    if self.form.font_preview.is_empty() {
                        Frame::new()
                            .fill(Color32::from_rgb(26, 28, 37))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 49, 64)))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(text::NO_CUSTOM_FONT.get())
                                        .size(12.0)
                                        .color(Color32::from_rgb(150, 158, 178)),
                                );
                            });
                    } else {
                        let len = self.form.font_preview.len();
                        let mut move_up: Option<usize> = None;
                        let mut move_down: Option<usize> = None;
                        let mut remove_idx: Option<usize> = None;

                        for (idx, (name, resolved)) in self.form.font_preview.iter().enumerate() {
                            Frame::new()
                                .fill(Color32::from_rgb(26, 28, 37))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 49, 64)))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let badge_text = if idx == 0 {
                                            text::PRIMARY.get().to_string()
                                        } else {
                                            format!("{} #{}", text::FALLBACK.get(), idx)
                                        };
                                        let badge_bg = if idx == 0 {
                                            Color32::from_rgb(28, 68, 125)
                                        } else {
                                            Color32::from_rgb(42, 45, 58)
                                        };
                                        Frame::new()
                                            .fill(badge_bg)
                                            .corner_radius(CornerRadius::same(4))
                                            .inner_margin(Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(badge_text)
                                                        .size(10.5)
                                                        .strong()
                                                        .color(Color32::WHITE),
                                                );
                                            });

                                        match resolved {
                                            Some(file) => {
                                                ui.label(
                                                    RichText::new("●")
                                                        .size(10.5)
                                                        .color(Color32::from_rgb(90, 200, 120)),
                                                );
                                                ui.label(
                                                    RichText::new(name)
                                                        .size(12.5)
                                                        .strong()
                                                        .color(Color32::WHITE),
                                                );
                                                ui.label(
                                                    RichText::new(format!("→ {}", file))
                                                        .size(11.0)
                                                        .color(Color32::from_rgb(135, 142, 160)),
                                                );
                                            }
                                            None => {
                                                ui.label(
                                                    RichText::new("●")
                                                        .size(10.5)
                                                        .color(Color32::from_rgb(235, 110, 100)),
                                                );
                                                ui.label(
                                                    RichText::new(name)
                                                        .size(12.5)
                                                        .color(Color32::from_rgb(235, 180, 175)),
                                                );
                                                ui.label(
                                                    RichText::new(text::MISSING_FONT.get())
                                                        .size(11.0)
                                                        .color(Color32::from_rgb(235, 110, 100)),
                                                );
                                            }
                                        }

                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button("✖")
                                                    .on_hover_text(text::REMOVE_FONT.get())
                                                    .clicked()
                                                {
                                                    remove_idx = Some(idx);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        idx + 1 < len,
                                                        egui::Button::new("↓").small(),
                                                    )
                                                    .on_hover_text(text::MOVE_DOWN.get())
                                                    .clicked()
                                                {
                                                    move_down = Some(idx);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        idx > 0,
                                                        egui::Button::new("↑").small(),
                                                    )
                                                    .on_hover_text(text::MOVE_UP.get())
                                                    .clicked()
                                                {
                                                    move_up = Some(idx);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }

                        if let Some(i) = move_up {
                            chain.swap(i, i - 1);
                            chain_modified = true;
                        } else if let Some(i) = move_down {
                            chain.swap(i, i + 1);
                            chain_modified = true;
                        } else if let Some(i) = remove_idx {
                            chain.remove(i);
                            chain_modified = true;
                        }
                    }

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        // 1. Set Primary Font picker
                        let mut primary_pick: Option<String> = None;
                        egui::ComboBox::from_id_salt("set_primary_font_cb")
                            .selected_text(text::PRIMARY_FONT.get())
                            .width(155.0)
                            .show_ui(ui, |ui| {
                                primary_pick = self.render_font_picker_popup(ui);
                            });
                        if let Some(f) = primary_pick {
                            chain.retain(|existing| !existing.eq_ignore_ascii_case(&f));
                            chain.insert(0, f);
                            chain_modified = true;
                        }

                        // 2. Append Fallback Font picker
                        let mut fallback_pick: Option<String> = None;
                        egui::ComboBox::from_id_salt("append_fallback_font_cb")
                            .selected_text(text::ADD_FALLBACK.get())
                            .width(155.0)
                            .show_ui(ui, |ui| {
                                fallback_pick = self.render_font_picker_popup(ui);
                            });
                        if let Some(f) = fallback_pick {
                            if !chain
                                .iter()
                                .any(|existing| existing.eq_ignore_ascii_case(&f))
                            {
                                chain.push(f);
                                chain_modified = true;
                            }
                        }

                        // 3. OS-aware Font Templates
                        egui::ComboBox::from_id_salt("font_preset_cb")
                            .selected_text(text::FONT_PRESETS.get())
                            .width(155.0)
                            .show_ui(ui, |ui| {
                                #[cfg(target_os = "linux")]
                                let presets = [
                                    (
                                        text::NOTO_LINUX_TC.get(),
                                        "NotoSansMNerdFontMono, Noto Sans CJK TC, DejaVu Sans Mono",
                                    ),
                                    (
                                        text::NOTO_LINUX_SC.get(),
                                        "NotoSansMNerdFontMono, Noto Sans CJK SC, DejaVu Sans Mono",
                                    ),
                                    (
                                        text::JETBRAINS_LINUX.get(),
                                        text::JETBRAINS_LINUX_FONTS.get(),
                                    ),
                                    (text::FIRA_LINUX.get(), text::FIRA_LINUX_FONTS.get()),
                                    (text::UBUNTU_LINUX.get(), text::UBUNTU_LINUX_FONTS.get()),
                                ];
                                #[cfg(target_os = "macos")]
                                let presets = [
                                    (
                                        text::NOTO_MAC_TC.get(),
                                        "NotoSansMNerdFontMono, NotoSansTC, Menlo",
                                    ),
                                    (
                                        text::NOTO_MAC_SC.get(),
                                        "NotoSansMNerdFontMono, PingFang SC, Menlo",
                                    ),
                                    ("JetBrainsMono Nerd Font", text::JETBRAINS_MAC_FONTS.get()),
                                    ("FiraCode Nerd Font", text::FIRA_MAC_FONTS.get()),
                                    (text::SF_MONO.get(), text::SF_MONO_FONTS.get()),
                                    (text::MENLO.get(), text::MENLO_FONTS.get()),
                                ];
                                #[cfg(target_os = "windows")]
                                let presets = [
                                    (
                                        text::CASCADIA_TC.get(),
                                        "Cascadia Mono, Microsoft JhengHei UI, Consolas",
                                    ),
                                    (
                                        text::CASCADIA_SC.get(),
                                        "Cascadia Mono, Microsoft YaHei UI, Consolas",
                                    ),
                                    ("JetBrainsMono Nerd Font", text::JETBRAINS_WIN_FONTS.get()),
                                    (text::CONSOLAS.get(), text::CONSOLAS_FONTS.get()),
                                ];

                                for (label, value) in presets {
                                    if ui.selectable_label(false, label).clicked() {
                                        self.form.font_family = value.to_string();
                                        self.form.font_family_input = value.to_string();
                                    }
                                }
                            });

                        if ui
                            .button(if self.show_manual_font_input {
                                text::HIDE_MANUAL.get()
                            } else {
                                text::MANUAL_EDIT.get()
                            })
                            .clicked()
                        {
                            self.show_manual_font_input = !self.show_manual_font_input;
                            if self.show_manual_font_input {
                                self.form.font_family_input = self.form.font_family.clone();
                            }
                        }

                        if !self.form.font_family.is_empty()
                            && ui
                                .button(text::CLEAR.get())
                                .on_hover_text(text::CLEAR_FONTS_HINT.get())
                                .clicked()
                        {
                            chain.clear();
                            chain_modified = true;
                        }
                    });

                    if chain_modified {
                        self.form.font_family = chain.join(", ");
                        self.form.font_family_input = self.form.font_family.clone();
                    }

                    if self.show_manual_font_input {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.form.font_family_input)
                                    .desired_width(ui.available_width() - 68.0)
                                    .hint_text(text::FONT_LIST_HINT.get())
                                    .font(egui::TextStyle::Monospace),
                            );
                            let enter_pressed =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if ui.button(text::APPLY.get()).clicked() || enter_pressed {
                                self.form.font_family =
                                    self.form.font_family_input.trim().to_string();
                            }
                        });
                    }
                },
            );

            b.row(
                text::FONT_SIZE.get(),
                Some(text::FONT_SIZE_HINT.get()),
                |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.form.font_size, 9.0..=36.0)
                            .suffix(" pt")
                            .step_by(0.5),
                    );
                },
            );

            b.row(
                text::LINE_HEIGHT.get(),
                Some(text::LINE_HEIGHT_HINT.get()),
                |ui| {
                    ui.add(egui::Slider::new(&mut self.form.line_height, 1.0..=2.0).step_by(0.05));
                },
            );
        });

        render_inset_card(ui, text::WINDOW_LAYOUT.get(), |b| {
            b.row(
                text::TERMINAL_SIZE.get(),
                Some(text::TERMINAL_SIZE_HINT.get()),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.form.columns)
                                .range(40..=400)
                                .prefix(text::COLUMNS.get()),
                        );
                        ui.label("×");
                        ui.add(
                            egui::DragValue::new(&mut self.form.rows)
                                .range(10..=200)
                                .prefix(text::ROWS.get()),
                        );
                    });
                },
            );

            b.row(text::PADDING.get(), Some(text::PADDING_HINT.get()), |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Slider::new(&mut self.form.padding_x, 0.0..=40.0)
                            .suffix(" px")
                            .prefix(text::PADDING_X.get()),
                    );
                    ui.add_space(6.0);
                    ui.add(
                        egui::Slider::new(&mut self.form.padding_y, 0.0..=40.0)
                            .suffix(" px")
                            .prefix(text::PADDING_Y.get()),
                    );
                });
            });

            b.row(text::OPACITY.get(), Some(text::OPACITY_HINT.get()), |ui| {
                ui.add(egui::Slider::new(&mut self.form.opacity, 0.1..=1.0).step_by(0.05));
            });

            b.row(
                text::DECORATIONS.get(),
                Some(text::DECORATIONS_HINT.get()),
                |ui| {
                    let mut cur = self.form.decorations.as_str();
                    let opts = [
                        ("full", text::FULL.get()),
                        ("transparent", text::TRANSPARENT.get()),
                        ("none", text::BORDERLESS.get()),
                    ];
                    if render_macos_segmented_control(ui, &mut cur, &opts) {
                        self.form.decorations = cur.to_string();
                    }
                },
            );

            b.row(
                text::STARTUP_MODE.get(),
                Some(text::STARTUP_HINT.get()),
                |ui| {
                    let mut cur = self.form.startup_mode.as_str();
                    let opts = [
                        ("normal", text::NORMAL.get()),
                        ("maximized", text::MAXIMIZED.get()),
                        ("fullscreen", text::FULLSCREEN.get()),
                    ];
                    if render_macos_segmented_control(ui, &mut cur, &opts) {
                        self.form.startup_mode = cur.to_string();
                    }
                },
            );

            b.row(text::TAB_BAR.get(), Some(text::TAB_BAR_HINT.get()), |ui| {
                let mut cur = self.form.tab_bar_style.as_str();
                let opts = [
                    ("always", text::ALWAYS.get()),
                    ("auto", text::AUTO_HIDE.get()),
                    ("never", text::NEVER.get()),
                ];
                if render_macos_segmented_control(ui, &mut cur, &opts) {
                    self.form.tab_bar_style = cur.to_string();
                }
            });

            let s = crate::i18n::tr();
            b.row(
                s.pref_language_label,
                Some(s.pref_language_subtitle),
                |ui| {
                    let opts = [
                        ("auto", s.pref_language_auto),
                        ("zh-TW", s.pref_language_zh_tw),
                        ("zh-CN", s.pref_language_zh_cn),
                        ("en", s.pref_language_en),
                        ("ja", s.pref_language_ja),
                        ("ko", s.pref_language_ko),
                        ("es", s.pref_language_es),
                        ("fr", s.pref_language_fr),
                        ("de", s.pref_language_de),
                    ];
                    let active_code = if self.form.language.trim().is_empty()
                        || self.form.language.trim().eq_ignore_ascii_case("auto")
                    {
                        "auto"
                    } else {
                        crate::i18n::Locale::from_tag(&self.form.language)
                            .map(|loc| loc.code())
                            .unwrap_or("auto")
                    };
                    let current_label = opts
                        .iter()
                        .find(|(code, _)| *code == active_code)
                        .map(|(_, label)| *label)
                        .unwrap_or(s.pref_language_auto);
                    egui::ComboBox::from_id_salt("pref_window_language_cb")
                        .selected_text(current_label)
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for (code, label) in opts {
                                if ui.selectable_label(active_code == code, label).clicked() {
                                    self.form.language = code.to_string();
                                }
                            }
                        });
                },
            );

            b.row(
                text::AUTO_UPDATES.get(),
                Some(text::AUTO_UPDATES_HINT.get()),
                |ui| {
                    render_macos_toggle_switch(ui, &mut self.form.auto_check_updates);
                },
            );
        });
    }

    // 2. Colors Tab View
    fn render_colors_view(&mut self, ui: &mut Ui) {
        self.render_terminal_live_preview(ui);

        render_inset_card(ui, text::PRESET_THEMES.get(), |b| {
            b.block(
                text::THEME_GALLERY.get(),
                Some(text::GALLERY_HINT.get()),
                |ui| {
                    let themes = [
                        ("pure-black", text::PURE_BLACK.get()),
                        ("catppuccin-mocha", "Catppuccin Mocha ☕"),
                        ("tokyo-night", "Tokyo Night 🌃"),
                        ("dracula", "Dracula 🧛"),
                        ("solarized-dark", "Solarized Dark ☀️"),
                        ("nord", "Nord ❄️"),
                    ];

                    let old_theme = self.form.theme.clone();
                    let avail_w = ui.available_width();
                    let cols = 3usize;
                    let spacing_x = 12.0;
                    let card_w =
                        ((avail_w - spacing_x * (cols as f32 - 1.0)) / cols as f32).max(150.0);

                    egui::Grid::new("theme_swatch_grid")
                        .num_columns(cols)
                        .spacing(egui::vec2(spacing_x, 10.0))
                        .show(ui, |ui| {
                            for (idx, (id, label)) in themes.iter().enumerate() {
                                ui.push_id(id, |ui| {
                                    let is_selected = self.form.theme == *id;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(card_w, 60.0),
                                        Sense::click(),
                                    );
                                    let hover = resp.hovered();
                                    let preset = crate::config::Theme::get(id);
                                    let theme_bg = rgba_to_color32(preset.background);
                                    let theme_fg = rgba_to_color32(preset.foreground);

                                    let stroke = if is_selected {
                                        Stroke::new(2.0_f32, Color32::from_rgb(10, 132, 255))
                                    } else if hover {
                                        Stroke::new(1.2_f32, Color32::from_rgb(110, 120, 155))
                                    } else {
                                        Stroke::new(1.0_f32, Color32::from_rgb(52, 56, 74))
                                    };

                                    ui.painter().rect(
                                        rect,
                                        CornerRadius::same(8),
                                        theme_bg,
                                        stroke,
                                        egui::StrokeKind::Outside,
                                    );

                                    ui.painter().text(
                                        rect.left_top() + egui::vec2(10.0, 8.0),
                                        egui::Align2::LEFT_TOP,
                                        label,
                                        egui::FontId::proportional(12.0),
                                        theme_fg,
                                    );

                                    if is_selected {
                                        ui.painter().text(
                                            rect.right_top() + egui::vec2(-10.0, 8.0),
                                            egui::Align2::RIGHT_TOP,
                                            "✓",
                                            egui::FontId::proportional(13.0),
                                            Color32::from_rgb(10, 132, 255),
                                        );
                                    }

                                    let dot_colors = [
                                        preset.palette[1],
                                        preset.palette[2],
                                        preset.palette[3],
                                        preset.palette[4],
                                        preset.palette[5],
                                        preset.palette[6],
                                    ];
                                    let start_x = rect.left() + 14.0;
                                    let dot_y = rect.bottom() - 13.0;
                                    for (i, c_rgba) in dot_colors.iter().enumerate() {
                                        let c32 = rgba_to_color32(*c_rgba);
                                        let dot_x = start_x + (i as f32 * 16.0);
                                        ui.painter().circle_filled(
                                            egui::pos2(dot_x, dot_y),
                                            4.8,
                                            c32,
                                        );
                                        ui.painter().circle_stroke(
                                            egui::pos2(dot_x, dot_y),
                                            4.8,
                                            Stroke::new(0.7_f32, Color32::from_white_alpha(80)),
                                        );
                                    }

                                    if resp.clicked() {
                                        self.form.theme = id.to_string();
                                    }
                                });

                                if (idx + 1) % cols == 0 {
                                    ui.end_row();
                                }
                            }
                        });

                    if old_theme != self.form.theme {
                        self.form.fg_override.clear();
                        self.form.bg_override.clear();
                        self.form.cursor_override.clear();
                        self.form.selection_override.clear();
                        for slot in &mut self.form.palette_overrides {
                            slot.clear();
                        }
                    }
                },
            );
        });

        let preset = crate::config::Theme::get(&self.form.theme);
        render_inset_card(ui, text::COLOR_OVERRIDES.get(), |b| {
            b.row(
                text::BACKGROUND.get(),
                Some(text::BACKGROUND_HINT.get()),
                |ui| {
                    render_color_row_with_presets(
                        ui,
                        rgba_to_color32(preset.background),
                        &mut self.form.bg_override,
                        &[
                            (
                                "#000000",
                                Color32::from_rgb(0, 0, 0),
                                text::OLED_BLACK.get(),
                            ),
                            (
                                "#0a0a0e",
                                Color32::from_rgb(10, 10, 14),
                                text::INK_BLACK.get(),
                            ),
                            (
                                "#18181f",
                                Color32::from_rgb(24, 24, 31),
                                text::MIDNIGHT.get(),
                            ),
                        ],
                    );
                },
            );
            b.row(
                text::FOREGROUND.get(),
                Some(text::FOREGROUND_HINT.get()),
                |ui| {
                    render_color_row_with_presets(
                        ui,
                        rgba_to_color32(preset.foreground),
                        &mut self.form.fg_override,
                        &[
                            (
                                "#f5f5f7",
                                Color32::from_rgb(245, 245, 247),
                                text::BRIGHT_WHITE.get(),
                            ),
                            (
                                "#30d158",
                                Color32::from_rgb(48, 209, 88),
                                text::MATRIX_GREEN.get(),
                            ),
                            (
                                "#ff9f0a",
                                Color32::from_rgb(255, 159, 10),
                                text::AMBER.get(),
                            ),
                        ],
                    );
                },
            );
            b.row(
                text::CURSOR_COLOR.get(),
                Some(text::CURSOR_COLOR_HINT.get()),
                |ui| {
                    render_color_row_with_presets(
                        ui,
                        rgba_to_color32(preset.cursor),
                        &mut self.form.cursor_override,
                        &[
                            (
                                "#0a84ff",
                                Color32::from_rgb(10, 132, 255),
                                text::MAC_BLUE.get(),
                            ),
                            ("#30d158", Color32::from_rgb(48, 209, 88), text::GREEN.get()),
                            ("#ff453a", Color32::from_rgb(255, 69, 58), text::RED.get()),
                        ],
                    );
                },
            );
            b.row(
                text::SELECTION_BG.get(),
                Some(text::SELECTION_HINT.get()),
                |ui| {
                    render_color_row_with_presets(
                        ui,
                        rgba_to_color32(preset.selection),
                        &mut self.form.selection_override,
                        &[
                            (
                                "#2a4b7c",
                                Color32::from_rgb(42, 75, 124),
                                text::CLASSIC_BLUE.get(),
                            ),
                            (
                                "#383844",
                                Color32::from_rgb(56, 56, 68),
                                text::SOFT_GRAY.get(),
                            ),
                        ],
                    );
                },
            );
        });

        render_inset_card(ui, text::ANSI_PALETTE.get(), |b| {
            b.block(
                text::ANSI_OVERRIDE.get(),
                Some(text::ANSI_HINT.get()),
                |ui| {
                    ui.horizontal(|ui| {
                        let btn_label = if self.show_ansi_palette {
                            text::HIDE_ANSI.get()
                        } else {
                            text::SHOW_ANSI.get()
                        };
                        if ui.button(btn_label).clicked() {
                            self.show_ansi_palette = !self.show_ansi_palette;
                        }

                        let any_override = self
                            .form
                            .palette_overrides
                            .iter()
                            .any(|s| !s.trim().is_empty());
                        if any_override
                            && ui
                                .button(text::RESET_PALETTE.get())
                                .on_hover_text(text::RESET_PALETTE_HINT.get())
                                .clicked()
                        {
                            for slot in &mut self.form.palette_overrides {
                                slot.clear();
                            }
                        }
                    });

                    if self.show_ansi_palette {
                        ui.add_space(8.0);
                        let color_names = [
                            text::ANSI_BLACK.get(),
                            text::ANSI_RED.get(),
                            text::ANSI_GREEN.get(),
                            text::ANSI_YELLOW.get(),
                            text::ANSI_BLUE.get(),
                            text::ANSI_MAGENTA.get(),
                            text::ANSI_CYAN.get(),
                            text::ANSI_WHITE.get(),
                            text::ANSI_BRIGHT_BLACK.get(),
                            text::ANSI_BRIGHT_RED.get(),
                            text::ANSI_BRIGHT_GREEN.get(),
                            text::ANSI_BRIGHT_YELLOW.get(),
                            text::ANSI_BRIGHT_BLUE.get(),
                            text::ANSI_BRIGHT_MAGENTA.get(),
                            text::ANSI_BRIGHT_CYAN.get(),
                            text::ANSI_BRIGHT_WHITE.get(),
                        ];

                        egui::Grid::new("ansi_16_palette_grid")
                            .num_columns(2)
                            .spacing(egui::vec2(20.0, 8.0))
                            .show(ui, |ui| {
                                for (idx, color_name) in color_names.iter().enumerate() {
                                    ui.push_id(idx, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("{:<16}", color_name))
                                                    .size(11.5)
                                                    .monospace()
                                                    .color(Color32::from_rgb(200, 206, 222)),
                                            );
                                            let fallback = rgba_to_color32(preset.palette[idx]);
                                            let mut cur =
                                                parse_hex_color(&self.form.palette_overrides[idx])
                                                    .unwrap_or(fallback);
                                            if ui.color_edit_button_srgba(&mut cur).changed() {
                                                self.form.palette_overrides[idx] = format!(
                                                    "#{:02x}{:02x}{:02x}",
                                                    cur.r(),
                                                    cur.g(),
                                                    cur.b()
                                                );
                                            }
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.form.palette_overrides[idx],
                                                )
                                                .hint_text(format!(
                                                    "#{:02x}{:02x}{:02x}",
                                                    fallback.r(),
                                                    fallback.g(),
                                                    fallback.b()
                                                ))
                                                .desired_width(74.0)
                                                .font(egui::TextStyle::Monospace),
                                            );
                                            if !self.form.palette_overrides[idx].trim().is_empty()
                                                && ui
                                                    .small_button("✖")
                                                    .on_hover_text(text::RESET_THEME.get())
                                                    .clicked()
                                            {
                                                self.form.palette_overrides[idx].clear();
                                            }
                                        });
                                    });
                                    if idx % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                    }
                },
            );
        });
    }

    // 3. Terminal & Shell Tab View
    fn render_terminal_view(&mut self, ui: &mut Ui) {
        render_inset_card(ui, text::SHELL_ENVIRONMENT.get(), |b| {
            b.row(
                text::TERM_VARIABLE.get(),
                Some(text::TERM_HINT.get()),
                |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.form.term).desired_width(150.0));
                },
            );

            let presets = skterm_core::available_shell_presets();
            let current_label =
                if !self.form.custom_shell_enabled || self.form.shell_program.trim().is_empty() {
                    #[cfg(not(target_os = "windows"))]
                    {
                        let env_shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
                        format!("{} ({})", text::DEFAULT_SHELL_UNIX.get(), env_shell)
                    }
                    #[cfg(target_os = "windows")]
                    {
                        text::DEFAULT_SHELL_WINDOWS.get().to_string()
                    }
                } else {
                    let prog_lower = self.form.shell_program.to_lowercase();
                    if let Some(p) = presets.iter().find(|p| {
                        prog_lower == p.program.to_lowercase()
                            || prog_lower == p.id
                            || prog_lower.ends_with(&format!("{}.exe", p.id))
                            || prog_lower.ends_with(&format!("\\{}", p.id))
                    }) {
                        p.name.clone()
                    } else {
                        format!("{} ({})", text::CUSTOM.get(), self.form.shell_program)
                    }
                };

            #[cfg(target_os = "windows")]
            let shell_subtitle = text::SHELL_HINT_WINDOWS.get();
            #[cfg(not(target_os = "windows"))]
            let shell_subtitle = text::SHELL_HINT_UNIX.get();

            b.row(text::DEFAULT_SHELL.get(), Some(shell_subtitle), |ui| {
                egui::ComboBox::from_id_salt("pref_window_shell_preset")
                    .selected_text(&current_label)
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                !self.form.custom_shell_enabled,
                                text::USE_SYSTEM_SHELL.get(),
                            )
                            .clicked()
                        {
                            self.form.custom_shell_enabled = false;
                            self.form.shell_program.clear();
                            self.form.shell_args.clear();
                        }
                        for p in &presets {
                            let is_sel = self.form.custom_shell_enabled
                                && (self.form.shell_program.eq_ignore_ascii_case(&p.program)
                                    || self.form.shell_program.eq_ignore_ascii_case(&p.id)
                                    || self
                                        .form
                                        .shell_program
                                        .to_lowercase()
                                        .ends_with(&format!("{}.exe", p.id)));
                            let label_text = if p.is_available {
                                p.name.clone()
                            } else {
                                format!("{} ({})", p.name, text::NOT_INSTALLED.get())
                            };
                            if ui.selectable_label(is_sel, label_text).clicked() {
                                self.form.custom_shell_enabled = true;
                                self.form.shell_program = p.program.clone();
                                self.form.shell_args = p.args.join(" ");
                            }
                        }
                        let is_custom = self.form.custom_shell_enabled
                            && !presets.iter().any(|p| {
                                self.form.shell_program.eq_ignore_ascii_case(&p.program)
                                    || self.form.shell_program.eq_ignore_ascii_case(&p.id)
                                    || self
                                        .form
                                        .shell_program
                                        .to_lowercase()
                                        .ends_with(&format!("{}.exe", p.id))
                            });
                        if ui
                            .selectable_label(is_custom, text::CUSTOM_SHELL.get())
                            .clicked()
                        {
                            self.form.custom_shell_enabled = true;
                        }
                    });
            });

            b.row(
                text::QUICK_SHELL.get(),
                Some(text::QUICK_SHELL_HINT.get()),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let is_sys_default = !self.form.custom_shell_enabled
                            || self.form.shell_program.trim().is_empty();
                        if ui
                            .selectable_label(is_sys_default, text::SYSTEM_SHELL.get())
                            .clicked()
                        {
                            self.form.custom_shell_enabled = false;
                            self.form.shell_program.clear();
                            self.form.shell_args.clear();
                        }
                        for p in presets.iter().filter(|p| p.is_available) {
                            let is_active = self.form.custom_shell_enabled
                                && self.form.shell_program.eq_ignore_ascii_case(&p.program);
                            let short_label = match p.id.as_str() {
                                "bash" => "🐚 Bash".to_string(),
                                "zsh" => "⚡ Zsh".to_string(),
                                "fish" => "🐟 Fish".to_string(),
                                "sh" => "📟 POSIX sh".to_string(),
                                "pwsh" => "🚀 PowerShell 7".to_string(),
                                "powershell" => "⚡ Win PowerShell".to_string(),
                                "cmd" => "💻 CMD".to_string(),
                                _ => p.name.clone(),
                            };
                            if ui
                                .selectable_label(is_active, short_label)
                                .on_hover_text(&p.program)
                                .clicked()
                            {
                                self.form.custom_shell_enabled = true;
                                self.form.shell_program = p.program.clone();
                                self.form.shell_args = p.args.join(" ");
                            }
                        }
                    });
                },
            );

            b.row(
                text::CUSTOM_PROGRAM.get(),
                Some(text::CUSTOM_PROGRAM_HINT.get()),
                |ui| {
                    render_macos_toggle_switch(ui, &mut self.form.custom_shell_enabled);
                },
            );

            if self.form.custom_shell_enabled {
                #[cfg(target_os = "windows")]
                let (prog_hint, args_hint) = ("pwsh.exe / powershell.exe / cmd.exe", "-NoLogo");
                #[cfg(not(target_os = "windows"))]
                let (prog_hint, args_hint) = (text::SHELL_PATH_HINT.get(), "-l");

                b.row(text::PROGRAM.get(), None, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.form.shell_program)
                            .hint_text(prog_hint)
                            .desired_width(240.0)
                            .font(egui::TextStyle::Monospace),
                    );
                });

                b.row(text::ARGUMENTS.get(), None, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.form.shell_args)
                            .hint_text(args_hint)
                            .desired_width(240.0)
                            .font(egui::TextStyle::Monospace),
                    );
                });
            }

            b.row(
                text::WORKING_DIRECTORY.get(),
                Some(text::WORKING_DIRECTORY_HINT.get()),
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.form.working_directory)
                            .hint_text(text::HOME_DIRECTORY.get())
                            .desired_width(240.0),
                    );
                },
            );
        });

        render_inset_card(ui, text::BUFFER_INTERACTION.get(), |b| {
            b.row(
                text::RIGHT_CLICK_ACTION.get(),
                Some(text::RIGHT_CLICK_HINT.get()),
                |ui| {
                    let mut cur = self.form.right_click_action.as_str();
                    let opts = [
                        ("menu", text::CONTEXT_MENU.get()),
                        ("paste", text::PASTE_CLIPBOARD.get()),
                    ];
                    if render_macos_segmented_control(ui, &mut cur, &opts) {
                        self.form.right_click_action = cur.to_string();
                    }
                },
            );

            b.row(text::OSC52.get(), Some(text::OSC52_HINT.get()), |ui| {
                let mut cur = self.form.osc52.as_str();
                let opts = [
                    ("write-only", text::WRITE_ONLY.get()),
                    ("read-write", text::READ_WRITE.get()),
                    ("disabled", text::DISABLED.get()),
                ];
                if render_macos_segmented_control(ui, &mut cur, &opts) {
                    self.form.osc52 = cur.to_string();
                }
            });

            b.row(
                text::SHELL_INTEGRATION.get(),
                Some(text::SHELL_INTEGRATION_HINT.get()),
                |ui| {
                    render_macos_toggle_switch(ui, &mut self.form.shell_integration);
                },
            );

            b.row(
                text::PROMPT_MARKS.get(),
                Some(text::PROMPT_MARKS_HINT.get()),
                |ui| {
                    render_macos_toggle_switch(ui, &mut self.form.semantic_prompt_marks);
                },
            );

            b.row(
                text::SCROLLBACK.get(),
                Some(text::SCROLLBACK_HINT.get()),
                |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.form.scrollback_lines, 1000..=50000)
                            .step_by(1000.0)
                            .suffix(text::LINES.get()),
                    );
                },
            );

            b.row(
                text::OPTION_AS_META.get(),
                Some(text::META_HINT.get()),
                |ui| {
                    let mut cur = self.form.option_as_alt.as_str();
                    let opts = [
                        ("both", text::BOTH_META.get()),
                        ("only_left", text::LEFT_ONLY.get()),
                        ("only_right", text::RIGHT_ONLY.get()),
                        ("none", text::NO_META.get()),
                    ];
                    if render_macos_segmented_control(ui, &mut cur, &opts) {
                        self.form.option_as_alt = cur.to_string();
                    }
                },
            );

            b.row(
                text::TERMINAL_BELL.get(),
                Some(text::BELL_HINT.get()),
                |ui| {
                    let mut cur = self.form.bell.as_str();
                    let opts = [
                        ("visual", text::VISUAL.get()),
                        ("sound", text::SOUND.get()),
                        ("none", text::MUTED.get()),
                    ];
                    if render_macos_segmented_control(ui, &mut cur, &opts) {
                        self.form.bell = cur.to_string();
                    }
                },
            );
        });
    }

    // 4. Cursor Tab View
    fn render_cursor_view(&mut self, ui: &mut Ui) {
        self.render_terminal_live_preview(ui);

        render_inset_card(ui, text::CURSOR_STYLE.get(), |b| {
            b.row(
                text::CURSOR_SHAPE.get(),
                Some(text::CURSOR_HINT.get()),
                |ui| {
                    let mut cur = self.form.cursor_shape.as_str();
                    let opts = [
                        ("block", text::BLOCK.get()),
                        ("beam", text::BEAM.get()),
                        ("underline", text::UNDERLINE.get()),
                    ];
                    if render_macos_segmented_control(ui, &mut cur, &opts) {
                        self.form.cursor_shape = cur.to_string();
                    }
                },
            );

            b.row(
                text::CURSOR_BLINK.get(),
                Some(text::BLINK_HINT.get()),
                |ui| {
                    render_macos_toggle_switch(ui, &mut self.form.cursor_blink);
                },
            );

            if self.form.cursor_blink {
                b.row(
                    text::BLINK_INTERVAL.get(),
                    Some(text::BLINK_INTERVAL_HINT.get()),
                    |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.form.blink_interval_ms, 200..=1000)
                                .step_by(50.0)
                                .suffix(" ms"),
                        );
                    },
                );
            }
        });
    }

    // 5. Keybindings Tab View
    fn render_keybindings_view(&mut self, ui: &mut Ui) {
        // Filter & Platform Selector Bar
        Frame::new()
            .fill(Color32::from_rgb(34, 36, 48))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 55, 72)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.keybinding_filter)
                            .hint_text(text::SHORTCUT_SEARCH.get())
                            .desired_width(280.0),
                    );
                    if !self.keybinding_filter.is_empty() && ui.small_button("✖").clicked() {
                        self.keybinding_filter.clear();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let opts = [
                            (0u8, text::CURRENT_OS.get()),
                            (3u8, text::BOTH_PLATFORMS.get()),
                            (1u8, "macOS"),
                            (2u8, "Linux / Win"),
                        ];
                        render_macos_segmented_control(ui, &mut self.keybinding_os_mode, &opts);
                    });
                });
            });

        ui.add_space(12.0);

        type ShortcutGroup<'a> = (
            &'a str,
            &'a [(&'a str, Option<&'a str>, &'a [&'a str], &'a [&'a str])],
        );

        let groups: &[ShortcutGroup] = &[
            (
                text::WINDOWS_TABS.get(),
                &[
                    (
                        text::PREFERENCES.get(),
                        Some(text::PREFERENCES_HINT.get()),
                        &["⌘", ","],
                        &["Ctrl", ","],
                    ),
                    (
                        text::NEW_WINDOW.get(),
                        None,
                        &["⌘", "N"],
                        &["Ctrl", "Shift", "N"],
                    ),
                    (
                        text::NEW_TAB.get(),
                        Some(text::NEW_TAB_HINT.get()),
                        &["⌘", "T"],
                        &["Ctrl", "Shift", "T"],
                    ),
                    (
                        text::CLOSE_ACTIVE.get(),
                        None,
                        &["⌘", "W"],
                        &["Ctrl", "Shift", "W"],
                    ),
                    (
                        text::CYCLE_TABS.get(),
                        None,
                        &["⌘", "⇧", "] / ["],
                        &["Ctrl", "Tab / Shift+Tab"],
                    ),
                    (
                        text::SELECT_TAB.get(),
                        None,
                        &["⌘", "1 ~ 9"],
                        &["Ctrl", "1 ~ 9"],
                    ),
                ],
            ),
            (
                text::SPLIT_NAVIGATION.get(),
                &[
                    (
                        text::SPLIT_VERTICAL.get(),
                        None,
                        &["⌘", "D"],
                        &["Ctrl", "Shift", "D"],
                    ),
                    (
                        text::SPLIT_HORIZONTAL.get(),
                        None,
                        &["⌘", "⇧", "D"],
                        &["Ctrl", "Shift", "H"],
                    ),
                    (
                        text::FOCUS_PANE.get(),
                        Some(text::FOCUS_PANE_HINT.get()),
                        &["⌘", "[ / ]"],
                        &["Alt", "[ / ]"],
                    ),
                    (
                        text::TOGGLE_ZOOM.get(),
                        None,
                        &["⌘", "⇧", "Z"],
                        &["Ctrl", "Shift", "Z"],
                    ),
                    (
                        text::RESIZE_PANE.get(),
                        None,
                        &["⌘", "⌃", text::ARROW_KEYS.get()],
                        &["Ctrl", "Shift", text::ARROW_KEYS.get()],
                    ),
                ],
            ),
            (
                text::EDIT_SEARCH_AI.get(),
                &[
                    (
                        text::COPY_SELECTION.get(),
                        None,
                        &["⌘", "C"],
                        &["Ctrl", "Shift", "C"],
                    ),
                    (
                        text::PASTE_ACTION.get(),
                        None,
                        &["⌘", "V"],
                        &["Ctrl", "Shift", "V"],
                    ),
                    (
                        text::FIND_TERMINAL.get(),
                        None,
                        &["⌘", "F"],
                        &["Ctrl", "Shift", "F"],
                    ),
                    (
                        text::TOGGLE_SIDEBAR.get(),
                        Some(text::TOGGLE_SIDEBAR_HINT.get()),
                        &["⌘", "⇧", "A"],
                        &["Ctrl", "Shift", "A"],
                    ),
                    (
                        text::CLEAR_SCREEN.get(),
                        None,
                        &["⌘", "K"],
                        &["Ctrl", "Shift", "K"],
                    ),
                    (
                        text::QUICK_PASTE.get(),
                        Some(text::QUICK_PASTE_HINT.get()),
                        &[text::RIGHT_CLICK.get()],
                        &[text::RIGHT_CLICK.get(), text::SHIFT_RIGHT_CLICK.get()],
                    ),
                ],
            ),
            (
                text::ZOOM_SCROLL_SIGNALS.get(),
                &[
                    (text::ZOOM_IN.get(), None, &["⌘", "="], &["Ctrl", "="]),
                    (text::ZOOM_OUT.get(), None, &["⌘", "-"], &["Ctrl", "-"]),
                    (text::RESET_ZOOM.get(), None, &["⌘", "0"], &["Ctrl", "0"]),
                    (
                        text::SCROLL_PAGES.get(),
                        None,
                        &["⇧", "PageUp / PageDown"],
                        &["Shift", "PageUp / PageDown"],
                    ),
                    (text::INTERRUPT.get(), None, &["⌃", "C"], &["Ctrl", "C"]),
                    (text::EOF.get(), None, &["⌃", "D"], &["Ctrl", "D"]),
                ],
            ),
        ];

        let needle = self.keybinding_filter.trim().to_lowercase();
        let show_mac = match self.keybinding_os_mode {
            0 => cfg!(target_os = "macos"),
            1 => true,
            2 => false,
            _ => true,
        };
        let show_linux_win = match self.keybinding_os_mode {
            0 => !cfg!(target_os = "macos"),
            1 => false,
            2 => true,
            _ => true,
        };

        for (group_title, items) in groups {
            let filtered: Vec<_> = items
                .iter()
                .filter(|(desc, sub, mac_k, win_k)| {
                    if needle.is_empty() {
                        return true;
                    }
                    desc.to_lowercase().contains(&needle)
                        || sub
                            .map(|s| s.to_lowercase().contains(&needle))
                            .unwrap_or(false)
                        || mac_k.iter().any(|k| k.to_lowercase().contains(&needle))
                        || win_k.iter().any(|k| k.to_lowercase().contains(&needle))
                })
                .collect();

            if filtered.is_empty() {
                continue;
            }

            render_inset_card(ui, group_title, |b| {
                for (desc, sub, mac_keys, win_keys) in filtered {
                    b.row(desc, *sub, |ui| {
                        ui.horizontal(|ui| {
                            if show_mac {
                                if show_linux_win {
                                    ui.label(
                                        RichText::new("macOS:")
                                            .color(Color32::from_rgb(135, 142, 160))
                                            .size(11.0),
                                    );
                                }
                                for k in *mac_keys {
                                    render_macos_keyboard_badge(ui, k);
                                }
                            }
                            if show_mac && show_linux_win {
                                ui.add_space(8.0);
                            }
                            if show_linux_win {
                                if show_mac {
                                    ui.label(
                                        RichText::new("Linux/Win:")
                                            .color(Color32::from_rgb(110, 115, 130))
                                            .size(10.5),
                                    );
                                }
                                for k in *win_keys {
                                    render_macos_keyboard_badge(ui, k);
                                }
                            }
                        });
                    });
                }
            });
        }
    }
}

fn parse_hex_color(hex: &str) -> Option<Color32> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_wgpu_render_produces_visible_ui_after_initial_occlusion() {
        let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })) else {
            eprintln!("Skipping preferences GPU check: no adapter");
            return;
        };
        let Ok((device, queue)) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))
        else {
            eprintln!("Skipping preferences GPU check: device not available");
            return;
        };

        let egui_ctx = Context::default();
        crate::egui_fonts::setup_egui_cjk_fonts(&egui_ctx);
        PreferencesWindow::apply_macos_hig_theme(&egui_ctx);

        let format = wgpu::TextureFormat::Bgra8Unorm;
        let mut egui_renderer =
            egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());

        // Frame 1: surface is `Occluded` BEFORE `run_ui`, so `run_ui` must not run yet.
        // Frame 2: surface becomes visible (`Success`), `run_ui` runs and uploads `Managed(0)`.
        let mut raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(820.0, 600.0),
            )),
            focused: true,
            ..Default::default()
        };
        raw_input
            .viewports
            .entry(egui::viewport::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(2.0);

        let full_output = egui_ctx.run_ui(raw_input, |ui| {
            egui::Panel::left("pref_sidebar")
                .exact_size(195.0)
                .frame(
                    Frame::new()
                        .fill(Color32::from_rgb(22, 23, 30))
                        .inner_margin(Margin::symmetric(14, 18)),
                )
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("skTerm 偏好設定")
                            .size(15.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                });

            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(Color32::from_rgb(28, 29, 38))
                        .inner_margin(Margin::symmetric(26, 22)),
                )
                .show(ui, |ui| {
                    let mut toggle = true;
                    render_inset_card(ui, "外觀與字型", |b| {
                        b.row("自動檢查更新", Some("啟動時檢查新版"), |ui| {
                            render_macos_toggle_switch(ui, &mut toggle);
                        });
                    });
                });
        });

        assert!(
            full_output
                .textures_delta
                .set
                .contains_key(&egui::TextureId::Managed(0)),
            "Expected initial font/UI atlas delta on first visible frame"
        );

        let width = 1640u32;
        let height = 1200u32;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pref_test_target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: full_output.pixels_per_point,
        };
        let clipped = egui_ctx.tessellate(full_output.shapes, screen_descriptor.pixels_per_point);

        let mut textures_delta = full_output.textures_delta;
        for (id, deltas) in textures_delta.set.drain() {
            for delta in &deltas {
                egui_renderer.update_texture(&device, &queue, id, delta);
            }
        }
        egui_renderer.update_buffers(&device, &queue, &mut encoder, &clipped, &screen_descriptor);
        {
            let mut rpass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.0,
                                g: 1.0,
                                b: 0.0,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            egui_renderer.render(&mut rpass, &clipped, &screen_descriptor);
        }
        for id in textures_delta.free.drain() {
            egui_renderer.free_texture(&id);
        }

        let bytes_per_row = (width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (bytes_per_row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().unwrap();
        let mut distinct_colors = std::collections::HashSet::new();
        for y in (0..height as usize).step_by(4) {
            let row =
                &data[y * bytes_per_row as usize..y * bytes_per_row as usize + width as usize * 4];
            for x in (0..width as usize).step_by(4) {
                let off = x * 4;
                distinct_colors.insert([row[off], row[off + 1], row[off + 2]]);
            }
        }
        // Sidebar, central panel, card background, toggle switch green, white text -> many colors
        assert!(
            distinct_colors.len() >= 5,
            "Expected rich rendered Preferences UI colors, got only {:?}",
            distinct_colors
        );
        eprintln!("GPU readback verified: preferences content after occlusion");
    }
}
