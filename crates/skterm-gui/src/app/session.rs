//! Per-window terminal session state: tabs, panes, selection, search, and IME.

use super::events::TAB_LABEL_REFRESH_INTERVAL;
use super::pacer::{frame_interval_from_millihertz, FramePacer, PacerPoll};
use super::pty_timing::PtyTiming;
use crate::layout::{PaneId, PollOutcome, Rect, SplitDirection, Workspace};
use arboard::Clipboard;
use skterm_render::{AgentPanelLayout, TermRenderer, TopRightButtons};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::info;
use winit::dpi::{LogicalPosition, LogicalSize, Position, Size};
use winit::window::Window;

/// Active drag state when user clicks and drags a pane's scrollbar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollbarDragState {
    pub pane_id: PaneId,
    pub track_y: f32,
    pub travel: f32,
    pub drag_offset_y: f32,
}

/// Terminal Window Session representing an active window (or native macOS tab).
pub struct TerminalSession {
    pub window: Arc<Window>,
    pub renderer: TermRenderer,
    pub workspace: Workspace,
    pub(super) pty_timing: Option<Box<PtyTiming>>,
    pub process_cache: crate::agent_discovery::ProcessTreeCache,
    pub mouse_pos: (f32, f32),
    pub is_mouse_down: bool,
    pub selection_anchor: Option<(usize, usize)>,
    pub has_dragged_selection: bool,
    pub last_click_time: Instant,
    pub click_count: usize,
    pub dragging_splitter: Option<(u32, SplitDirection, Rect)>,
    /// When the panes were last reflowed during the current splitter drag.
    ///
    /// See [`RESIZE_REFLOW_DEBOUNCE`](super::events::RESIZE_REFLOW_DEBOUNCE). Reset on mouse-down so the first move of a
    /// new drag is never swallowed by the tail of a previous one.
    pub last_drag_reflow: Instant,
    pub dragging_sidebar: bool,
    pub dragging_scrollbar: Option<ScrollbarDragState>,
    pub hovered_scrollbar_pane: Option<PaneId>,
    pub last_scroll_time: Option<Instant>,
    pub hovered_url: Option<String>,
    /// Currently hovered explicit OSC 8 hyperlink `(pane_id, hyperlink_id)` (excluding
    /// Kitty placeholder bit 31), underlined in the renderer while Cmd/Ctrl is held.
    pub hovered_hyperlink: Option<(PaneId, u32)>,
    pub scroll_pixel_accumulator: f64,
    pub scroll_pixel_accumulator_x: f64,
    /// Currently pressed mouse button reported to a pane via xterm mouse tracking (`?1000`/`?1002`/`?1003`),
    /// stored as `(pane_id, button)` so drag motion and release always target the originating pane.
    pub mouse_reported_button: Option<(PaneId, winit::event::MouseButton)>,
    /// Last `(pane_id, col, row)` sent as a mouse motion report (`?1002`/`?1003`),
    /// used to deduplicate consecutive motion reports on the same cell.
    pub last_mouse_motion_cell: Option<(PaneId, usize, usize)>,
    pub search_open: bool,
    pub search_query: String,
    pub search_matches: Vec<skterm_core::SearchMatch>,
    pub active_search_idx: Option<usize>,
    pub last_ime_cursor_area: Option<(i32, i32, i32, i32)>,
    /// Last time the native tab label was recomputed.
    ///
    /// Building the label costs a foreground-process lookup plus a cwd lookup
    /// per session. Cheap individually, but not worth paying every frame for a
    /// string that changes only when the user runs something or cds.
    pub last_tab_label_refresh: Option<Instant>,
    pub last_active_tab_pane: Option<(u32, u32)>,
    pub cached_tab_label: String,
    pub cached_window_title: String,
    pub cached_tab_tooltip: String,
    /// PTY output arrived while this window was not the focused one.
    pub has_unseen_output: bool,
    /// Keeps PTY-driven repaints down to what this window's monitor can show.
    pub pacer: FramePacer,
    /// Whether the top dropdown or right-click context menu is currently open.
    pub menu_open: bool,
    /// True when `menu_open` is a right-click context menu rather than the top bar dropdown.
    pub menu_is_context: bool,
    /// Anchor position `(x, y)` in physical pixels when `menu_is_context` is true (or custom anchored).
    pub menu_anchor: (f32, f32),
    /// Currently hovered menu item index in the open menu.
    pub menu_hovered_idx: Option<usize>,
    /// Whether the pointer is in the top-right hover zone (reveals floating `[AI] [⚙]` pill when tab bar is hidden).
    pub top_right_hover: bool,
    /// Whether the pointer is hovering over the `[AI]` button.
    pub ai_btn_hovered: bool,
    /// Whether the pointer is hovering over the `[⚙]` Preferences button.
    pub prefs_btn_hovered: bool,
    /// True when `window.request_redraw()` has been queued since the last
    /// `WindowEvent::RedrawRequested` was serviced.
    pub redraw_queued: bool,
    /// True when rendering is currently suppressed due to occlusion (either
    /// OS-reported or a transient `RenderSurfaceOutcome::Occluded` from Metal).
    pub is_occluded: bool,
    /// True when the OS explicitly reported `WindowEvent::Occluded(true)`.
    /// Distinguished from transient `RenderSurfaceOutcome::Occluded` so
    /// spurious macOS Metal occlusion on a visible/focused window recovers via
    /// bounded retries while genuinely hidden windows never spin.
    pub os_occluded: bool,
    /// Scheduled deadline for the next bounded retry after a transient
    /// `RenderSurfaceOutcome::Occluded`.
    pub occlusion_retry_at: Option<Instant>,
    /// Number of consecutive bounded occlusion retries attempted since the last
    /// presented frame or un-occlusion event.
    pub occlusion_retries: u8,
    /// Whether this window currently holds OS keyboard focus.
    pub is_window_focused: bool,
    /// The `(tab_id, pane_id)` that currently holds terminal focus in this window
    /// for DEC Mode `?1004` (`focus_events`) reporting.
    pub focused_pane_target: Option<(u32, u32)>,
    /// Active in-window notification toast `(title, body, expires_at)`.
    pub active_toast: Option<(String, String, Instant)>,
    /// Rate-limiter for native OS desktop notifications (`OSC 9` / `99` / `777`).
    pub last_os_notification: Option<Instant>,
    /// Tracks `(tab_id, pane_id)` pairs that were running a non-shell foreground child
    /// on the previous title refresh, so stale `OSC 1` / `OSC 9;4` state left behind
    /// by an exited program is cleared on return to the shell without wiping out
    /// `OSC 1` titles set directly at an idle shell prompt.
    pub panes_with_running_prog: std::collections::HashSet<(u32, u32)>,
}

/// Maximum number of consecutive bounded retries after a transient
/// `RenderSurfaceOutcome::Occluded` before backing off completely.
pub(crate) const MAX_OCCLUSION_RETRIES: u8 = 20;

/// Result of polling a scheduled transient-occlusion retry deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OcclusionRetryPoll {
    /// No retry is currently scheduled.
    Idle,
    /// Retry deadline has elapsed: clear `is_occluded` and request a redraw now.
    RetryNow,
    /// Retry deadline is still in the future: arm the event loop for this instant.
    WakeAt(Instant),
}

/// Backoff delay for retry `attempt` (0-indexed) after a transient surface
/// occlusion: 5×16ms, 5×50ms, 10×100ms, then `None` (bounded at 20 retries).
pub(crate) fn occlusion_retry_delay(attempt: u8) -> Option<Duration> {
    match attempt {
        0..5 => Some(Duration::from_millis(16)),
        5..10 => Some(Duration::from_millis(50)),
        10..MAX_OCCLUSION_RETRIES => Some(Duration::from_millis(100)),
        _ => None,
    }
}

