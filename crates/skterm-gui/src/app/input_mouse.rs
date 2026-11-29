//! Pointer event handling: selection, splitters, scrollbars, tab bar, and hyperlinks.

use super::agents::is_repeat_click;
use super::events::{DOUBLE_CLICK_INTERVAL, RESIZE_REFLOW_DEBOUNCE, SCROLLBAR_FADE_AFTER};
#[cfg(target_os = "macos")]
use super::macos::get_nswindow;
use super::menu::{
    build_context_menu, build_top_dropdown_menu, hit_test_dropdown_menu, TopMenuAction,
};
use super::session::ScrollbarDragState;
use super::App;
use crate::input::{
    encode_mouse_button, encode_mouse_motion, encode_mouse_wheel_step, resolve_mouse_report_coords,
};
use crate::layout::SplitDirection;
use skterm_core::vt::MouseProtocol;
use skterm_core::{Selection, SelectionMode, PLACEHOLDER_META_TAG};
use skterm_render::{AgentPanelHit, AgentPanelLayout, ScrollbarMetrics, TopRightButtons};
use std::time::Instant;
use tracing::{error, info};
use winit::dpi::PhysicalPosition;
#[cfg(not(target_os = "macos"))]
use winit::dpi::{LogicalPosition, LogicalSize, Position, Size};
use winit::event::{ElementState, MouseButton, MouseScrollDelta};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, WindowId};

/// Extract the explicit OSC 8 hyperlink ID at visible `(row, col)` of `term`,
/// excluding Kitty Unicode placeholder metadata cells (which tag bit 31).
pub(crate) fn osc8_hyperlink_id_at(
    term: &skterm_core::Terminal,
    row: usize,
    col: usize,
) -> Option<u32> {
    let grid = term.grid();
    let cell = grid.active().get_visible_row(row)?.cells.get(col)?;
    let hid = cell.hyperlink_id?;
    if (hid.get() & PLACEHOLDER_META_TAG) != 0 {
        return None;
    }
    grid.get_hyperlink(hid)?;
    Some(hid.get())
}

