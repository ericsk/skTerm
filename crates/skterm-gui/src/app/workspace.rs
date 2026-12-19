//! Workspace operations shared by shortcuts, menus, and pointer gestures.

use super::{App, TerminalSession};
use crate::layout::{PaneId, SplitDirection, Workspace};
use skterm_core::{PtySpawnOptions, Terminal};
use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

pub(super) enum CloseTarget {
    ActivePane,
    Tab(usize),
}

impl TerminalSession {
    pub(super) fn tab_bar_height(&self, style: &str) -> f32 {
        super::compute_tab_bar_height(style, self.workspace.tabs.len(), self.renderer.scale_factor)
    }

    /// Only visible panes are resized. Recompute the height *after* a tab is
    /// added or removed, and always use this window's monitor and tab count.
    pub(super) fn finish_workspace_change(&mut self, style: &str) {
        self.sync_all_pane_sizes(self.tab_bar_height(style));
        self.sync_focus_events();
        self.last_tab_label_refresh = None;
        if self.search_open {
            self.update_search_matches();
        }
        self.request_redraw();
    }

    fn show_terminal_error(&mut self, message: &str) {
        self.active_toast = Some((
            "skTerm".into(),
            message.into(),
            Instant::now() + Duration::from_secs(4),
        ));
        self.request_redraw();
    }
}

impl App {
    pub(super) fn navigate(&mut self, id: WindowId, change: impl FnOnce(&mut Workspace)) {
        if let Some(session) = self.sessions.get_mut(&id) {
            change(&mut session.workspace);
            session
                .finish_workspace_change(&self.config_manager.current_config.window.tab_bar_style);
        }
    }

    pub(super) fn open_tab(&mut self, id: WindowId, options: PtySpawnOptions) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let config = &self.config_manager.current_config;
        match session.workspace.new_tab_with_options(
            24,
            80,
            config.terminal.scrollback_lines,
            options,
        ) {
            Ok(_) => session.finish_workspace_change(&config.window.tab_bar_style),
            Err(_) => session.show_terminal_error(crate::i18n::tr().terminal_create_failed),
        }
    }

    pub(super) fn close_workspace_item(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        target: CloseTarget,
    ) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let empty = match target {
            CloseTarget::ActivePane => session.workspace.close_active_pane(),
            CloseTarget::Tab(idx) => session.workspace.close_tab_at(idx),
        };
        if empty {
            self.handle_close_requested(event_loop, id);
        } else {
            session
                .finish_workspace_change(&self.config_manager.current_config.window.tab_bar_style);
        }
    }

    pub(super) fn split_pane(
        &mut self,
        id: WindowId,
        direction: SplitDirection,
        command: Option<&[u8]>,
    ) {
        let options = self.pty_options_for(Some(id));
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let config = &self.config_manager.current_config;
        let created = session.workspace.split_active_pane(
            direction,
            24,
            80,
            config.terminal.scrollback_lines,
            options,
        );
        if created.is_ok() {
            session.finish_workspace_change(&config.window.tab_bar_style);
        }
        if let Err(message) = initialize_split(&session.workspace, created, |term| {
            if let Some(bytes) = command {
                term.write_to_pty(bytes)?;
            }
            Ok(())
        }) {
            session.show_terminal_error(message);
        }
    }
}

/// Never fall back to the previously active shell when a split failed.
fn initialize_split(
    workspace: &Workspace,
    created: anyhow::Result<PaneId>,
    initialize: impl FnOnce(&Terminal) -> anyhow::Result<()>,
) -> Result<(), &'static str> {
    let pane = created
        .ok()
        .and_then(|id| workspace.active_tab()?.root.find_terminal(id))
        .ok_or_else(|| crate::i18n::tr().terminal_create_failed)?;
    initialize(pane).map_err(|_| crate::i18n::tr().terminal_write_failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_split_never_writes_to_the_original_pane() {
        let ws = Workspace::new_headless(24, 80);
        let mut writes = 0;
        for result in [Err(anyhow::anyhow!("spawn failed")), Ok(99)] {
            assert!(initialize_split(&ws, result, |_| {
                writes += 1;
                Ok(())
            })
            .is_err());
        }
        assert_eq!(writes, 0);
    }

    #[test]
    fn initialize_only_the_exact_pane_returned_by_split() {
        let mut ws = Workspace::new_headless(24, 80);
        let tab = ws.active_tab_mut().unwrap();
        let mut sibling = Some(Terminal::new_headless(24, 80, 100));
        assert!(tab
            .root
            .split_pane(1, SplitDirection::Horizontal, 2, &mut sibling, 1));
        let mut writes = 0;
        initialize_split(&ws, Ok(2), |term| {
            assert!(std::ptr::eq(
                term,
                ws.tabs[0].root.find_terminal(2).unwrap()
            ));
            writes += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(writes, 1);
    }
}