/// State transition when `render_workspace_with_agent_panel` returns
/// `RenderSurfaceOutcome::Occluded`.
///
/// Marks `is_occluded = true` and schedules a bounded retry deadline ONLY when
/// the window is not known to be OS-occluded (or still holds keyboard focus)
/// and retries remain. Genuinely hidden unfocused windows never retry or spin.
pub(crate) fn schedule_surface_occlusion_retry(
    is_occluded: &mut bool,
    os_occluded: bool,
    is_window_focused: bool,
    occlusion_retries: &mut u8,
    occlusion_retry_at: &mut Option<Instant>,
    now: Instant,
) -> Option<Instant> {
    *is_occluded = true;
    if !os_occluded || is_window_focused {
        if let Some(delay) = occlusion_retry_delay(*occlusion_retries) {
            *occlusion_retries = occlusion_retries.saturating_add(1);
            let due = now + delay;
            *occlusion_retry_at = Some(due);
            return Some(due);
        }
    }
    *occlusion_retry_at = None;
    None
}

/// Poll a pending transient-occlusion retry deadline at `now`.
pub(crate) fn poll_surface_occlusion_retry(
    is_occluded: &mut bool,
    occlusion_retry_at: &mut Option<Instant>,
    now: Instant,
) -> OcclusionRetryPoll {
    let Some(due) = *occlusion_retry_at else {
        return OcclusionRetryPoll::Idle;
    };
    if now >= due {
        *occlusion_retry_at = None;
        *is_occluded = false;
        OcclusionRetryPoll::RetryNow
    } else {
        OcclusionRetryPoll::WakeAt(due)
    }
}

/// Pure predicate backing [`TerminalSession::needs_immediate_redraw`].
pub(crate) fn compute_needs_immediate_redraw(
    is_occluded: bool,
    redraw_queued: bool,
    defer_sync_output: bool,
    pacer_pending: bool,
    has_dirty_visible_pane: bool,
) -> bool {
    if is_occluded {
        return false;
    }
    if redraw_queued {
        return true;
    }
    if defer_sync_output || pacer_pending {
        return false;
    }
    has_dirty_visible_pane
}

/// Pure predicate backing [`TerminalSession::recover_exhausted_occlusion_on_input`].
///
/// Returns `true` when transient occlusion retries were exhausted (no retry
/// timer pending) on a window that is either not OS-occluded or currently
/// focused, so explicit keyboard input can initiate a fresh recovery probe.
pub(crate) fn should_recover_exhausted_occlusion_on_input(
    is_occluded: bool,
    os_occluded: bool,
    is_window_focused: bool,
    retry_scheduled: bool,
) -> bool {
    is_occluded && !retry_scheduled && (!os_occluded || is_window_focused)
}

/// Pure helper backing [`TerminalSession::request_output_redraw`].
///
/// Suppresses output-driven redraws while the session is occluded so genuinely
/// hidden windows never spin CPU on background PTY output and visible windows
/// in transient occlusion backoff do not burn through `MAX_OCCLUSION_RETRIES`
/// ahead of schedule.
pub(crate) fn request_output_redraw_state(
    is_occluded: bool,
    tab: Option<&crate::layout::Tab>,
    pacer: &mut FramePacer,
    now: Instant,
) -> bool {
    if is_occluded {
        return false;
    }
    if tab.is_some_and(|t| t.should_defer_for_synchronized_output_at(now)) {
        pacer.defer();
        return false;
    }
    pacer.on_output(now)
}

/// Pure helper backing [`TerminalSession::flush_paced_redraw`].
///
/// Suppressed while `is_occluded` is `true` so hidden or backoff-waiting
/// windows neither emit redraws nor arm 60 Hz pacer timers. Otherwise enforces
/// the 1000ms safety timeout for DEC Mode `?2026` across visible panes while
/// allowing a non-synchronized dirty sibling split pane to release its paced
/// frame without waiting for the synchronized pane's timeout.
/// Returns `(should_request_redraw, next_wake_deadline)`.
pub(crate) fn flush_paced_redraw_state(
    is_occluded: bool,
    tab: Option<&mut crate::layout::Tab>,
    pacer: &mut FramePacer,
    now: Instant,
) -> (bool, Option<Instant>) {
    if is_occluded {
        return (false, None);
    }
    let mut sync_deadline: Option<Instant> = None;
    let mut defer_for_sync = false;
    if let Some(tab) = tab {
        let (expired, next_sync_deadline) = tab.poll_synchronized_output_timeout(now);
        sync_deadline = next_sync_deadline;
        if expired {
            pacer.defer();
        }
        if next_sync_deadline.is_some() && tab.should_defer_for_synchronized_output_at(now) {
            pacer.defer();
            defer_for_sync = true;
        }
    }
    if defer_for_sync {
        return (false, sync_deadline);
    }
    let (redraw_now, pacer_due) = match pacer.poll(now) {
        PacerPoll::Idle => (false, None),
        PacerPoll::RedrawNow => (true, None),
        PacerPoll::WakeAt(due) => (false, Some(due)),
    };
    let next_due = match (pacer_due, sync_deadline) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    (redraw_now, next_due)
}

/// Refresh period of the monitor `window` currently sits on.
pub fn monitor_frame_interval(window: &Window) -> Duration {
    frame_interval_from_millihertz(
        window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz()),
    )
}

impl TerminalSession {
    pub(super) fn drag_selection_to(&mut self, row: usize, col: usize) {
        let Some(anchor) = self.selection_anchor else {
            return;
        };
        if let Some(term) = self
            .workspace
            .active_tab_mut()
            .and_then(|tab| tab.active_terminal_mut())
        {
            let buf = term.grid_mut().active_mut();
            let target = (buf.global_row(row), col);
            self.has_dragged_selection |= anchor != target;
            buf.extend_selection_to(anchor, target);
            self.request_redraw();
        }
    }

    /// Request a window repaint and record that a redraw is queued so
    /// `about_to_wait` can ensure the event loop wakes immediately if the request
    /// was made after `winit` already drained `pending_redraw` for the current pass.
    pub fn request_redraw(&mut self) {
        self.redraw_queued = true;
        self.window.request_redraw();
    }

    /// Update OS-reported occlusion state from `WindowEvent::Occluded`.
    pub fn set_os_occluded(&mut self, occluded: bool) {
        self.os_occluded = occluded;
        self.is_occluded = occluded;
        self.occlusion_retry_at = None;
        if !occluded {
            self.occlusion_retries = 0;
        }
    }

    /// Clear all occlusion and retry state (e.g. on `Focused(true)` or
    /// `RenderSurfaceOutcome::Presented`).
    pub fn clear_occlusion(&mut self) {
        self.is_occluded = false;
        self.os_occluded = false;
        self.occlusion_retries = 0;
        self.occlusion_retry_at = None;
    }

    /// Clear transient occlusion latch and retry count while preserving
    /// OS-reported `os_occluded` (e.g. on `Resized` or `ScaleFactorChanged`).
    pub fn clear_transient_occlusion(&mut self) {
        self.is_occluded = false;
        self.occlusion_retries = 0;
        self.occlusion_retry_at = None;
    }

    /// If transient occlusion retries were exhausted without an OS un-occlusion
    /// event, clear the transient latch on explicit keyboard input so a fresh
    /// recovery probe can run.
    pub fn recover_exhausted_occlusion_on_input(&mut self) -> bool {
        if should_recover_exhausted_occlusion_on_input(
            self.is_occluded,
            self.os_occluded,
            self.is_window_focused,
            self.occlusion_retry_at.is_some(),
        ) {
            self.clear_transient_occlusion();
            true
        } else {
            false
        }
    }

    /// Record a `RenderSurfaceOutcome::Occluded` from the surface backend and
    /// schedule a bounded retry if the window appears visible or focused.
    pub fn on_surface_occluded(&mut self, now: Instant) -> Option<Instant> {
        schedule_surface_occlusion_retry(
            &mut self.is_occluded,
            self.os_occluded,
            self.is_window_focused,
            &mut self.occlusion_retries,
            &mut self.occlusion_retry_at,
            now,
        )
    }