/// Open a URL using the default system browser in a cross-platform manner.
pub fn open_url_in_browser(url: &str) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        if url.contains('\0') {
            anyhow::bail!("URL contains invalid NUL byte");
        }
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: isize,
                lpOperation: *const u16,
                lpFile: *const u16,
                lpParameters: *const u16,
                lpDirectory: *const u16,
                nShowCmd: i32,
            ) -> isize;
        }
        const SW_SHOWNORMAL: i32 = 1;
        let op: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let target: Vec<u16> = std::ffi::OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let ret = unsafe {
            ShellExecuteW(
                0,
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if ret <= 32 {
            anyhow::bail!("ShellExecuteW failed to open URL (code {})", ret);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
    }
    Ok(())
}

impl App {
    /// Handles `WindowEvent::CursorMoved` for a terminal window.
    pub(crate) fn handle_cursor_moved(
        &mut self,
        window_id: WindowId,
        tab_bar_h: f32,
        position: PhysicalPosition<f64>,
    ) {
        if let Some(session) = self.sessions.get_mut(&window_id) {
            session.mouse_pos = (position.x as f32, position.y as f32);
            let (mx, my) = session.mouse_pos;
            let scale = session.renderer.scale_factor;
            let screen_w = session.renderer.config.width as f32;
            let screen_h = session.renderer.config.height as f32;

            // Update open dropdown / context menu hovered item
            if session.menu_open {
                let menu = if session.menu_is_context {
                    build_context_menu(
                        scale,
                        session.menu_anchor.0,
                        session.menu_anchor.1,
                        screen_w,
                        screen_h,
                        None,
                    )
                    .0
                } else {
                    let menu_w = 240.0 * scale;
                    let menu_x = session.get_dropdown_menu_x(tab_bar_h, menu_w);
                    let (mut m, _) = build_top_dropdown_menu(scale, menu_x, tab_bar_h, None);
                    m.clamp_to_screen(screen_w, screen_h, scale);
                    m
                };
                let hovered = hit_test_dropdown_menu(&menu, scale, mx, my);
                if session.menu_hovered_idx != hovered {
                    session.menu_hovered_idx = hovered;
                    session.request_redraw();
                }
            }

            // Update top-right [AI] and [⚙] button hover state (and floating pill visibility when tab_bar_h == 0)
            let top_btns = session.top_right_buttons(tab_bar_h);
            let in_zone = top_btns.in_hover_zone(mx, my, scale);
            let btns_visible =
                tab_bar_h > 0.0 || in_zone || (session.menu_open && !session.menu_is_context);
            let over_ai = btns_visible && top_btns.hit_ai(mx, my, scale);
            let over_prefs = btns_visible && top_btns.hit_prefs(mx, my, scale);
            if in_zone != session.top_right_hover
                || over_ai != session.ai_btn_hovered
                || over_prefs != session.prefs_btn_hovered
            {
                session.top_right_hover = in_zone;
                session.ai_btn_hovered = over_ai;
                session.prefs_btn_hovered = over_prefs;
                session.request_redraw();
            }

            // 0.4 Handling Scrollbar Dragging
            if let Some(drag) = session.dragging_scrollbar {
                if let Some(tab) = session.workspace.active_tab_mut() {
                    if let Some(term) = tab.root.find_terminal_mut(drag.pane_id) {
                        let active_buf = term.grid_mut().active_mut();
                        let scrollback_len = active_buf.scrollback.len();
                        if scrollback_len > 0 && drag.travel > 0.0 {
                            let target_thumb_y = my - drag.drag_offset_y;
                            let clamped_thumb_y =
                                target_thumb_y.clamp(drag.track_y, drag.track_y + drag.travel);
                            let progress = (clamped_thumb_y - drag.track_y) / drag.travel;
                            let new_offset =
                                ((1.0 - progress) * scrollback_len as f32).round() as usize;
                            active_buf.scroll_offset = new_offset.min(scrollback_len);
                            session.last_scroll_time = Some(Instant::now());
                            session.request_redraw();
                        }
                    }
                }
                session.window.set_cursor(CursorIcon::Default);
                return;
            }

            // 0.5 Handling Agents Panel Resizing Dragging
            if session.dragging_sidebar {
                // The panel is docked right, so its width grows as the
                // pointer moves *away* from the right edge.
                session.workspace.sidebar_width = AgentPanelLayout::width_for_pointer(
                    session.renderer.config.width as f32,
                    mx,
                    scale,
                );
                // Same throttle as the splitter drag below: the panel edge
                // follows the pointer every event, the pane reflow does not.
                // The release arm performs the exact final sync.
                if session.last_drag_reflow.elapsed() >= RESIZE_REFLOW_DEBOUNCE {
                    session.last_drag_reflow = Instant::now();
                    session.sync_all_pane_sizes(tab_bar_h);
                }
                session.request_redraw();
                return;
            }

            // 1. Handling Splitter Dragging
            if let Some((split_id, direction, parent_rect)) = session.dragging_splitter {
                let new_ratio = match direction {
                    SplitDirection::Horizontal => {
                        ((mx - parent_rect.x) / parent_rect.width).clamp(0.05, 0.95)
                    }
                    SplitDirection::Vertical => {
                        ((my - parent_rect.y) / parent_rect.height).clamp(0.05, 0.95)
                    }
                };
                // Cheap: just moves the divider, so the splitter tracks the
                // mouse with no lag.
                session.workspace.set_split_ratio(split_id, new_ratio);
                // Expensive: reflows every pane and signals every child.
                // Throttled; the release arm does the exact final sync.
                if session.last_drag_reflow.elapsed() >= RESIZE_REFLOW_DEBOUNCE {
                    session.last_drag_reflow = Instant::now();
                    session.sync_all_pane_sizes(tab_bar_h);
                }
                session.request_redraw();
                return;
            }

            // 1.5 Handling Mouse Drag Motion Reporting (?1002 ButtonEvent / ?1003 AnyEvent)
            if let Some((pane_id, reported_btn)) = session.mouse_reported_button {
                if let Some((row, col, px_x, px_y)) =
                    session.get_pane_cell_and_pixel_clamped(pane_id, mx, my, tab_bar_h)
                {
                    if let Some(tab) = session.workspace.active_tab_mut() {
                        if let Some(term) = tab.root.find_terminal_mut(pane_id) {
                            let proto = term.state.mouse_protocol;
                            let fmt = term.state.mouse_format;
                            let (report_y, report_x) =
                                resolve_mouse_report_coords(fmt, row, col, px_x, px_y);
                            if session.last_mouse_motion_cell != Some((pane_id, report_x, report_y))
                            {
                                if let Some(bytes) = encode_mouse_motion(
                                    Some(reported_btn),
                                    report_y,
                                    report_x,
                                    self.modifiers,
                                    proto,
                                    fmt,
                                ) {
                                    session.last_mouse_motion_cell =
                                        Some((pane_id, report_x, report_y));
                                    let _ = term.write_to_pty(&bytes);
                                }
                            }
                        }
                    }
                }
                return;
            }

            // 2. Handling Text Selection Dragging
            if session.is_mouse_down {
                if let Some((row, col)) = session.get_active_pane_cell_clamped(mx, my, tab_bar_h) {
                    let anchor = session.selection_anchor.unwrap_or((row, col));
                    if (row, col) != anchor {
                        session.has_dragged_selection = true;
                    }
                    if let Some(tab) = session.workspace.active_tab_mut() {
                        if let Some(term) = tab.active_terminal_mut() {
                            term.grid_mut()
                                .active_mut()
                                .extend_selection_to(anchor, (row, col));
                            session.request_redraw();
                        }
                    }
                }
            } else {
                if over_ai || over_prefs {
                    if session.hovered_hyperlink.take().is_some()
                        | session.hovered_url.take().is_some()
                    {
                        session.request_redraw();
                    }
                    session.window.set_cursor(CursorIcon::Pointer);
                    return;
                }

                // 3. Hover testing for Scrollbar, Splitters, and Hyperlinks to update cursor icon
                let width = session.renderer.config.width as f32;
                let height = session.renderer.config.height as f32;

                // Must match the press handler: splitters live inside the
                // content area, which shrinks while the agents panel is open.
                let bounds = session.workspace.content_bounds(
                    width,
                    height,
                    tab_bar_h,
                    session.renderer.scale_factor,
                );

                // 3.0 Check Scrollbar Hover
                let pane_rects = session
                    .workspace
                    .compute_active_pane_rects_with_scale(width, height, tab_bar_h, scale);

                let mut over_scrollbar_pane = None;
                if let Some(active_tab) = session.workspace.active_tab() {
                    for (id, rect) in &pane_rects {
                        if let Some(term) = active_tab.root.find_terminal(*id) {
                            let grid = term.grid();
                            if !grid.is_alternate {
                                let active_buf = grid.active();
                                if let Some(metrics) = ScrollbarMetrics::compute(
                                    rect.x,
                                    rect.y,
                                    rect.width,
                                    rect.height,
                                    scale,
                                    active_buf.scrollback.len(),
                                    active_buf.rows,
                                    active_buf.scroll_offset,
                                    false,
                                    false,
                                ) {
                                    if mx >= metrics.hit_x
                                        && mx <= rect.x + rect.width
                                        && my >= metrics.hit_y
                                        && my <= metrics.hit_y + metrics.hit_h
                                    {
                                        over_scrollbar_pane = Some(*id);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }

                if over_scrollbar_pane != session.hovered_scrollbar_pane {
                    session.hovered_scrollbar_pane = over_scrollbar_pane;
                    session.request_redraw();
                }

                if session.hovered_scrollbar_pane.is_some() {
                    if session.hovered_hyperlink.take().is_some()
                        | session.hovered_url.take().is_some()
                    {
                        session.request_redraw();
                    }
                    session.window.set_cursor(CursorIcon::Default);
                    return;
                }

                #[cfg(target_os = "macos")]
                let is_link_modifier = self.modifiers.super_key();
                #[cfg(not(target_os = "macos"))]
                let is_link_modifier = self.modifiers.control_key();

                let mut is_over_splitter = false;
                if let Some(panel) = session.agent_panel_layout(tab_bar_h) {
                    if panel.hit(mx, my) == AgentPanelHit::ResizeHandle {
                        is_over_splitter = true;
                        session.window.set_cursor(CursorIcon::ColResize);
                    }
                }
                if !is_over_splitter {
                    if let Some(tab) = session.workspace.active_tab() {
                        if let Some(splitter) = tab.find_splitter_at(bounds, mx, my) {
                            is_over_splitter = true;
                            let icon = match splitter.direction {
                                SplitDirection::Horizontal => CursorIcon::ColResize,
                                SplitDirection::Vertical => CursorIcon::RowResize,
                            };
                            session.window.set_cursor(icon);
                        }
                    }
                }

                if !is_over_splitter {
                    // Check hyperlink, OSC 22 pointer shape, and ?1003 AnyEvent hover motion under cursor
                    let cell_hit = session.get_pane_hit_with_pixels(mx, my, tab_bar_h);
                    let (detected_url, detected_hyperlink, pane_pointer) =
                        if let Some((pane_id, row, col, px_x, px_y)) = cell_hit {
                            if let Some(tab) = session.workspace.active_tab_mut() {
                                if let Some(t) = tab.root.find_terminal_mut(pane_id) {
                                    if !self.modifiers.shift_key()
                                        && t.state.mouse_protocol == MouseProtocol::AnyEvent
                                    {
                                        let fmt = t.state.mouse_format;
                                        let (report_y, report_x) =
                                            resolve_mouse_report_coords(fmt, row, col, px_x, px_y);
                                        if session.last_mouse_motion_cell
                                            != Some((pane_id, report_x, report_y))
                                        {
                                            if let Some(bytes) = encode_mouse_motion(
                                                None,
                                                report_y,
                                                report_x,
                                                self.modifiers,
                                                MouseProtocol::AnyEvent,
                                                fmt,
                                            ) {
                                                session.last_mouse_motion_cell =
                                                    Some((pane_id, report_x, report_y));
                                                let _ = t.write_to_pty(&bytes);
                                            }
                                        }
                                    }
                                    (
                                        t.url_at(row, col),
                                        osc8_hyperlink_id_at(t, row, col).map(|id| (pane_id, id)),
                                        t.state.active_pointer_shape(),
                                    )
                                } else {
                                    (None, None, skterm_core::PointerShape::Default)
                                }
                            } else {
                                (None, None, skterm_core::PointerShape::Default)
                            }
                        } else {
                            (None, None, skterm_core::PointerShape::Default)
                        };

                    let mut hover_changed = false;
                    if session.hovered_url != detected_url {
                        session.hovered_url = detected_url;
                        hover_changed = true;
                    }
                    if session.hovered_hyperlink != detected_hyperlink {
                        session.hovered_hyperlink = detected_hyperlink;
                        if is_link_modifier {
                            hover_changed = true;
                        }
                    }
                    if hover_changed {
                        session.request_redraw();
                    }

                    if is_link_modifier && session.hovered_url.is_some() {
                        session.window.set_cursor_visible(true);
                        session.window.set_cursor(CursorIcon::Pointer);
                    } else {
                        apply_pointer_shape(&session.window, pane_pointer);
                    }
                } else {
                    if session.hovered_hyperlink.take().is_some()
                        | session.hovered_url.take().is_some()
                    {
                        session.request_redraw();
                    }
                    session.window.set_cursor_visible(true);
                }
            }
        }
    }

    /// Handles `WindowEvent::MouseInput` for a terminal window.
    pub(crate) fn handle_mouse_input(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        tab_bar_h: f32,
        state: ElementState,
        button: MouseButton,
    ) {
        // 0. Dropdown / Context Menu Clicks
        let mut menu_action_to_run: Option<TopMenuAction> = None;
        if let Some(session) = self.sessions.get_mut(&window_id) {
            if session.menu_open && state == ElementState::Pressed {
                let (mx, my) = session.mouse_pos;
                let scale = session.renderer.scale_factor;
                let screen_w = session.renderer.config.width as f32;
                let screen_h = session.renderer.config.height as f32;
                let (menu, actions) = if session.menu_is_context {
                    build_context_menu(
                        scale,
                        session.menu_anchor.0,
                        session.menu_anchor.1,
                        screen_w,
                        screen_h,
                        session.menu_hovered_idx,
                    )
                } else {
                    let menu_w = 240.0 * scale;
                    let menu_x = session.get_dropdown_menu_x(tab_bar_h, menu_w);
                    let (mut m, acts) =
                        build_top_dropdown_menu(scale, menu_x, tab_bar_h, session.menu_hovered_idx);
                    m.clamp_to_screen(screen_w, screen_h, scale);
                    (m, acts)
                };

                let is_on_btn = if !session.menu_is_context && tab_bar_h > 0.0 {
                    let (btn_x, btn_y, btn_w, btn_h) = session.get_menu_button_rect(tab_bar_h);
                    mx >= btn_x - 2.0 * scale
                        && mx <= btn_x + btn_w + 2.0 * scale
                        && my >= btn_y - 2.0 * scale
                        && my <= btn_y + btn_h + 2.0 * scale
                } else {
                    false
                };

                if button == MouseButton::Left {
                    if let Some(idx) = hit_test_dropdown_menu(&menu, scale, mx, my) {
                        session.menu_open = false;
                        session.menu_hovered_idx = None;
                        session.request_redraw();
                        if let Some(Some(act)) = actions.get(idx) {
                            menu_action_to_run = Some(*act);
                        }
                    } else if is_on_btn {
                        session.menu_open = false;
                        session.menu_hovered_idx = None;
                        session.request_redraw();
                        return;
                    } else {
                        session.menu_open = false;
                        session.menu_hovered_idx = None;
                        session.request_redraw();
                        if mx >= menu.x && mx <= menu.x + menu.width && my >= menu.y {
                            return;
                        }
                    }
                } else {
                    // Right-click while menu is open closes current menu; if in terminal pane,
                    // it will fall through to open the context menu at the new click position.
                    session.menu_open = false;
                    session.menu_hovered_idx = None;
                    session.request_redraw();
                    if is_on_btn {
                        return;
                    }
                }
            }
        }

        if let Some(act) = menu_action_to_run {
            self.execute_top_menu_action(event_loop, window_id, tab_bar_h, act);
            return;
        }

        // 0.1 Top-Right [AI] and [⚙] Action Buttons (active in Tab Bar OR Floating Top-Right Pill when hovered)
        if (button == MouseButton::Left || button == MouseButton::Right)
            && state == ElementState::Pressed
        {
            enum TopRightAction {
                ToggleAiSidebar,
                OpenPreferences,
                OpenTopMenu,
            }
            let mut tr_action = None;
            if let Some(session) = self.sessions.get(&window_id) {
                let scale = session.renderer.scale_factor;
                let (mx, my) = session.mouse_pos;
                let top_btns = session.top_right_buttons(tab_bar_h);
                let btns_active = tab_bar_h > 0.0
                    || session.top_right_hover
                    || top_btns.in_hover_zone(mx, my, scale);
                if btns_active {
                    if top_btns.hit_ai(mx, my, scale) && button == MouseButton::Left {
                        tr_action = Some(TopRightAction::ToggleAiSidebar);
                    } else if top_btns.hit_prefs(mx, my, scale) {
                        if button == MouseButton::Right {
                            tr_action = Some(TopRightAction::OpenTopMenu);
                        } else {
                            tr_action = Some(TopRightAction::OpenPreferences);
                        }
                    }
                }
            }
            if let Some(act) = tr_action {
                match act {
                    TopRightAction::ToggleAiSidebar => {
                        self.toggle_sidebar();
                    }
                    TopRightAction::OpenPreferences => {
                        self.open_preferences_window(event_loop);
                    }
                    TopRightAction::OpenTopMenu => {
                        if let Some(session) = self.sessions.get_mut(&window_id) {
                            session.menu_open = true;
                            session.menu_is_context = false;
                            session.menu_hovered_idx = None;
                            session.request_redraw();
                        }
                    }
                }
                return;
            }
        }

        // Inline Tab Bar handling (main window area only, excluding right sidebar)
        if (button == MouseButton::Left || button == MouseButton::Right)
            && state == ElementState::Pressed
            && tab_bar_h > 0.0
        {
            #[allow(clippy::enum_variant_names)]
            enum TabAction {
                ToggleTopMenu,
                NewTab,
                CloseTab(usize),
                SelectTab(usize),
            }

            let mut action = None;
            let mut consumed_tab_bar_click = false;
            if let Some(session) = self.sessions.get(&window_id) {
                let (mx, my) = session.mouse_pos;
                let scale = session.renderer.scale_factor;
                let reserved_right = if session.workspace.sidebar_open {
                    AgentPanelLayout::reserved_width(session.workspace.sidebar_width * scale, scale)
                } else {
                    0.0
                };
                let main_w = (session.renderer.config.width as f32 - reserved_right).max(0.0);

                if my <= tab_bar_h && mx < main_w {
                    consumed_tab_bar_click = true;
                    let tabs_len = session.workspace.tabs.len();
                    let start_x = 8.0 * scale;
                    let plus_btn_w = 24.0 * scale;
                    let chevron_w = 20.0 * scale;
                    let right_btns_w = TopRightButtons::reserved_width(scale);
                    let tab_gap = 4.0 * scale;
                    let avail_w =
                        (main_w - start_x - plus_btn_w - chevron_w - right_btns_w - 16.0 * scale)
                            .max(80.0);
                    let total_gaps = (tabs_len.saturating_sub(1) as f32) * tab_gap;
                    let tab_w = ((avail_w - total_gaps) / tabs_len as f32)
                        .clamp(75.0 * scale, 190.0 * scale);
                    let tab_h = (tab_bar_h - 8.0 * scale).max(18.0);
                    let tab_y = (tab_bar_h - tab_h) / 2.0;

                    let last_tab_right = start_x + (tabs_len as f32 * (tab_w + tab_gap));
                    let plus_btn_x = last_tab_right + 2.0 * scale;
                    let plus_btn_y = tab_y + (tab_h - plus_btn_w) / 2.0;

                    let (btn_x, btn_y, btn_w, btn_h) = session.get_menu_button_rect(tab_bar_h);

                    // 1. Check Chevron Menu Button "v"
                    if mx >= btn_x - 2.0 * scale
                        && mx <= btn_x + btn_w + 4.0 * scale
                        && my >= btn_y - 2.0 * scale
                        && my <= btn_y + btn_h + 2.0 * scale
                    {
                        action = Some(TabAction::ToggleTopMenu);
                    }
                    // 2. Check Plus Button "+"
                    else if mx >= plus_btn_x - 2.0 * scale
                        && mx <= plus_btn_x + plus_btn_w + 2.0 * scale
                        && my >= plus_btn_y - 2.0 * scale
                        && my <= plus_btn_y + plus_btn_w + 2.0 * scale
                    {
                        if button == MouseButton::Right {
                            action = Some(TabAction::ToggleTopMenu);
                        } else {
                            action = Some(TabAction::NewTab);
                        }
                    }
                    // 3. Check Tab Capsules
                    else if button == MouseButton::Left {
                        for idx in 0..tabs_len {
                            let tab_x = start_x + (idx as f32 * (tab_w + tab_gap));
                            if mx >= tab_x
                                && mx <= tab_x + tab_w
                                && my >= tab_y
                                && my <= tab_y + tab_h
                            {
                                let close_size = 14.0 * scale;
                                let close_x = tab_x + tab_w - close_size - 6.0 * scale;
                                if mx >= close_x - 4.0 * scale {
                                    action = Some(TabAction::CloseTab(idx));
                                } else {
                                    action = Some(TabAction::SelectTab(idx));
                                }
                                break;
                            }
                        }
                    }
                }
            }

            if let Some(act) = action {
                match act {
                    TabAction::ToggleTopMenu => {
                        if let Some(session) = self.sessions.get_mut(&window_id) {
                            session.menu_open = !session.menu_open;
                            session.menu_is_context = false;
                            session.menu_hovered_idx = None;
                            session.request_redraw();
                        }
                    }
                    TabAction::NewTab => {
                        let pty_opts = self.build_pty_options();
                        let scrollback =
                            self.config_manager.current_config.terminal.scrollback_lines;
                        if let Some(session) = self.sessions.get_mut(&window_id) {
                            let _ = session
                                .workspace
                                .new_tab_with_options(24, 80, scrollback, pty_opts);
                            session.last_tab_label_refresh = None;
                        }
                        let new_tab_bar_h = self.get_tab_bar_height_for(window_id);
                        if let Some(session) = self.sessions.get_mut(&window_id) {
                            session.sync_all_pane_sizes(new_tab_bar_h);
                            session.request_redraw();
                        }
                    }
                    TabAction::CloseTab(idx) => {
                        let mut all_closed = false;
                        if let Some(session) = self.sessions.get_mut(&window_id) {
                            all_closed = session.workspace.close_tab_at(idx);
                            session.last_tab_label_refresh = None;
                        }
                        if all_closed {
                            self.sessions.remove(&window_id);
                            self.session_order.retain(|&id| id != window_id);
                            if self.sessions.is_empty() {
                                event_loop.exit();
                            }
                        } else {
                            let new_tab_bar_h = self.get_tab_bar_height_for(window_id);
                            if let Some(session) = self.sessions.get_mut(&window_id) {
                                session.sync_all_pane_sizes(new_tab_bar_h);
                                session.request_redraw();
                            }
                        }
                    }
                    TabAction::SelectTab(idx) => {
                        if let Some(session) = self.sessions.get_mut(&window_id) {
                            session.workspace.select_tab(idx);
                            session.last_tab_label_refresh = None;
                            session.request_redraw();
                        }
                    }
                }
                return;
            }

            if consumed_tab_bar_click {
                return;
            }
        }

        let mut close_panel_clicked = false;
        let mut clicked_agent_idx: Option<usize> = None;
        let mut spawn_agent_pane = false;
        let mut swallowed_by_panel = false;

        if let Some(session) = self.sessions.get_mut(&window_id) {
            let (mx, my) = session.mouse_pos;

            if button == MouseButton::Left && state == ElementState::Pressed {
                // 0. Check the global agents panel, whose geometry
                // comes from the same layout the renderer drew with.
                if let Some(panel) = session.agent_panel_layout(tab_bar_h) {
                    match panel.hit(mx, my) {
                        AgentPanelHit::ResizeHandle => {
                            session.dragging_sidebar = true;
                            // See the splitter drag-start: make the first
                            // move of this drag reflow immediately.
                            session.last_drag_reflow = Instant::now() - RESIZE_REFLOW_DEBOUNCE;
                            return;
                        }
                        AgentPanelHit::CloseButton => {
                            close_panel_clicked = true;
                        }
                        // Defer the spawn until the `session`
                        // borrow ends below: `build_pty_options`
                        // reads `self.sessions`.
                        AgentPanelHit::NewButton => spawn_agent_pane = true,
                        AgentPanelHit::Card(idx) => clicked_agent_idx = Some(idx),
                        AgentPanelHit::Background => swallowed_by_panel = true,
                        AgentPanelHit::Outside => {}
                    }
                }
            }
        }

        // Clicks on inert panel chrome must not fall through to the
        // terminal and move the cursor or start a selection.
        if swallowed_by_panel {
            if self.editing_agent_pane.is_some() {
                self.commit_agent_label_edit();
            }
            return;
        }

        if close_panel_clicked {
            if self.editing_agent_pane.is_some() {
                self.commit_agent_label_edit();
            }
            self.toggle_sidebar();
            return;
        }

        if spawn_agent_pane {
            // Built here rather than at the top of the handler: this clones the
            // shell args, TERM and the whole env map, so doing it for every
            // mouse press and release was pure waste.
            let pty_opts = self.build_pty_options();
            let scrollback = self.config_manager.current_config.terminal.scrollback_lines;
            let agent_cmd = crate::layout::default_new_agent_command();

            if let Some(session) = self.sessions.get_mut(&window_id) {
                let _ = session.workspace.split_active_pane(
                    SplitDirection::Horizontal,
                    24,
                    80,
                    scrollback,
                    pty_opts,
                );
                session.sync_all_pane_sizes(tab_bar_h);
                if let Some(tab) = session.workspace.active_tab_mut() {
                    if let Some(term) = tab.active_terminal_mut() {
                        let _ = term.write_to_pty(agent_cmd);
                    }
                }
                session.request_redraw();
            }
            if self.editing_agent_pane.is_some() {
                self.commit_agent_label_edit();
            }
            return;
        }

        if let Some(idx) = clicked_agent_idx {
            // Resolve against the list the panel was *drawn* from. Re-scanning
            // here used to mean the index could refer to a different agent than
            // the card under the cursor, because the cache the panel was drawn
            // from is up to AGENT_SCAN_INTERVAL old: one agent starting or exiting
            // in between shifts every index after it. It also walked the whole
            // process tree on every single card click.
            //
            // A card whose pane has since gone away simply resolves to nothing
            // below, which is the right way to fail.
            if let Some((target_wid, tab_id, pane_id)) = self.cached_ai_agents.owner(idx) {
                // Named to keep it clear of the grid `row` used elsewhere in
                // this handler.
                let card = (target_wid, tab_id, pane_id);
                let is_same_editing = self.editing_agent_pane == Some(card);

                // Tracked separately from the terminal's click-count state
                // machine, and keyed on the card rather than its index: two
                // single clicks on different cards are not a double click.
                let now = Instant::now();
                let is_double_or_right_click = button == MouseButton::Right
                    || is_repeat_click(self.last_agent_card_click, card, now);
                self.last_agent_card_click = Some((card, now));

                if is_same_editing && !is_double_or_right_click {
                    return;
                }

                if self.editing_agent_pane.is_some() {
                    self.commit_agent_label_edit();
                }

                if is_double_or_right_click {
                    // Start inline task rename on this agent card
                    let current = self
                        .sessions
                        .get(&target_wid)
                        .and_then(|s| s.workspace.tabs.iter().find(|t| t.id == tab_id))
                        .and_then(|t| t.root.find_terminal(pane_id))
                        .and_then(|term| term.custom_label.clone())
                        .unwrap_or_default();

                    self.editing_agent_pane = Some(card);
                    self.editing_agent_text = current;
                    self.editing_agent_cursor = self.editing_agent_text.chars().count();
                    #[cfg(target_os = "macos")]
                    {
                        if let Some((win, logical_x, logical_y, logical_w)) =
                            self.sessions.get(&window_id).map(|s| {
                                // Position the native field over the card's
                                // title row using the same layout the panel
                                // was drawn with, converted back to points.
                                let scale = s.renderer.scale_factor as f64;
                                let (logical_x, logical_y, logical_w) =
                                    match s.agent_panel_layout(tab_bar_h) {
                                        Some(panel) => {
                                            let card = panel.card_rect(idx);
                                            (
                                                (card.x as f64) / scale + 24.0,
                                                (card.y as f64) / scale + 7.0,
                                                (((card.w as f64) / scale) - 34.0).max(90.0),
                                            )
                                        }
                                        None => (24.0, 24.0, 90.0),
                                    };
                                (s.window.clone(), logical_x, logical_y, logical_w)
                            })
                        {
                            let logical_h = 22.0;
                            self.macos_editor.open_for_card(
                                &win,
                                card,
                                &self.editing_agent_text,
                                logical_x,
                                logical_y,
                                logical_w,
                                logical_h,
                            );
                            if let Some(s) = self.sessions.get_mut(&window_id) {
                                s.request_redraw();
                            }
                        }
                    }
                    #[cfg(not(target_os = "macos"))]
                    if let Some(s) = self.sessions.get_mut(&window_id) {
                        let scale = s.renderer.scale_factor as f64;
                        let (mx, my) = s.mouse_pos;
                        let logical_pos = LogicalPosition::new(
                            (mx as f64 / scale).max(16.0),
                            (my as f64 / scale) + 12.0,
                        );
                        let logical_size = LogicalSize::new(180.0, 22.0);
                        s.window.set_ime_cursor_area(
                            Position::Logical(logical_pos),
                            Size::Logical(logical_size),
                        );
                        s.request_redraw();
                    }
                    return;
                }

                self.active_session_id = Some(target_wid);
                if let Some(target_session) = self.sessions.get_mut(&target_wid) {
                    if target_wid != window_id {
                        target_session.window.focus_window();
                        #[cfg(target_os = "macos")]
                        {
                            let ns_win = get_nswindow(&target_session.window);
                            if !ns_win.is_null() {
                                use objc2::msg_send;
                                let _: () = unsafe {
                                    msg_send![
                                        ns_win,
                                        makeKeyAndOrderFront: std::ptr::null::<objc2::runtime::AnyObject>()
                                    ]
                                };
                            }
                        }
                    }
                    if let Some(t_pos) = target_session
                        .workspace
                        .tabs
                        .iter()
                        .position(|t| t.id == tab_id)
                    {
                        target_session.workspace.select_tab(t_pos);
                        target_session.last_tab_label_refresh = None;
                    }
                    if let Some(tab) = target_session.workspace.active_tab_mut() {
                        tab.active_pane_id = pane_id;
                        if tab.zoomed_pane_id.is_some() && tab.zoomed_pane_id != Some(pane_id) {
                            tab.zoomed_pane_id = Some(pane_id);
                        }
                    }
                }
                let new_tab_bar_h = self.get_tab_bar_height_for(target_wid);
                if let Some(target_session) = self.sessions.get_mut(&target_wid) {
                    target_session.sync_all_pane_sizes(new_tab_bar_h);
                    target_session.request_redraw();
                }
                if self.sidebar_open {
                    self.refresh_agent_cache();
                }
            }
            return;
        }

        if button == MouseButton::Left
            && state == ElementState::Pressed
            && self.editing_agent_pane.is_some()
        {
            self.commit_agent_label_edit();
        }

        if let Some(session) = self.sessions.get_mut(&window_id) {
            let (mx, my) = session.mouse_pos;

            // Release for a button that was pressed under terminal mouse reporting (?1000/?1002/?1003):
            // always match the originating pane even if the pointer dragged outside or Shift changed.
            if state == ElementState::Released {
                if let Some((pane_id, pressed_btn)) = session.mouse_reported_button {
                    if pressed_btn == button {
                        session.mouse_reported_button = None;
                        session.last_mouse_motion_cell = None;
                        let hit = session
                            .get_pane_hit_with_pixels(mx, my, tab_bar_h)
                            .filter(|(pid, _, _, _, _)| *pid == pane_id)
                            .map(|(_, r, c, px, py)| (r, c, px, py))
                            .or_else(|| {
                                session.get_pane_cell_and_pixel_clamped(pane_id, mx, my, tab_bar_h)
                            });
                        if let Some((row, col, px_x, px_y)) = hit {
                            if let Some(tab) = session.workspace.active_tab_mut() {
                                if let Some(term) = tab.root.find_terminal_mut(pane_id) {
                                    let fmt = term.state.mouse_format;
                                    let (report_y, report_x) =
                                        resolve_mouse_report_coords(fmt, row, col, px_x, px_y);
                                    if let Some(bytes) = encode_mouse_button(
                                        button,
                                        false,
                                        report_y,
                                        report_x,
                                        self.modifiers,
                                        term.state.mouse_protocol,
                                        fmt,
                                    ) {
                                        let _ = term.write_to_pty(&bytes);
                                    }
                                }
                            }
                        }
                        return;
                    }
                }
            }

            if button == MouseButton::Left {
                if state == ElementState::Pressed {
                    let scale = session.renderer.scale_factor;

                    // 1. Check Splitter Hit Test First
                    let width = session.renderer.config.width as f32;
                    let height = session.renderer.config.height as f32;
                    let bounds = session
                        .workspace
                        .content_bounds(width, height, tab_bar_h, scale);
                    if let Some(tab) = session.workspace.active_tab() {
                        if let Some(splitter) = tab.find_splitter_at(bounds, mx, my) {
                            session.dragging_splitter =
                                Some((splitter.split_id, splitter.direction, splitter.parent_rect));
                            // Backdate the clock so the very first move of
                            // this drag reflows immediately instead of
                            // inheriting the tail of an earlier drag.
                            session.last_drag_reflow = Instant::now() - RESIZE_REFLOW_DEBOUNCE;
                            return;
                        }
                    }

                    // 2. Check Hyperlink Click (Cmd+Click on macOS, Ctrl+Click on Linux/Windows)
                    #[cfg(target_os = "macos")]
                    let is_link_modifier = self.modifiers.super_key();
                    #[cfg(not(target_os = "macos"))]
                    let is_link_modifier = self.modifiers.control_key();

                    if is_link_modifier {
                        if let Some((pane_id, row, col)) =
                            session.get_pane_and_cell_at(mx, my, tab_bar_h)
                        {
                            if let Some(tab) = session.workspace.active_tab() {
                                if let Some(term) = tab.root.find_terminal(pane_id) {
                                    if let Some(url) = term.url_at(row, col) {
                                        info!(
                                            "Clicked hyperlink, opening in default browser: {}",
                                            url
                                        );
                                        if let Err(e) = open_url_in_browser(&url) {
                                            error!("Failed to open hyperlink: {:?}", e);
                                        }
                                        // Prevent text selection
                                        return;
                                    }
                                }
                            }
                        }
                    }

                    // 2.5 Check Scrollbar Click / Drag Start
                    let mut scrollbar_clicked = false;
                    let pane_rects = session
                        .workspace
                        .compute_active_pane_rects_with_scale(width, height, tab_bar_h, scale);
                    if let Some(active_tab) = session.workspace.active_tab_mut() {
                        for (id, rect) in &pane_rects {
                            if let Some(term) = active_tab.root.find_terminal_mut(*id) {
                                let (is_alt, scrollback_len, rows, scroll_offset) = {
                                    let grid = term.grid();
                                    let buf = grid.active();
                                    (
                                        grid.is_alternate,
                                        buf.scrollback.len(),
                                        buf.rows,
                                        buf.scroll_offset,
                                    )
                                };
                                let scrollbar_visible = session.hovered_scrollbar_pane == Some(*id)
                                    || session
                                        .last_scroll_time
                                        .is_some_and(|t| t.elapsed() < SCROLLBAR_FADE_AFTER)
                                    || scroll_offset > 0;
                                if !is_alt && scrollback_len > 0 && scrollbar_visible {
                                    if let Some(metrics) = ScrollbarMetrics::compute(
                                        rect.x,
                                        rect.y,
                                        rect.width,
                                        rect.height,
                                        scale,
                                        scrollback_len,
                                        rows,
                                        scroll_offset,
                                        true,
                                        false,
                                    ) {
                                        if mx >= metrics.hit_x
                                            && mx <= rect.x + rect.width
                                            && my >= metrics.hit_y
                                            && my <= metrics.hit_y + metrics.hit_h
                                        {
                                            scrollbar_clicked = true;
                                            active_tab.active_pane_id = *id;

                                            let (target_thumb_y, drag_offset_y) = if my
                                                >= metrics.thumb_y
                                                && my <= metrics.thumb_y + metrics.thumb_h
                                            {
                                                (metrics.thumb_y, my - metrics.thumb_y)
                                            } else {
                                                let target_y = (my - metrics.thumb_h / 2.0).clamp(
                                                    metrics.track_y,
                                                    metrics.track_y + metrics.travel,
                                                );
                                                (target_y, metrics.thumb_h / 2.0)
                                            };

                                            if metrics.travel > 0.0 {
                                                let progress = (target_thumb_y - metrics.track_y)
                                                    / metrics.travel;
                                                let new_offset = ((1.0 - progress)
                                                    * scrollback_len as f32)
                                                    .round()
                                                    as usize;
                                                term.grid_mut().active_mut().scroll_offset =
                                                    new_offset.min(scrollback_len);
                                            }

                                            session.dragging_scrollbar = Some(ScrollbarDragState {
                                                pane_id: *id,
                                                track_y: metrics.track_y,
                                                travel: metrics.travel,
                                                drag_offset_y,
                                            });
                                            session.last_scroll_time = Some(Instant::now());
                                            session.request_redraw();
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if scrollbar_clicked {
                        return;
                    }

                    // 2.7 Terminal Mouse Protocol Press (?9 / ?1000 / ?1002 / ?1003).
                    // Holding Shift bypasses mouse reporting so local text selection stays reachable.
                    if !self.modifiers.shift_key() {
                        if let Some((pane_id, row, col, px_x, px_y)) =
                            session.get_pane_hit_with_pixels(mx, my, tab_bar_h)
                        {
                            let mut handled_by_protocol = false;
                            if let Some(tab) = session.workspace.active_tab_mut() {
                                if let Some(term) = tab.root.find_terminal_mut(pane_id) {
                                    let proto = term.state.mouse_protocol;
                                    let fmt = term.state.mouse_format;
                                    if proto != MouseProtocol::None {
                                        let (report_y, report_x) =
                                            resolve_mouse_report_coords(fmt, row, col, px_x, px_y);
                                        if let Some(bytes) = encode_mouse_button(
                                            MouseButton::Left,
                                            true,
                                            report_y,
                                            report_x,
                                            self.modifiers,
                                            proto,
                                            fmt,
                                        ) {
                                            term.grid_mut().active_mut().selection = None;
                                            let _ = term.write_to_pty(&bytes);
                                            tab.active_pane_id = pane_id;
                                            if proto != MouseProtocol::X10 {
                                                session.mouse_reported_button =
                                                    Some((pane_id, MouseButton::Left));
                                                session.last_mouse_motion_cell =
                                                    Some((pane_id, report_x, report_y));
                                            }
                                            handled_by_protocol = true;
                                        }
                                    }
                                }
                            }
                            if handled_by_protocol {
                                session.sync_focus_events();
                                session.request_redraw();
                                return;
                            }
                        }
                    }

                    session.is_mouse_down = true;
                    session.has_dragged_selection = false;

                    // Click inside Terminal Pane
                    if let Some((pane_id, row, col)) =
                        session.get_pane_and_cell_at(mx, my, tab_bar_h)
                    {
                        session.selection_anchor = Some((row, col));
                        if let Some(tab) = session.workspace.active_tab_mut() {
                            tab.active_pane_id = pane_id;

                            let now = Instant::now();
                            // Same threshold as the agent panel's rename gesture,
                            // but deliberately separate state -- see
                            // `App::last_agent_card_click`.
                            if now.duration_since(session.last_click_time) < DOUBLE_CLICK_INTERVAL {
                                session.click_count += 1;
                            } else {
                                session.click_count = 1;
                            }
                            session.last_click_time = now;

                            if let Some(terminal) = tab.active_terminal_mut() {
                                match session.click_count {
                                    2 => terminal.grid_mut().active_mut().select_word_at(row, col),
                                    3 => terminal.grid_mut().active_mut().select_line_at(row),
                                    _ => {
                                        terminal.grid_mut().active_mut().selection =
                                            Some(Selection::new(
                                                (row, col),
                                                (row, col),
                                                SelectionMode::Simple,
                                            ));
                                    }
                                }
                                session.request_redraw();
                            }
                        }
                    }
                } else {
                    if session.is_mouse_down
                        && session.click_count == 1
                        && !session.has_dragged_selection
                    {
                        if let Some(tab) = session.workspace.active_tab_mut() {
                            if let Some(terminal) = tab.active_terminal_mut() {
                                terminal.grid_mut().active_mut().selection = None;
                                session.request_redraw();
                            }
                        }
                    }
                    session.is_mouse_down = false;
                    session.selection_anchor = None;
                    if session.dragging_scrollbar.is_some() {
                        session.dragging_scrollbar = None;
                        session.request_redraw();
                    }
                    // Both drags throttle their reflow while the button is
                    // held (see `RESIZE_REFLOW_DEBOUNCE`), so these two
                    // syncs are unconditional: they are what guarantees the
                    // panes match the final divider position exactly.
                    if session.dragging_sidebar {
                        session.dragging_sidebar = false;
                        session.sync_all_pane_sizes(tab_bar_h);
                        session.request_redraw();
                    }
                    if session.dragging_splitter.is_some() {
                        session.dragging_splitter = None;
                        session.sync_all_pane_sizes(tab_bar_h);
                        session.request_redraw();
                    }
                }
            } else if state == ElementState::Pressed
                && matches!(
                    button,
                    MouseButton::Middle
                        | MouseButton::Right
                        | MouseButton::Back
                        | MouseButton::Forward
                )
            {
                // Forward non-left buttons to terminal mouse protocol (?9/?1000/?1002/?1003)
                // unless Shift is held (Shift acts as local override for context menu / paste).
                if !self.modifiers.shift_key() {
                    if let Some((pane_id, row, col, px_x, px_y)) =
                        session.get_pane_hit_with_pixels(mx, my, tab_bar_h)
                    {
                        let mut handled_by_protocol = false;
                        if let Some(tab) = session.workspace.active_tab_mut() {
                            if let Some(term) = tab.root.find_terminal_mut(pane_id) {
                                let proto = term.state.mouse_protocol;
                                let fmt = term.state.mouse_format;
                                if proto != MouseProtocol::None {
                                    tab.active_pane_id = pane_id;
                                    let (report_y, report_x) =
                                        resolve_mouse_report_coords(fmt, row, col, px_x, px_y);
                                    if let Some(bytes) = encode_mouse_button(
                                        button,
                                        true,
                                        report_y,
                                        report_x,
                                        self.modifiers,
                                        proto,
                                        fmt,
                                    ) {
                                        let _ = term.write_to_pty(&bytes);
                                        if proto != MouseProtocol::X10 {
                                            session.mouse_reported_button = Some((pane_id, button));
                                            session.last_mouse_motion_cell =
                                                Some((pane_id, report_x, report_y));
                                        }
                                        handled_by_protocol = true;
                                    }
                                }
                            }
                        }
                        if handled_by_protocol {
                            session.sync_focus_events();
                            session.request_redraw();
                            return;
                        }
                    }
                }

                if button == MouseButton::Right {
                    // Focus the pane under the right-click first
                    if let Some((pane_id, _, _)) = session.get_pane_and_cell_at(mx, my, tab_bar_h) {
                        if let Some(tab) = session.workspace.active_tab_mut() {
                            tab.active_pane_id = pane_id;
                        }
                    }

                    let default_is_paste = self
                        .config_manager
                        .current_config
                        .terminal
                        .right_click_action
                        .eq_ignore_ascii_case("paste");
                    let shift_held = self.modifiers.shift_key();
                    let do_paste = if shift_held {
                        !default_is_paste
                    } else {
                        default_is_paste
                    };

                    if do_paste {
                        session.paste_from_clipboard(self.clipboard.as_ref());
                    } else {
                        session.menu_open = true;
                        session.menu_is_context = true;
                        session.menu_anchor = (mx, my);
                        session.menu_hovered_idx = None;
                        session.request_redraw();
                    }
                }
            }
        }
    }

    /// Handles `WindowEvent::MouseWheel` for a terminal window.
    pub(crate) fn handle_mouse_wheel(
        &mut self,
        window_id: WindowId,
        tab_bar_h: f32,
        delta: MouseScrollDelta,
    ) {
        if let Some(session) = self.sessions.get_mut(&window_id) {
            let (lines_x, lines_y) = match delta {
                MouseScrollDelta::LineDelta(x, y) => {
                    session.scroll_pixel_accumulator = 0.0;
                    session.scroll_pixel_accumulator_x = 0.0;
                    (x as i32, y as i32)
                }
                MouseScrollDelta::PixelDelta(pos) => {
                    let scale_y = session.renderer.cell_height().max(1.0) as f64;
                    let scale_x = session.renderer.cell_width().max(1.0) as f64;
                    session.scroll_pixel_accumulator += pos.y;
                    let ly = (session.scroll_pixel_accumulator / scale_y) as i32;
                    session.scroll_pixel_accumulator -= ly as f64 * scale_y;
                    session.scroll_pixel_accumulator_x += pos.x;
                    let lx = (session.scroll_pixel_accumulator_x / scale_x) as i32;
                    session.scroll_pixel_accumulator_x -= lx as f64 * scale_x;
                    (lx, ly)
                }
            };

            if lines_x != 0 || lines_y != 0 {
                let (mx, my) = session.mouse_pos;
                let hovered = session.get_pane_hit_with_pixels(mx, my, tab_bar_h);
                let active_pane_id = session.workspace.active_tab().map(|t| t.active_pane_id);
                let (target_pane, row, col, px_x, px_y) = match hovered {
                    Some((pid, r, c, px, py)) => (pid, r, c, px, py),
                    None => {
                        let pid = active_pane_id.unwrap_or(0);
                        let (r, c, px, py) = session
                            .get_pane_cell_and_pixel_clamped(pid, mx, my, tab_bar_h)
                            .unwrap_or((0, 0, 0, 0));
                        (pid, r, c, px, py)
                    }
                };

                if let Some(tab) = session.workspace.active_tab_mut() {
                    if let Some(terminal) = tab.root.find_terminal_mut(target_pane) {
                        if terminal.state.mouse_protocol != MouseProtocol::None {
                            let fmt = terminal.state.mouse_format;
                            let (report_y, report_x) =
                                resolve_mouse_report_coords(fmt, row, col, px_x, px_y);
                            let mut payload = Vec::new();
                            if lines_y != 0 {
                                let button = if lines_y > 0 { 64 } else { 65 };
                                let step = encode_mouse_wheel_step(
                                    button,
                                    report_y,
                                    report_x,
                                    self.modifiers,
                                    fmt,
                                );
                                for _ in 0..lines_y.unsigned_abs() {
                                    payload.extend_from_slice(&step);
                                }
                            }
                            if lines_x != 0 {
                                let button = if lines_x > 0 { 66 } else { 67 };
                                let step = encode_mouse_wheel_step(
                                    button,
                                    report_y,
                                    report_x,
                                    self.modifiers,
                                    fmt,
                                );
                                for _ in 0..lines_x.unsigned_abs() {
                                    payload.extend_from_slice(&step);
                                }
                            }
                            let _ = terminal.write_to_pty(&payload);
                        } else if lines_y != 0 && terminal.grid().is_alternate {
                            if terminal.state.alternate_scroll {
                                let seq: &[u8] = if lines_y > 0 {
                                    if terminal.state.application_cursor_keys {
                                        b"\x1bOA"
                                    } else {
                                        b"\x1b[A"
                                    }
                                } else if terminal.state.application_cursor_keys {
                                    b"\x1bOB"
                                } else {
                                    b"\x1b[B"
                                };
                                let mut payload = Vec::new();
                                for _ in 0..lines_y.unsigned_abs() {
                                    payload.extend_from_slice(seq);
                                }
                                let _ = terminal.write_to_pty(&payload);
                            }
                        } else if lines_y != 0 {
                            terminal
                                .grid_mut()
                                .active_mut()
                                .scroll_display(lines_y as isize);
                            session.last_scroll_time = Some(Instant::now());
                            session.request_redraw();
                        }
                    }
                }
            }
        }
    }
}

/// Apply an `OSC 22` [`skterm_core::PointerShape`] onto a `winit` [`winit::window::Window`].
pub(crate) fn apply_pointer_shape(
    window: &winit::window::Window,
    shape: skterm_core::PointerShape,
) {
    use skterm_core::PointerShape;
    if shape == PointerShape::None {
        window.set_cursor_visible(false);
        return;
    }
    window.set_cursor_visible(true);
    let icon = match shape {
        PointerShape::Default => CursorIcon::Default,
        PointerShape::Text => CursorIcon::Text,
        PointerShape::VerticalText => CursorIcon::VerticalText,
        PointerShape::Pointer => CursorIcon::Pointer,
        PointerShape::Crosshair => CursorIcon::Crosshair,
        PointerShape::Wait => CursorIcon::Wait,
        PointerShape::Progress => CursorIcon::Progress,
        PointerShape::Help => CursorIcon::Help,
        PointerShape::Grab => CursorIcon::Grab,
        PointerShape::Grabbing => CursorIcon::Grabbing,
        PointerShape::NotAllowed => CursorIcon::NotAllowed,
        PointerShape::NoDrop => CursorIcon::NoDrop,
        PointerShape::ContextMenu => CursorIcon::ContextMenu,
        PointerShape::Cell => CursorIcon::Cell,
        PointerShape::Move => CursorIcon::Move,
        PointerShape::Alias => CursorIcon::Alias,
        PointerShape::Copy => CursorIcon::Copy,
        PointerShape::ZoomIn => CursorIcon::ZoomIn,
        PointerShape::ZoomOut => CursorIcon::ZoomOut,
        PointerShape::EwResize => CursorIcon::EwResize,
        PointerShape::NsResize => CursorIcon::NsResize,
        PointerShape::NeswResize => CursorIcon::NeswResize,
        PointerShape::NwseResize => CursorIcon::NwseResize,
        PointerShape::ColResize => CursorIcon::ColResize,
        PointerShape::RowResize => CursorIcon::RowResize,
        PointerShape::AllScroll => CursorIcon::AllScroll,
        PointerShape::None => CursorIcon::Default,
    };
    window.set_cursor(icon);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc8_hyperlink_id_at_returns_real_link_and_excludes_kitty_placeholder() {
        let mut term = skterm_core::Terminal::new_headless(4, 30, 10);
        // Real OSC 8 hyperlink on cells 0..4
        term.feed_bytes(b"\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\ plain");
        let link_id = osc8_hyperlink_id_at(&term, 0, 0);
        assert!(link_id.is_some());
        assert_eq!(osc8_hyperlink_id_at(&term, 0, 3), link_id);
        assert_eq!(osc8_hyperlink_id_at(&term, 0, 5), None);

        // Kitty Unicode placeholder cell (U+10EEEE sets bit 31 PLACEHOLDER_META_TAG in hyperlink_id)
        term.feed_bytes("\r\n\u{10EEEE}".as_bytes());
        assert_eq!(osc8_hyperlink_id_at(&term, 1, 0), None);
    }
}