    /// Release a scheduled transient-occlusion retry if due, or return its
    /// deadline so the event loop can arm `ControlFlow::WaitUntil`.
    pub fn poll_occlusion_retry(&mut self, now: Instant) -> Option<Instant> {
        match poll_surface_occlusion_retry(&mut self.is_occluded, &mut self.occlusion_retry_at, now)
        {
            OcclusionRetryPoll::Idle => None,
            OcclusionRetryPoll::RetryNow => {
                self.request_redraw();
                None
            }
            OcclusionRetryPoll::WakeAt(due) => Some(due),
        }
    }

    /// Repaint because PTY output changed something visible, at most once per
    /// refresh period. See [`FramePacer`] for why this is a leading-edge
    /// throttle and what that has to do with typing latency.
    ///
    /// Suppressed while `self.is_occluded` is `true` so hidden windows never spin
    /// on background PTY output and transient-occlusion backoff is respected.
    /// If the active tab should defer for DEC Mode `?2026` (Synchronized Output),
    /// defer the repaint in [`FramePacer`] until `?2026l` arrives, a non-synchronized
    /// sibling split pane becomes dirty, or the 1000ms safety timeout expires.
    pub fn request_output_redraw(&mut self) {
        if request_output_redraw_state(
            self.is_occluded,
            self.workspace.active_tab(),
            &mut self.pacer,
            Instant::now(),
        ) {
            self.request_redraw();
        }
    }

    /// Release a frame the pacer deferred, or report when it comes due so the
    /// caller can arm the event loop's timer. Also enforces the 1000ms safety
    /// timeout for DEC Mode `?2026` (Synchronized Output) across all visible panes.
    pub fn flush_paced_redraw(&mut self) -> Option<Instant> {
        let (redraw_now, next_due) = flush_paced_redraw_state(
            self.is_occluded,
            self.workspace.active_tab_mut(),
            &mut self.pacer,
            Instant::now(),
        );
        if redraw_now {
            self.request_redraw();
        }
        next_due
    }

    /// Whether this session has an unserviced redraw or dirty visible terminal grid
    /// that is ready to be presented right now (not occluded, not held in `?2026`
    /// synchronized output, and not waiting on a future `FramePacer` deadline).
    pub fn needs_immediate_redraw(&self) -> bool {
        let defer_sync = self
            .workspace
            .active_tab()
            .is_some_and(|t| t.should_defer_for_synchronized_output());
        let has_dirty_visible_pane = self
            .workspace
            .active_tab()
            .is_some_and(|t| t.has_dirty_visible_pane());
        compute_needs_immediate_redraw(
            self.is_occluded,
            self.redraw_queued,
            defer_sync,
            self.pacer.is_pending(),
            has_dirty_visible_pane,
        )
    }

    /// Synchronize DEC Mode `?1004` (`focus_events`) across window focus, tab switches,
    /// and split-pane focus changes so the previously focused pane receives `CSI O`
    /// and the newly focused pane receives `CSI I`.
    pub fn sync_focus_events(&mut self) {
        let desired = if self.is_window_focused {
            self.workspace
                .active_tab()
                .map(|t| (t.id, t.active_pane_id))
        } else {
            None
        };
        if desired == self.focused_pane_target {
            return;
        }
        if let Some((old_tab_id, old_pane_id)) = self.focused_pane_target {
            if let Some(old_tab) = self.workspace.tabs.iter_mut().find(|t| t.id == old_tab_id) {
                if let Some(old_term) = old_tab.root.find_terminal_mut(old_pane_id) {
                    if old_term.state.focus_events {
                        let _ = old_term.write_to_pty(b"\x1b[O");
                    }
                }
            }
        }
        self.focused_pane_target = desired;
        if let Some((new_tab_id, new_pane_id)) = desired {
            if let Some(new_tab) = self.workspace.tabs.iter_mut().find(|t| t.id == new_tab_id) {
                if let Some(new_term) = new_tab.root.find_terminal_mut(new_pane_id) {
                    if new_term.state.focus_events {
                        let _ = new_term.write_to_pty(b"\x1b[I");
                    }
                }
            }
        }
    }

    /// Record that a frame was presented starting at `frame_start`.
    pub fn mark_frame_start_at(&mut self, frame_start: Instant) {
        self.pacer.on_frame_start(frame_start);
    }

    /// Record that a frame is starting, whatever caused it.
    pub fn mark_frame_start(&mut self) {
        self.pacer.on_frame_start(Instant::now());
    }

    /// Re-read the monitor's refresh rate if it is due, so a window dragged to a
    /// faster display starts pacing to it.
    pub fn refresh_frame_interval(&mut self) {
        let now = Instant::now();
        if self.pacer.interval_refresh_due(now) {
            let interval = monitor_frame_interval(&self.window);
            self.pacer.set_interval(interval, now);
        }
    }

    /// Note that output arrived while this session was not the visible one.
    ///
    /// Resetting the throttle makes the indicator show up on the next pass of
    /// the event loop instead of up to [`TAB_LABEL_REFRESH_INTERVAL`] later.
    pub fn mark_unseen_output(&mut self) {
        if !self.has_unseen_output {
            self.has_unseen_output = true;
            self.last_tab_label_refresh = None;
        }
    }

    /// The user is now looking at this session, so its output is no longer unseen.
    pub fn clear_unseen_output(&mut self) {
        if self.has_unseen_output {
            self.has_unseen_output = false;
            self.last_tab_label_refresh = None;
        }
    }

    /// Recompute this window's tab labels and window title, at most once per
    /// [`TAB_LABEL_REFRESH_INTERVAL`] (or immediately when the active tab/pane changes).
    ///
    /// Returns `Some((tab_label, window_title, tooltip))` **only when any of the
    /// strings actually changed**.
    pub fn refresh_tab_label(
        &mut self,
        configured_shell: Option<&str>,
    ) -> Option<(String, String, String)> {
        let current_active_tab_pane = self
            .workspace
            .active_tab()
            .map(|t| (t.id, t.active_pane_id));
        let focus_changed = current_active_tab_pane != self.last_active_tab_pane;

        let due = focus_changed
            || match self.last_tab_label_refresh {
                Some(t) => t.elapsed() >= TAB_LABEL_REFRESH_INTERVAL,
                None => true,
            };
        if !due {
            return None;
        }
        self.last_tab_label_refresh = Some(Instant::now());
        self.last_active_tab_pane = current_active_tab_pane;

        let home = std::env::var("HOME").ok();
        let active_idx = self.workspace.active_tab_idx;
        let mut active_label = None;
        let mut active_win_title = None;
        let mut active_tooltip = None;
        let mut any_tab_changed = false;

        let process_cache = &self.process_cache;
        let panes_with_running_prog = &mut self.panes_with_running_prog;

        for (idx, tab) in self.workspace.tabs.iter_mut().enumerate() {
            let tab_id = tab.id;
            let active_pane_id = tab.active_pane_id;
            let computed = if let Some(terminal) = tab.active_terminal_mut() {
                let process = terminal.foreground_process_name();
                let cmdline = terminal.foreground_process_cmdline();
                let cwd = terminal.current_working_directory();
                let osc7501_status = terminal.active_program_status().cloned();
                let osc7501_agent_brand = osc7501_status
                    .as_ref()
                    .and_then(|rec| rec.app.as_deref())
                    .map(crate::agent_discovery::osc7501_app_to_agent_name);
                let descendant_agent = terminal
                    .foreground_process_group_id()
                    .and_then(|pid| {
                        process_cache
                            .find_agent_descendant(pid)
                            .map(|(_, name)| name)
                    })
                    .or_else(|| {
                        terminal.process_id().and_then(|pid| {
                            process_cache
                                .find_agent_descendant(pid)
                                .map(|(_, name)| name)
                        })
                    })
                    .or(osc7501_agent_brand.as_deref());

                // Clear stale OSC titles and progress bars left behind by an exited foreground
                // program once the terminal transitions back to an idle shell prompt.
                let running_prog = crate::tab_title::resolve_program_name(
                    process.as_deref(),
                    cmdline.as_deref(),
                    descendant_agent,
                    &terminal.state.title,
                    configured_shell,
                );
                let pane_key = (tab_id, active_pane_id);
                let was_running_prog = if running_prog.is_some() {
                    panes_with_running_prog.insert(pane_key);
                    false
                } else {
                    panes_with_running_prog.remove(&pane_key)
                };
                if running_prog.is_none() && osc7501_status.is_none() && cwd.is_some() {
                    if terminal.state.title != "skTerm" {
                        terminal.state.title = "skTerm".to_string();
                    }
                    if was_running_prog {
                        terminal.state.icon_title = None;
                        terminal.state.progress = None;
                    }
                }

                let effective_osc_title = osc7501_status
                    .as_ref()
                    .and_then(|rec| rec.title.as_deref())
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or(&terminal.state.title);

                let fallback = format!("Tab {}", idx + 1);
                let label = crate::tab_title::build_tab_label_with_icon(
                    terminal.custom_label.as_deref(),
                    terminal.state.icon_title.as_deref(),
                    process.as_deref(),
                    cmdline.as_deref(),
                    descendant_agent,
                    cwd.as_deref(),
                    home.as_deref(),
                    configured_shell,
                    effective_osc_title,
                    &fallback,
                );
                let win_title = if idx == active_idx {
                    Some(crate::tab_title::build_window_title(
                        terminal.custom_label.as_deref(),
                        process.as_deref(),
                        cmdline.as_deref(),
                        descendant_agent,
                        cwd.as_deref(),
                        home.as_deref(),
                        configured_shell,
                        effective_osc_title,
                    ))
                } else {
                    None
                };
                Some((label, win_title, cwd))
            } else {
                None
            };

            if let Some((mut label, win_title, cwd)) = computed {
                if tab.has_unseen_output {
                    label.insert_str(0, "• ");
                }
                if tab.title != label {
                    tab.title = label.clone();
                    any_tab_changed = true;
                }
                if let Some(win_title) = win_title {
                    let mut win_label = label;
                    if self.has_unseen_output && !win_label.starts_with("• ") {
                        win_label.insert_str(0, "• ");
                    }
                    let tooltip = cwd.unwrap_or_else(|| win_title.clone());
                    active_label = Some(win_label);
                    active_win_title = Some(win_title);
                    active_tooltip = Some(tooltip);
                }
            }
        }

        if any_tab_changed && !self.is_occluded {
            self.request_redraw();
        }

        let label = active_label?;
        let win_title = active_win_title?;
        let tooltip = active_tooltip?;

        if label == self.cached_tab_label
            && win_title == self.cached_window_title
            && tooltip == self.cached_tab_tooltip
        {
            return None;
        }
        self.cached_tab_label = label.clone();
        self.cached_window_title = win_title.clone();
        self.cached_tab_tooltip = tooltip.clone();
        Some((label, win_title, tooltip))
    }

    pub fn update_search_matches(&mut self) {
        self.search_matches = self
            .workspace
            .active_tab()
            .and_then(|t| t.active_terminal())
            .map(|term| term.grid().active().search(&self.search_query))
            .unwrap_or_default();

        if self.search_matches.is_empty() {
            self.active_search_idx = None;
        } else {
            let idx = self.search_matches.len() - 1;
            self.active_search_idx = Some(idx);
            let target_row = self.search_matches[idx].global_row;
            if let Some(tab) = self.workspace.active_tab_mut() {
                if let Some(term) = tab.active_terminal_mut() {
                    term.grid_mut()
                        .active_mut()
                        .scroll_to_global_row(target_row);
                }
            }
        }
    }

    pub fn next_search_match(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        let next = match self.active_search_idx {
            Some(i) => (i + 1) % self.search_matches.len(),
            None => 0,
        };
        self.active_search_idx = Some(next);
        let target_row = self.search_matches[next].global_row;
        if let Some(tab) = self.workspace.active_tab_mut() {
            if let Some(term) = tab.active_terminal_mut() {
                term.grid_mut()
                    .active_mut()
                    .scroll_to_global_row(target_row);
            }
        }
    }

    pub fn prev_search_match(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        let prev = match self.active_search_idx {
            Some(i) => {
                if i == 0 {
                    self.search_matches.len() - 1
                } else {
                    i - 1
                }
            }
            None => self.search_matches.len() - 1,
        };
        self.active_search_idx = Some(prev);
        let target_row = self.search_matches[prev].global_row;
        if let Some(tab) = self.workspace.active_tab_mut() {
            if let Some(term) = tab.active_terminal_mut() {
                term.grid_mut()
                    .active_mut()
                    .scroll_to_global_row(target_row);
            }
        }
    }
    pub fn update_ime_position(&mut self, tab_bar_h: f32, ime_preedit: &str) {
        if let Some(active_tab) = self.workspace.active_tab() {
            if let Some(terminal) = active_tab.active_terminal() {
                let pane_rects = self.workspace.compute_active_pane_rects_with_scale(
                    self.renderer.config.width as f32,
                    self.renderer.config.height as f32,
                    tab_bar_h,
                    self.renderer.scale_factor,
                );

                for (id, rect) in &pane_rects {
                    if *id == active_tab.active_pane_id {
                        let cell_w = self.renderer.cell_width();
                        let cell_h = self.renderer.cell_height();
                        let scale_f32 = self.renderer.scale_factor;

                        let (area_px, area_py, area_pw, area_ph) = if self.search_open {
                            let count_str = if self.search_matches.is_empty() {
                                "0/0".to_string()
                            } else {
                                format!(
                                    "{}/{}",
                                    self.active_search_idx.unwrap_or(0) + 1,
                                    self.search_matches.len()
                                )
                            };
                            let label = if ime_preedit.is_empty() {
                                format!("Find: {}▏  ({})", self.search_query, count_str)
                            } else {
                                format!(
                                    "Find: {}[{}]▏  ({})",
                                    self.search_query, ime_preedit, count_str
                                )
                            };
                            let bar_w = (self.renderer.measure_text_width(&label, false)
                                + 24.0 * scale_f32)
                                .clamp(
                                    220.0 * scale_f32,
                                    (rect.width - 24.0 * scale_f32).max(120.0),
                                );
                            let bar_h = cell_h + 12.0 * scale_f32;
                            let bar_x =
                                (rect.x + rect.width - bar_w - 12.0 * scale_f32).max(rect.x + 4.0);
                            let bar_y = rect.y + 8.0 * scale_f32;
                            (bar_x, bar_y, bar_w, bar_h)
                        } else {
                            let buf = terminal.grid().active();
                            let cursor = &buf.cursor;
                            let cursor_px =
                                rect.x + self.renderer.padding_x + (cursor.col as f32 * cell_w);
                            let cursor_py =
                                rect.y + self.renderer.padding_y + (cursor.row as f32 * cell_h);

                            if let Some((start_col, end_col)) =
                                skterm_render::PreeditOverlayLayout::compute_grid_cols(
                                    ime_preedit,
                                    cursor.col,
                                    buf.cols,
                                )
                            {
                                let start_x =
                                    rect.x + self.renderer.padding_x + (start_col as f32 * cell_w);
                                let box_w = ((end_col - start_col) as f32 * cell_w).max(cell_w);
                                (start_x, cursor_py, box_w, cell_h)
                            } else {
                                (cursor_px, cursor_py, cell_w, cell_h)
                            }
                        };

                        let scale = scale_f32 as f64;
                        let logical_pos =
                            LogicalPosition::new(area_px as f64 / scale, area_py as f64 / scale);
                        let logical_size =
                            LogicalSize::new(area_pw as f64 / scale, area_ph as f64 / scale);

                        let area_key = (
                            logical_pos.x.round() as i32,
                            logical_pos.y.round() as i32,
                            logical_size.width.round() as i32,
                            logical_size.height.round() as i32,
                        );
                        if self.last_ime_cursor_area == Some(area_key) {
                            break;
                        }
                        self.last_ime_cursor_area = Some(area_key);

                        self.window.set_ime_cursor_area(
                            Position::Logical(logical_pos),
                            Size::Logical(logical_size),
                        );
                        break;
                    }
                }
            }
        }
    }

    pub fn copy_to_clipboard(&self, clipboard: Option<&Arc<Mutex<Clipboard>>>) {
        if let Some(active_tab) = self.workspace.active_tab() {
            if let Some(terminal) = active_tab.active_terminal() {
                let text = terminal.grid().active().extract_selected_text();
                if !text.is_empty() {
                    if let Some(cb) = clipboard {
                        if let Ok(mut clip) = cb.lock() {
                            let _ = clip.set_text(text);
                            info!("Copied selected text to system clipboard");
                        }
                    }
                }
            }
        }
    }

    /// Both the PTY wakeup and the idle backstop must drain pending output.
    /// Report status changes to the caller so it can refresh the sidebar once.
    pub(super) fn poll_output(
        &mut self,
        active: bool,
        clipboard: Option<&Arc<Mutex<Clipboard>>>,
        policy: &str,
    ) -> bool {
        let outcome = PtyTiming::measure_poll(self.pty_timing.as_deref_mut(), || {
            self.workspace.poll_all_ptys()
        });
        self.apply_output(outcome, active, false, clipboard, policy)
    }

    /// Keyboard and IME commits take the fast path: poll only the input target
    /// for an immediate echo, then apply the same effects as a normal drain.
    pub(super) fn send_input(
        &mut self,
        bytes: &[u8],
        had_preedit: bool,
        clipboard: Option<&Arc<Mutex<Clipboard>>>,
        policy: &str,
    ) -> bool {
        let Some(tab) = self.workspace.active_tab_mut() else {
            return false;
        };
        let pane = tab.active_pane_id;
        let Some(term) = tab.active_terminal_mut() else {
            return false;
        };
        let scrolled = term.grid().active().scroll_offset != 0;
        term.grid_mut().active_mut().scroll_offset = 0;
        let failed =
            PtyTiming::write_input(self.pty_timing.as_deref_mut(), pane, term, bytes).is_err();
        std::thread::yield_now();
        let outcome = PtyTiming::measure_poll(self.pty_timing.as_deref_mut(), || {
            let any_output = term.poll_pty();
            PollOutcome {
                active_tab_dirty: any_output,
                any_output,
                program_status_changed: term.take_program_status_dirty(),
                ..PollOutcome::default()
            }
        });
        let recovered = self.recover_exhausted_occlusion_on_input();
        if failed {
            tracing::warn!("Terminal input write failed");
        }
        self.apply_output(
            outcome,
            true,
            recovered || had_preedit || scrolled,
            clipboard,
            policy,
        )
    }

    fn apply_output(
        &mut self,
        outcome: PollOutcome,
        active: bool,
        immediate: bool,
        clipboard: Option<&Arc<Mutex<Clipboard>>>,
        policy: &str,
    ) -> bool {
        if outcome.any_output {
            self.flush_osc52_clipboard(clipboard, policy);
            if !active {
                self.mark_unseen_output();
            }
        }
        if outcome.program_status_changed {
            self.last_tab_label_refresh = None;
        }
        if immediate {
            self.request_redraw();
        } else if outcome.needs_redraw() {
            self.request_output_redraw();
        }
        outcome.program_status_changed
    }

    pub fn flush_osc52_clipboard(
        &mut self,
        clipboard: Option<&Arc<Mutex<Clipboard>>>,
        osc52_policy: &str,
    ) {
        use skterm_core::{encode_base64_standard, ClipboardRequest};
        use winit::window::UserAttentionType;

        let policy = osc52_policy.trim().to_ascii_lowercase();
        let allow_write = policy != "disabled";
        let allow_read = policy == "read-write";

        let active_tab_idx = self.workspace.active_tab_idx;
        let is_window_focused = self.is_window_focused;
        let is_occluded = self.is_occluded;
        let mut toast_to_show: Option<(String, String)> = None;
        let mut attention_to_request: Option<Option<UserAttentionType>> = None;

        for (tab_idx, tab) in self.workspace.tabs.iter_mut().enumerate() {
            let is_active_tab = tab_idx == active_tab_idx;
            let active_pane_id = tab.active_pane_id;
            let zoomed_pane_id = tab.zoomed_pane_id;
            for id in tab.root.all_leaf_ids() {
                let is_active_pane = id == active_pane_id;
                let is_pane_visible = is_active_tab && zoomed_pane_id.is_none_or(|zid| zid == id);
                let Some(terminal) = tab.root.find_terminal_mut(id) else {
                    continue;
                };

                // 1. OSC 52 / OSC 1337 Clipboard requests
                let reqs = terminal.take_pending_clipboard_requests();
                for req in reqs {
                    match req {
                        ClipboardRequest::Write(text) if allow_write => {
                            if let Some(cb) = clipboard {
                                if let Ok(mut clip) = cb.lock() {
                                    let _ = clip.set_text(text);
                                    info!("Copied OSC 52 text to system clipboard");
                                }
                            }
                        }
                        ClipboardRequest::Clear if allow_write => {
                            if let Some(cb) = clipboard {
                                if let Ok(mut clip) = cb.lock() {
                                    let _ = clip.set_text(String::new());
                                    info!("Cleared system clipboard via OSC 52");
                                }
                            }
                        }
                        ClipboardRequest::Query {
                            selection,
                            bell_terminated,
                        } if allow_read => {
                            if let Some(cb) = clipboard {
                                if let Ok(mut clip) = cb.lock() {
                                    let text = clip.get_text().unwrap_or_default();
                                    let b64 = encode_base64_standard(text.as_bytes());
                                    let term = if bell_terminated { "\x07" } else { "\x1b\\" };
                                    let resp = format!("\x1b]52;{selection};{b64}{term}");
                                    let _ = terminal.write_to_pty(resp.as_bytes());
                                }
                            }
                        }
                        _ => {}
                    }
                }

                // 2. OSC 1337 RequestAttention
                if let Some(attn) = terminal.take_pending_user_attention() {
                    attention_to_request = Some(if attn {
                        Some(UserAttentionType::Informational)
                    } else {
                        None
                    });
                }

                // 3. Desktop Notifications (`OSC 9` / `OSC 99` / `OSC 777`)
                let notifs = terminal.take_pending_notifications();
                for notif in notifs {
                    let is_currently_viewed =
                        is_window_focused && !is_occluded && is_active_tab && is_active_pane;
                    let is_invisible = is_occluded || !is_pane_visible;

                    let should_deliver = if notif.force_when_focused {
                        true
                    } else if notif.only_when_invisible {
                        is_invisible
                    } else {
                        !is_currently_viewed
                    };

                    if should_deliver {
                        if !is_window_focused {
                            let kind = if notif.urgent {
                                UserAttentionType::Critical
                            } else {
                                UserAttentionType::Informational
                            };
                            attention_to_request = Some(Some(kind));
                        }
                        if self
                            .last_os_notification
                            .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
                        {
                            self.last_os_notification = Some(Instant::now());
                            dispatch_os_notification(notif.title.clone(), notif.body.clone());
                        }
                        toast_to_show = Some((notif.title, notif.body));
                    }
                }
            }
        }

        if let Some(attn) = attention_to_request {
            self.window.request_user_attention(attn);
        }
        if let Some((title, body)) = toast_to_show {
            self.active_toast = Some((title, body, Instant::now() + Duration::from_secs(4)));
            self.request_redraw();
        }
    }

    pub fn paste_from_clipboard(&mut self, clipboard: Option<&Arc<Mutex<Clipboard>>>) {
        if let Some(cb) = clipboard {
            if let Ok(mut clip) = cb.lock() {
                let text_to_paste = if let Ok(text) = clip.get_text() {
                    if !text.is_empty() {
                        Some(text)
                    } else {
                        None
                    }
                } else {
                    None
                };

                let final_text = if let Some(text) = text_to_paste {
                    Some(text)
                } else if let Ok(img_data) = clip.get_image() {
                    // Save clipboard image to system temp directory as PNG and paste file path
                    if let Some(rgba_img) = image::RgbaImage::from_raw(
                        img_data.width as u32,
                        img_data.height as u32,
                        img_data.bytes.into_owned(),
                    ) {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default();
                        let filename =
                            format!("clipboard-{}-{:08X}.png", now.as_secs(), now.subsec_nanos());
                        let temp_path = std::env::temp_dir().join(filename);
                        if rgba_img.save(&temp_path).is_ok() {
                            info!("Saved clipboard image to {:?}", temp_path);
                            Some(temp_path.to_string_lossy().into_owned())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };

                if let Some(text) = final_text {
                    let mut pasted = false;
                    if let Some(active_tab) = self.workspace.active_tab_mut() {
                        let pane = active_tab.active_pane_id;
                        if let Some(terminal) = active_tab.active_terminal_mut() {
                            terminal.grid_mut().active_mut().scroll_offset = 0;
                            let bracketed = terminal.state.bracketed_paste;
                            let payload = if bracketed {
                                format!("\x1b[200~{}\x1b[201~", text)
                            } else {
                                text
                            };
                            pasted = PtyTiming::write_input(
                                self.pty_timing.as_deref_mut(),
                                pane,
                                terminal,
                                payload.as_bytes(),
                            )
                            .is_ok();
                        }
                    }
                    if pasted {
                        self.request_redraw();
                    }
                }
            }
        }
    }

    /// Resolve `(mouse_x, mouse_y)` into `(pane_id, row, col, px_x, px_y)` where
    /// `(row, col)` are 0-based grid coordinates and `(px_x, px_y)` are 0-based
    /// physical pixel coordinates relative to the pane's terminal content origin.
    pub fn get_pane_hit_with_pixels(
        &self,
        mouse_x: f32,
        mouse_y: f32,
        tab_bar_h: f32,
    ) -> Option<(PaneId, usize, usize, usize, usize)> {
        let pane_rects = self.workspace.compute_active_pane_rects_with_scale(
            self.renderer.config.width as f32,
            self.renderer.config.height as f32,
            tab_bar_h,
            self.renderer.scale_factor,
        );

        let active_tab = self.workspace.active_tab();

        for (id, rect) in pane_rects {
            if rect.contains(mouse_x, mouse_y) {
                let cell_w = self.renderer.cell_width().max(1.0);
                let cell_h = self.renderer.cell_height().max(1.0);
                let pad_x = self.renderer.padding_x;
                let pad_y = self.renderer.padding_y;

                let rel_x = (mouse_x - rect.x - pad_x).max(0.0);
                let rel_y = (mouse_y - rect.y - pad_y).max(0.0);

                let mut col = (rel_x / cell_w).floor() as usize;
                let mut row = (rel_y / cell_h).floor() as usize;

                let (px_x, px_y) = if let Some(term) =
                    active_tab.and_then(|t| t.root.find_terminal(id))
                {
                    let buf = term.grid().active();
                    col = col.min(buf.cols.saturating_sub(1));
                    row = row.min(buf.rows.saturating_sub(1));
                    compute_pane_pixel_coords(
                        mouse_x, mouse_y, rect, pad_x, pad_y, cell_w, cell_h, buf.cols, buf.rows,
                    )
                } else {
                    (rel_x.floor() as usize, rel_y.floor() as usize)
                };

                return Some((id, row, col, px_x, px_y));
            }
        }
        None
    }

    pub fn get_pane_and_cell_at(
        &self,
        mouse_x: f32,
        mouse_y: f32,
        tab_bar_h: f32,
    ) -> Option<(PaneId, usize, usize)> {
        self.get_pane_hit_with_pixels(mouse_x, mouse_y, tab_bar_h)
            .map(|(id, row, col, _, _)| (id, row, col))
    }

    /// Resolve `(mouse_x, mouse_y)` clamped to `pane_id`'s bounds, returning
    /// `(row, col, px_x, px_y)` (all 0-based relative to the pane's content origin).
    pub fn get_pane_cell_and_pixel_clamped(
        &self,
        pane_id: PaneId,
        mouse_x: f32,
        mouse_y: f32,
        tab_bar_h: f32,
    ) -> Option<(usize, usize, usize, usize)> {
        let active_tab = self.workspace.active_tab()?;
        let term = active_tab.root.find_terminal(pane_id)?;
        let buf = term.grid().active();

        let pane_rects = self.workspace.compute_active_pane_rects_with_scale(
            self.renderer.config.width as f32,
            self.renderer.config.height as f32,
            tab_bar_h,
            self.renderer.scale_factor,
        );

        let (_, rect) = pane_rects.into_iter().find(|(id, _)| *id == pane_id)?;
        let cell_w = self.renderer.cell_width().max(1.0);
        let cell_h = self.renderer.cell_height().max(1.0);
        let pad_x = self.renderer.padding_x;
        let pad_y = self.renderer.padding_y;

        let rel_x = (mouse_x - rect.x - pad_x).max(0.0);
        let rel_y = (mouse_y - rect.y - pad_y).max(0.0);

        let col = ((rel_x / cell_w).floor() as usize).min(buf.cols.saturating_sub(1));
        let row = ((rel_y / cell_h).floor() as usize).min(buf.rows.saturating_sub(1));
        let (px_x, px_y) = compute_pane_pixel_coords(
            mouse_x, mouse_y, rect, pad_x, pad_y, cell_w, cell_h, buf.cols, buf.rows,
        );

        Some((row, col, px_x, px_y))
    }

    /// Resolve `(mouse_x, mouse_y)` into `(row, col)` clamped to `pane_id`'s bounds.
    pub fn get_pane_cell_clamped(
        &self,
        pane_id: PaneId,
        mouse_x: f32,
        mouse_y: f32,
        tab_bar_h: f32,
    ) -> Option<(usize, usize)> {
        self.get_pane_cell_and_pixel_clamped(pane_id, mouse_x, mouse_y, tab_bar_h)
            .map(|(row, col, _, _)| (row, col))
    }

    /// Resolve `(mouse_x, mouse_y)` into `(row, col)` clamped to the active pane's bounds,
    /// used while dragging a text selection so dragging past the right/bottom edge still
    /// selects to the end of wrapped lines.
    pub fn get_active_pane_cell_clamped(
        &self,
        mouse_x: f32,
        mouse_y: f32,
        tab_bar_h: f32,
    ) -> Option<(usize, usize)> {
        let active_pane_id = self.workspace.active_tab()?.active_pane_id;
        self.get_pane_cell_clamped(active_pane_id, mouse_x, mouse_y, tab_bar_h)
    }

    pub fn sync_all_pane_sizes(&mut self, tab_bar_h: f32) {
        self.workspace.sync_pane_sizes_with_scale(
            self.renderer.config.width as f32,
            self.renderer.config.height as f32,
            self.renderer.cell_width(),
            self.renderer.cell_height(),
            self.renderer.padding_x,
            self.renderer.padding_y,
            tab_bar_h,
            self.renderer.scale_factor,
        );
    }

    /// Geometry of the global agents panel for this window, or `None` when it is
    /// closed. Every hit-test goes through here so the clickable regions are the
    /// ones the renderer actually drew.
    pub fn agent_panel_layout(&self, tab_bar_h: f32) -> Option<AgentPanelLayout> {
        if !self.workspace.sidebar_open {
            return None;
        }
        let scale = self.renderer.scale_factor;
        Some(AgentPanelLayout::new(
            self.renderer.config.width as f32,
            self.renderer.config.height as f32,
            tab_bar_h,
            self.workspace.sidebar_width * scale,
            scale,
        ))
    }

    pub fn top_right_buttons(&self, tab_bar_h: f32) -> TopRightButtons {
        let scale = self.renderer.scale_factor;
        let reserved_right = if self.workspace.sidebar_open {
            AgentPanelLayout::reserved_width(self.workspace.sidebar_width * scale, scale)
        } else {
            0.0
        };
        let main_w = (self.renderer.config.width as f32 - reserved_right).max(0.0);
        TopRightButtons::compute(main_w, tab_bar_h, scale)
    }

    pub fn get_menu_button_rect(&self, tab_bar_h: f32) -> (f32, f32, f32, f32) {
        let scale = self.renderer.scale_factor;
        let tabs_len = self.workspace.tabs.len();
        let reserved_right = if self.workspace.sidebar_open {
            AgentPanelLayout::reserved_width(self.workspace.sidebar_width * scale, scale)
        } else {
            0.0
        };
        let main_w = (self.renderer.config.width as f32 - reserved_right).max(0.0);
        let base_x = 8.0 * scale;
        let start_x = base_x;
        let plus_btn_w = 24.0 * scale;
        let menu_btn_w = 20.0 * scale;
        let right_btns_w = TopRightButtons::reserved_width(scale);
        let tab_gap = 4.0 * scale;
        let avail_w =
            (main_w - start_x - plus_btn_w - menu_btn_w - right_btns_w - 16.0 * scale).max(80.0);
        let total_gaps = (tabs_len.saturating_sub(1) as f32) * tab_gap;
        let tab_w = ((avail_w - total_gaps) / tabs_len as f32).clamp(75.0 * scale, 190.0 * scale);
        let tab_h = (tab_bar_h - 8.0 * scale).max(18.0);
        let tab_y = (tab_bar_h - tab_h) / 2.0;

        let last_tab_right = start_x + (tabs_len as f32 * (tab_w + tab_gap));
        let plus_btn_x = last_tab_right + 2.0 * scale;
        let plus_btn_y = tab_y + (tab_h - plus_btn_w) / 2.0;

        let menu_btn_x = plus_btn_x + plus_btn_w + 2.0 * scale;
        let menu_btn_y = plus_btn_y;
        (menu_btn_x, menu_btn_y, menu_btn_w, plus_btn_w)
    }

    pub fn get_dropdown_menu_x(&self, tab_bar_h: f32, menu_w: f32) -> f32 {
        let scale = self.renderer.scale_factor;
        if tab_bar_h <= 0.0 {
            let btns = self.top_right_buttons(0.0);
            let max_x = self.renderer.config.width as f32 - menu_w - 4.0 * scale;
            let prefs_right = btns.prefs_btn[0] + btns.prefs_btn[2];
            return (prefs_right - menu_w).clamp(4.0 * scale, max_x.max(4.0 * scale));
        }
        let (btn_x, _, btn_w, _) = self.get_menu_button_rect(tab_bar_h);
        let max_x = self.renderer.config.width as f32 - menu_w - 4.0 * scale;
        (btn_x + btn_w / 2.0 - menu_w / 2.0).clamp(4.0 * scale, max_x.max(4.0 * scale))
    }
}

/// Compute 0-based physical pixel coordinates `(px_x, px_y)` relative to a pane's terminal
/// content origin `(rect.x + pad_x, rect.y + pad_y)`, clamped to the pane's active cell grid
/// pixel dimensions `[0, cols * cell_w - 1]` × `[0, rows * cell_h - 1]` for DEC Mode `?1016`
/// (SGR-Pixels) mouse reporting.
#[allow(clippy::too_many_arguments)]
pub fn compute_pane_pixel_coords(
    mouse_x: f32,
    mouse_y: f32,
    rect: Rect,
    pad_x: f32,
    pad_y: f32,
    cell_w: f32,
    cell_h: f32,
    cols: usize,
    rows: usize,
) -> (usize, usize) {
    let max_px_x = ((cols.max(1) as f32) * cell_w.max(1.0)).round().max(1.0) as usize - 1;
    let max_px_y = ((rows.max(1) as f32) * cell_h.max(1.0)).round().max(1.0) as usize - 1;
    let px_x = ((mouse_x - rect.x - pad_x).max(0.0).floor() as usize).min(max_px_x);
    let px_y = ((mouse_y - rect.y - pad_y).max(0.0).floor() as usize).min(max_px_y);
    (px_x, px_y)
}

/// Deliver a non-blocking native OS desktop notification using safe positional argv passing
/// (immune to AppleScript / shell injection).
fn dispatch_os_notification(title: String, body: String) {
    let _ = std::thread::Builder::new()
        .name("skterm-notify".to_string())
        .spawn(move || {
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("/usr/bin/osascript")
                    .args([
                        "-e",
                        "on run argv",
                        "-e",
                        "display notification (item 2 of argv) with title (item 1 of argv)",
                        "-e",
                        "end run",
                        "--",
                        &title,
                        &body,
                    ])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("notify-send")
                    .args(["-a", "skTerm", "--", &title, &body])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
            #[cfg(not(any(target_os = "macos", target_os = "linux")))]
            {
                let _ = (title, body);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_pane_pixel_coords_uses_content_origin_and_clamps() {
        let rect = Rect::new(100.0, 50.0, 740.0, 460.0);
        // Content origin is (100 + 10, 50 + 8) = (110, 58); 80x24 cells of 9x18 => 720x432 px (max 719, 431)
        assert_eq!(
            compute_pane_pixel_coords(110.0, 58.0, rect, 10.0, 8.0, 9.0, 18.0, 80, 24),
            (0, 0)
        );
        // Inside left/top padding clamps to (0, 0)
        assert_eq!(
            compute_pane_pixel_coords(102.0, 52.0, rect, 10.0, 8.0, 9.0, 18.0, 80, 24),
            (0, 0)
        );
        // Arbitrary interior point
        assert_eq!(
            compute_pane_pixel_coords(235.7, 158.9, rect, 10.0, 8.0, 9.0, 18.0, 80, 24),
            (125, 100)
        );
        // Beyond bottom-right edge clamps to (719, 431)
        assert_eq!(
            compute_pane_pixel_coords(999.0, 999.0, rect, 10.0, 8.0, 9.0, 18.0, 80, 24),
            (719, 431)
        );
    }

    #[test]
    fn spurious_surface_occlusion_retries_with_bounded_backoff_and_recovers() {
        let t0 = Instant::now();
        let mut is_occluded = false;
        let mut retries = 0u8;
        let mut retry_at = None;

        // Visible window (!os_occluded): first 5 retries at 16ms, next 5 at 50ms,
        // final 10 at 100ms, then bounded stop (no infinite spin).
        let mut now = t0;
        for i in 0..MAX_OCCLUSION_RETRIES {
            let expected_ms = match i {
                0..5 => 16,
                5..10 => 50,
                _ => 100,
            };
            let due = schedule_surface_occlusion_retry(
                &mut is_occluded,
                false,
                false,
                &mut retries,
                &mut retry_at,
                now,
            );
            assert!(is_occluded);
            assert_eq!(retries, i + 1);
            let expected_due = now + Duration::from_millis(expected_ms);
            assert_eq!(due, Some(expected_due));
            assert_eq!(retry_at, Some(expected_due));

            // Before deadline -> still occluded, returns WakeAt(due).
            assert_eq!(
                poll_surface_occlusion_retry(
                    &mut is_occluded,
                    &mut retry_at,
                    now + Duration::from_millis(expected_ms - 1),
                ),
                OcclusionRetryPoll::WakeAt(expected_due)
            );
            assert!(is_occluded);

            // At deadline -> un-occludes and requests retry.
            assert_eq!(
                poll_surface_occlusion_retry(&mut is_occluded, &mut retry_at, expected_due),
                OcclusionRetryPoll::RetryNow
            );
            assert!(!is_occluded);
            assert_eq!(retry_at, None);
            now = expected_due;
        }

        // 21st consecutive occlusion stops scheduling retries so a truly hidden
        // window whose OS occlusion event was missed cannot spin forever.
        let exhausted = schedule_surface_occlusion_retry(
            &mut is_occluded,
            false,
            false,
            &mut retries,
            &mut retry_at,
            now,
        );
        assert!(is_occluded);
        assert_eq!(exhausted, None);
        assert_eq!(retry_at, None);
        assert_eq!(retries, MAX_OCCLUSION_RETRIES);
        assert_eq!(
            poll_surface_occlusion_retry(&mut is_occluded, &mut retry_at, now),
            OcclusionRetryPoll::Idle
        );
    }

    #[test]
    fn true_os_occlusion_on_unfocused_window_never_spins() {
        let t0 = Instant::now();
        let mut is_occluded = true;
        let mut retries = 0u8;
        let mut retry_at = None;

        // os_occluded = true, is_window_focused = false -> zero retries.
        let due = schedule_surface_occlusion_retry(
            &mut is_occluded,
            true,
            false,
            &mut retries,
            &mut retry_at,
            t0,
        );
        assert!(is_occluded);
        assert_eq!(due, None);
        assert_eq!(retry_at, None);
        assert_eq!(retries, 0);

        // If the window still holds keyboard focus (os_occluded stale/spurious),
        // bounded recovery DOES schedule a retry.
        let due_focused = schedule_surface_occlusion_retry(
            &mut is_occluded,
            true,
            true,
            &mut retries,
            &mut retry_at,
            t0,
        );
        assert_eq!(due_focused, Some(t0 + Duration::from_millis(16)));
        assert_eq!(retries, 1);
    }

    #[test]
    fn compute_needs_immediate_redraw_honors_occlusion_queue_and_sync_gates() {
        // Occluded window never wakes immediately even when redraw is queued or grid is dirty.
        assert!(!compute_needs_immediate_redraw(
            true, true, false, false, true
        ));

        // Queued redraw wakes immediately even if grid is clean or pacer/sync would otherwise defer.
        assert!(compute_needs_immediate_redraw(
            false, true, true, true, false
        ));

        // Dirty visible pane wakes immediately when not occluded, not deferred by ?2026, not paced.
        assert!(compute_needs_immediate_redraw(
            false, false, false, false, true
        ));

        // Suppressed when deferred by ?2026 or waiting on a FramePacer deadline.
        assert!(!compute_needs_immediate_redraw(
            false, false, true, false, true
        ));
        assert!(!compute_needs_immediate_redraw(
            false, false, false, true, true
        ));

        // Clean idle window does not wake.
        assert!(!compute_needs_immediate_redraw(
            false, false, false, false, false
        ));
    }

    #[test]
    fn flush_paced_redraw_releases_dirty_sibling_while_preserving_sync_timeout() {
        let mut ws = Workspace::new_headless(24, 80);
        let tab = ws.active_tab_mut().unwrap();
        let pane1 = tab.active_pane_id;
        let pane2 = 2;
        let mut sibling = Some(skterm_core::Terminal::new_headless(24, 80, 100));
        assert!(tab
            .root
            .split_pane(pane1, SplitDirection::Horizontal, pane2, &mut sibling, 1));
        tab.root
            .find_terminal_mut(pane1)
            .unwrap()
            .grid_mut()
            .clear_dirty();
        tab.root
            .find_terminal_mut(pane2)
            .unwrap()
            .grid_mut()
            .clear_dirty();

        let t0 = Instant::now();
        let hz60 = Duration::from_nanos(16_666_666);
        let mut pacer = FramePacer::new(hz60, t0);

        // Pane 1 starts a ?2026 batch at t0; Pane 2 produces burst output at t0 + 2ms (paced).
        {
            let p1 = tab.root.find_terminal_mut(pane1).unwrap();
            p1.feed_bytes(b"\x1b[?2026hagent thinking");
            p1.state.synchronized_output_since = Some(t0);
        }
        tab.root
            .find_terminal_mut(pane2)
            .unwrap()
            .feed_bytes(b"p10k option");
        assert!(!pacer.on_output(t0 + Duration::from_millis(2)));

        // At +5ms: pacer deadline (~16.67ms) wins over 1000ms sync timeout.
        let (redraw_early, due_early) =
            flush_paced_redraw_state(false, Some(tab), &mut pacer, t0 + Duration::from_millis(5));
        assert!(!redraw_early);
        assert_eq!(due_early, Some(t0 + hz60));

        // At +17ms: sibling's paced frame is released immediately, while still
        // returning Pane 1's 1000ms sync timeout deadline so it cannot leak.
        let (redraw_due, due_sync) =
            flush_paced_redraw_state(false, Some(tab), &mut pacer, t0 + Duration::from_millis(17));
        assert!(redraw_due);
        assert_eq!(due_sync, Some(t0 + Duration::from_secs(1)));

        // After presenting Pane 2 (clearing its dirty flag), Pane 1's ?2026 defers until timeout.
        tab.root
            .find_terminal_mut(pane2)
            .unwrap()
            .grid_mut()
            .clear_dirty();
        pacer.on_frame_start(t0 + Duration::from_millis(17));
        let (redraw_held, due_held) =
            flush_paced_redraw_state(false, Some(tab), &mut pacer, t0 + Duration::from_millis(50));
        assert!(!redraw_held);
        assert_eq!(due_held, Some(t0 + Duration::from_secs(1)));

        // At +1000ms: ?2026 timeout expires and releases the final frame.
        let (redraw_expired, due_after) =
            flush_paced_redraw_state(false, Some(tab), &mut pacer, t0 + Duration::from_secs(1));
        assert!(redraw_expired);
        assert_eq!(due_after, None);
    }

    #[test]
    fn occluded_session_suppresses_output_redraws_and_pacer_timers() {
        let mut ws = Workspace::new_headless(24, 80);
        let tab = ws.active_tab_mut().unwrap();
        let t0 = Instant::now();
        let hz60 = Duration::from_nanos(16_666_666);
        let mut pacer = FramePacer::new(hz60, t0);

        // Even well past the refresh interval, occluded output must NOT trigger
        // a redraw or mutate pacer pending state (prevents hidden-window CPU spin
        // and prevents burning transient-occlusion backoff retries early).
        assert!(!request_output_redraw_state(
            true,
            Some(tab),
            &mut pacer,
            t0 + Duration::from_secs(1),
        ));
        assert!(!pacer.is_pending());

        // Even if pacer had a deferred frame or a pane is in ?2026, flush_paced_redraw
        // while occluded neither emits a redraw nor arms any timer.
        pacer.defer();
        {
            let term = tab.active_terminal_mut().unwrap();
            term.feed_bytes(b"\x1b[?2026hhidden");
            term.state.synchronized_output_since = Some(t0);
        }
        assert_eq!(
            flush_paced_redraw_state(true, Some(tab), &mut pacer, t0 + Duration::from_millis(5)),
            (false, None)
        );
        assert_eq!(
            flush_paced_redraw_state(true, Some(tab), &mut pacer, t0 + Duration::from_secs(2)),
            (false, None)
        );
    }

    #[test]
    fn exhausted_occlusion_recovers_on_keyboard_input_without_disturbing_backoff() {
        // Not occluded -> nothing to recover.
        assert!(!should_recover_exhausted_occlusion_on_input(
            false, false, true, false
        ));
        // Active retry timer scheduled -> do NOT disturb backoff schedule.
        assert!(!should_recover_exhausted_occlusion_on_input(
            true, false, true, true
        ));
        // Truly OS-occluded unfocused window -> do NOT recover.
        assert!(!should_recover_exhausted_occlusion_on_input(
            true, true, false, false
        ));
        // Exhausted retries on visible (!os_occluded) or focused window -> recover.
        assert!(should_recover_exhausted_occlusion_on_input(
            true, false, false, false
        ));
        assert!(should_recover_exhausted_occlusion_on_input(
            true, true, true, false
        ));
    }
}
