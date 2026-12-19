//! Binary Space Partitioning (BSP) tree for split panes, tabs, and multi-terminal management.

// Preserve the existing import paths for callers of the workspace API.
pub use crate::agent_discovery::{
    default_new_agent_command, osc7501_app_to_agent_name, ProcessTreeCache,
};
use skterm_core::{CursorShape, PtySpawnOptions, Terminal};

/// Unique identifier for a split pane.
pub type PaneId = u32;
/// Unique identifier for a tab.
pub type TabId = u32;

/// Rectangle in physical pixels representing a pane or layout region.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= (self.x + self.width) && py >= self.y && py <= (self.y + self.height)
    }
}

/// Split Direction: Horizontal (Left/Right) or Vertical (Top/Bottom).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    Horizontal, // Split into Left and Right
    Vertical,   // Split into Top and Bottom
}

/// Information about a draggable splitter bar between two pane regions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitterBar {
    pub split_id: u32,
    pub direction: SplitDirection,
    pub bar_rect: Rect,
    pub parent_rect: Rect,
    pub ratio: f32,
}

/// Node in the Binary Space Partitioning (BSP) pane tree.
#[allow(clippy::large_enum_variant)]
pub enum PaneNode {
    Leaf {
        id: PaneId,
        terminal: Terminal,
    },
    Split {
        id: u32,
        direction: SplitDirection,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

impl PaneNode {
    pub fn find_terminal(&self, target_id: PaneId) -> Option<&Terminal> {
        match self {
            PaneNode::Leaf { id, terminal } => {
                if *id == target_id {
                    Some(terminal)
                } else {
                    None
                }
            }
            PaneNode::Split { first, second, .. } => first
                .find_terminal(target_id)
                .or_else(|| second.find_terminal(target_id)),
        }
    }

    pub fn find_terminal_mut(&mut self, target_id: PaneId) -> Option<&mut Terminal> {
        match self {
            PaneNode::Leaf { id, terminal } => {
                if *id == target_id {
                    Some(terminal)
                } else {
                    None
                }
            }
            PaneNode::Split { first, second, .. } => {
                if let Some(t) = first.find_terminal_mut(target_id) {
                    Some(t)
                } else {
                    second.find_terminal_mut(target_id)
                }
            }
        }
    }

    pub fn all_leaf_ids(&self) -> Vec<PaneId> {
        let mut ids = Vec::new();
        self.collect_leaf_ids(&mut ids);
        ids
    }

    pub fn collect_leaves<'a>(&'a self, out: &mut Vec<(PaneId, &'a Terminal)>) {
        match self {
            PaneNode::Leaf { id, terminal } => out.push((*id, terminal)),
            PaneNode::Split { first, second, .. } => {
                first.collect_leaves(out);
                second.collect_leaves(out);
            }
        }
    }

    fn collect_leaf_ids(&self, out: &mut Vec<PaneId>) {
        match self {
            PaneNode::Leaf { id, .. } => out.push(*id),
            PaneNode::Split { first, second, .. } => {
                first.collect_leaf_ids(out);
                second.collect_leaf_ids(out);
            }
        }
    }

    pub fn find_dead_panes(&self) -> Vec<PaneId> {
        let mut dead = Vec::new();
        self.collect_dead_panes(&mut dead);
        dead
    }

    /// Whether any leaf in this subtree has a dead child process.
    ///
    /// Short-circuits and allocates nothing, unlike `find_dead_panes().is_empty()`.
    /// This is polled frequently, so the "nothing died" answer must be cheap.
    pub fn any_dead(&self) -> bool {
        match self {
            PaneNode::Leaf { terminal, .. } => !terminal.is_child_alive(),
            PaneNode::Split { first, second, .. } => first.any_dead() || second.any_dead(),
        }
    }

    fn collect_dead_panes(&self, out: &mut Vec<PaneId>) {
        match self {
            PaneNode::Leaf { id, terminal } => {
                if !terminal.is_child_alive() {
                    out.push(*id);
                }
            }
            PaneNode::Split { first, second, .. } => {
                first.collect_dead_panes(out);
                second.collect_dead_panes(out);
            }
        }
    }

    /// Splits the pane identified by `target_id`.
    ///
    /// `new_terminal` is passed as `&mut Option<Terminal>` so that ownership of the
    /// (PTY-backed) terminal is transferred exactly once, at the matching leaf. Passing
    /// it by value would require cloning it down every recursion branch, and `Terminal`
    /// cannot be meaningfully cloned because it owns a PTY.
    pub fn split_pane(
        &mut self,
        target_id: PaneId,
        direction: SplitDirection,
        new_id: PaneId,
        new_terminal: &mut Option<Terminal>,
        split_id: u32,
    ) -> bool {
        match self {
            PaneNode::Leaf { id, terminal } => {
                if *id == target_id {
                    let Some(new_terminal) = new_terminal.take() else {
                        // Already consumed by an earlier branch; nothing left to install.
                        return false;
                    };
                    let old_id = *id;
                    let old_terminal = std::mem::replace(terminal, Terminal::new_headless(1, 1, 0));

                    *self = PaneNode::Split {
                        id: split_id,
                        direction,
                        ratio: 0.5,
                        first: Box::new(PaneNode::Leaf {
                            id: old_id,
                            terminal: old_terminal,
                        }),
                        second: Box::new(PaneNode::Leaf {
                            id: new_id,
                            terminal: new_terminal,
                        }),
                    };
                    true
                } else {
                    false
                }
            }
            PaneNode::Split { first, second, .. } => {
                first.split_pane(target_id, direction, new_id, new_terminal, split_id)
                    || second.split_pane(target_id, direction, new_id, new_terminal, split_id)
            }
        }
    }

    pub fn close_pane(self, target_id: PaneId) -> (Option<Box<PaneNode>>, bool) {
        match self {
            PaneNode::Leaf { id, .. } => {
                if id == target_id {
                    (None, true)
                } else {
                    (Some(Box::new(self)), false)
                }
            }
            PaneNode::Split {
                id,
                direction,
                ratio,
                first,
                second,
            } => {
                let (new_first, closed_first) = first.close_pane(target_id);
                if closed_first {
                    if let Some(f) = new_first {
                        (
                            Some(Box::new(PaneNode::Split {
                                id,
                                direction,
                                ratio,
                                first: f,
                                second,
                            })),
                            true,
                        )
                    } else {
                        (Some(second), true)
                    }
                } else {
                    let (new_second, closed_second) = second.close_pane(target_id);
                    if closed_second {
                        if let Some(s) = new_second {
                            (
                                Some(Box::new(PaneNode::Split {
                                    id,
                                    direction,
                                    ratio,
                                    first: new_first.unwrap(),
                                    second: s,
                                })),
                                true,
                            )
                        } else {
                            (Some(new_first.unwrap()), true)
                        }
                    } else {
                        (
                            Some(Box::new(PaneNode::Split {
                                id,
                                direction,
                                ratio,
                                first: new_first.unwrap(),
                                second: new_second.unwrap(),
                            })),
                            false,
                        )
                    }
                }
            }
        }
    }

    pub fn compute_layout(&self, rect: Rect, out: &mut Vec<(PaneId, Rect)>) {
        match self {
            PaneNode::Leaf { id, .. } => {
                out.push((*id, rect));
            }
            PaneNode::Split {
                direction,
                ratio,
                first,
                second,
                ..
            } => {
                let sep_size = 2.0;
                match direction {
                    SplitDirection::Horizontal => {
                        let w1 = ((rect.width - sep_size) * ratio).floor().max(10.0);
                        let w2 = (rect.width - w1 - sep_size).max(10.0);
                        let r1 = Rect::new(rect.x, rect.y, w1, rect.height);
                        let r2 = Rect::new(rect.x + w1 + sep_size, rect.y, w2, rect.height);
                        first.compute_layout(r1, out);
                        second.compute_layout(r2, out);
                    }
                    SplitDirection::Vertical => {
                        let h1 = ((rect.height - sep_size) * ratio).floor().max(10.0);
                        let h2 = (rect.height - h1 - sep_size).max(10.0);
                        let r1 = Rect::new(rect.x, rect.y, rect.width, h1);
                        let r2 = Rect::new(rect.x, rect.y + h1 + sep_size, rect.width, h2);
                        first.compute_layout(r1, out);
                        second.compute_layout(r2, out);
                    }
                }
            }
        }
    }

    pub fn compute_splitters(&self, rect: Rect, out: &mut Vec<SplitterBar>) {
        if let PaneNode::Split {
            id,
            direction,
            ratio,
            first,
            second,
        } = self
        {
            let sep_size = 2.0;
            match direction {
                SplitDirection::Horizontal => {
                    let w1 = ((rect.width - sep_size) * ratio).floor().max(10.0);
                    let w2 = (rect.width - w1 - sep_size).max(10.0);
                    let bar_rect = Rect::new(rect.x + w1, rect.y, sep_size, rect.height);
                    out.push(SplitterBar {
                        split_id: *id,
                        direction: *direction,
                        bar_rect,
                        parent_rect: rect,
                        ratio: *ratio,
                    });
                    let r1 = Rect::new(rect.x, rect.y, w1, rect.height);
                    let r2 = Rect::new(rect.x + w1 + sep_size, rect.y, w2, rect.height);
                    first.compute_splitters(r1, out);
                    second.compute_splitters(r2, out);
                }
                SplitDirection::Vertical => {
                    let h1 = ((rect.height - sep_size) * ratio).floor().max(10.0);
                    let h2 = (rect.height - h1 - sep_size).max(10.0);
                    let bar_rect = Rect::new(rect.x, rect.y + h1, rect.width, sep_size);
                    out.push(SplitterBar {
                        split_id: *id,
                        direction: *direction,
                        bar_rect,
                        parent_rect: rect,
                        ratio: *ratio,
                    });
                    let r1 = Rect::new(rect.x, rect.y, rect.width, h1);
                    let r2 = Rect::new(rect.x, rect.y + h1 + sep_size, rect.width, h2);
                    first.compute_splitters(r1, out);
                    second.compute_splitters(r2, out);
                }
            }
        }
    }

    pub fn set_split_ratio(&mut self, target_id: u32, new_ratio: f32) -> bool {
        match self {
            PaneNode::Leaf { .. } => false,
            PaneNode::Split {
                id,
                ratio,
                first,
                second,
                ..
            } => {
                if *id == target_id {
                    *ratio = new_ratio.clamp(0.05, 0.95);
                    true
                } else {
                    first.set_split_ratio(target_id, new_ratio)
                        || second.set_split_ratio(target_id, new_ratio)
                }
            }
        }
    }

    pub fn equalize_ratios(&mut self) {
        if let PaneNode::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            *ratio = 0.5;
            first.equalize_ratios();
            second.equalize_ratios();
        }
    }

    pub fn adjust_pane_ratio(&mut self, target_pane_id: PaneId, delta: f32) -> bool {
        match self {
            PaneNode::Leaf { .. } => false,
            PaneNode::Split {
                ratio,
                first,
                second,
                ..
            } => {
                let in_first = first.all_leaf_ids().contains(&target_pane_id);
                let in_second = second.all_leaf_ids().contains(&target_pane_id);

                if in_first && in_second {
                    first.adjust_pane_ratio(target_pane_id, delta)
                        || second.adjust_pane_ratio(target_pane_id, delta)
                } else if in_first {
                    if first.adjust_pane_ratio(target_pane_id, delta) {
                        true
                    } else {
                        *ratio = (*ratio + delta).clamp(0.05, 0.95);
                        true
                    }
                } else if in_second {
                    if second.adjust_pane_ratio(target_pane_id, delta) {
                        true
                    } else {
                        *ratio = (*ratio - delta).clamp(0.05, 0.95);
                        true
                    }
                } else {
                    false
                }
            }
        }
    }

    pub fn poll_all_ptys(&mut self) -> bool {
        match self {
            PaneNode::Leaf { terminal, .. } => terminal.poll_pty(),
            PaneNode::Split { first, second, .. } => {
                let p1 = first.poll_all_ptys();
                let p2 = second.poll_all_ptys();
                p1 || p2
            }
        }
    }

    pub fn take_program_status_dirty(&mut self) -> bool {
        match self {
            PaneNode::Leaf { terminal, .. } => terminal.take_program_status_dirty(),
            PaneNode::Split { first, second, .. } => {
                let d1 = first.take_program_status_dirty();
                let d2 = second.take_program_status_dirty();
                d1 || d2
            }
        }
    }

    pub fn update_cursor_shape(&mut self, shape: CursorShape) {
        match self {
            PaneNode::Leaf { terminal, .. } => {
                terminal.set_cursor_shape(shape);
            }
            PaneNode::Split { first, second, .. } => {
                first.update_cursor_shape(shape);
                second.update_cursor_shape(shape);
            }
        }
    }

    /// Sync active GUI theme default colors (`OSC 4/10/11/12/21;?`) and dark/light
    /// color scheme (`?2031` / `CSI ? 996 n`) into every terminal in this subtree.
    pub fn apply_theme_colors(
        &mut self,
        fg: [u8; 3],
        bg: [u8; 3],
        cursor: [u8; 3],
        palette_16: [[u8; 3]; 16],
        is_dark: bool,
    ) {
        match self {
            PaneNode::Leaf { terminal, .. } => {
                terminal.set_default_colors(fg, bg, cursor, palette_16);
                terminal.set_color_scheme(is_dark);
            }
            PaneNode::Split { first, second, .. } => {
                first.apply_theme_colors(fg, bg, cursor, palette_16, is_dark);
                second.apply_theme_colors(fg, bg, cursor, palette_16, is_dark);
            }
        }
    }
}

/// Safety timeout for DEC Mode `?2026` (Synchronized Output) matching Ghostty's 1-second limit.
pub const SYNCHRONIZED_OUTPUT_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(1000);

/// A single tab containing a BSP tree of panes.
pub struct Tab {
    pub id: TabId,
    pub title: String,
    pub root: PaneNode,
    pub active_pane_id: PaneId,
    pub zoomed_pane_id: Option<PaneId>,
    pub next_split_id: u32,
    pub has_unseen_output: bool,
}

impl Tab {
    pub fn new(
        id: TabId,
        title: String,
        rows: usize,
        cols: usize,
        pane_id: PaneId,
    ) -> anyhow::Result<Self> {
        Self::new_with_options(
            id,
            title,
            rows,
            cols,
            pane_id,
            10000,
            PtySpawnOptions::default(),
        )
    }

    pub fn new_with_options(
        id: TabId,
        title: String,
        rows: usize,
        cols: usize,
        pane_id: PaneId,
        scrollback_lines: usize,
        options: PtySpawnOptions,
    ) -> anyhow::Result<Self> {
        let terminal = Terminal::new_with_options(rows, cols, scrollback_lines, options)?;
        Ok(Self {
            id,
            title,
            root: PaneNode::Leaf {
                id: pane_id,
                terminal,
            },
            active_pane_id: pane_id,
            zoomed_pane_id: None,
            next_split_id: 1,
            has_unseen_output: false,
        })
    }

    pub fn active_terminal(&self) -> Option<&Terminal> {
        self.root.find_terminal(self.active_pane_id)
    }

    pub fn active_terminal_mut(&mut self) -> Option<&mut Terminal> {
        self.root.find_terminal_mut(self.active_pane_id)
    }

    pub fn split_active(
        &mut self,
        direction: SplitDirection,
        next_pane_id: &mut u32,
        rows: usize,
        cols: usize,
    ) -> anyhow::Result<PaneId> {
        self.split_active_with_options(
            direction,
            next_pane_id,
            rows,
            cols,
            10000,
            PtySpawnOptions::default(),
        )
    }

    pub fn split_active_with_options(
        &mut self,
        direction: SplitDirection,
        next_pane_id: &mut u32,
        rows: usize,
        cols: usize,
        scrollback_lines: usize,
        options: PtySpawnOptions,
    ) -> anyhow::Result<PaneId> {
        let new_id = *next_pane_id;
        *next_pane_id += 1;

        let split_id = self.next_split_id;
        self.next_split_id += 1;

        let new_terminal = Terminal::new_with_options(rows, cols, scrollback_lines, options)?;
        let mut new_terminal = Some(new_terminal);
        let installed = self.root.split_pane(
            self.active_pane_id,
            direction,
            new_id,
            &mut new_terminal,
            split_id,
        );
        if !installed {
            // Target pane vanished; don't leave a phantom pane id behind.
            anyhow::bail!("split target pane {} not found", self.active_pane_id);
        }
        self.active_pane_id = new_id;
        self.zoomed_pane_id = None;
        Ok(new_id)
    }

    pub fn close_pane_by_id(&mut self, target: PaneId) -> bool {
        if self.zoomed_pane_id == Some(target) {
            self.zoomed_pane_id = None;
        }

        let root = std::mem::replace(
            &mut self.root,
            PaneNode::Leaf {
                id: 0,
                terminal: Terminal::new_headless(1, 1, 0),
            },
        );

        let (new_root, _closed) = root.close_pane(target);
        if let Some(surviving_root) = new_root {
            self.root = *surviving_root;
            let leaves = self.root.all_leaf_ids();
            if !leaves.contains(&self.active_pane_id) {
                if let Some(&first_leaf) = leaves.first() {
                    self.active_pane_id = first_leaf;
                }
            }
            false
        } else {
            true
        }
    }

    pub fn close_active(&mut self) -> bool {
        self.close_pane_by_id(self.active_pane_id)
    }

    pub fn cleanup_dead_panes(&mut self) -> bool {
        let dead = self.root.find_dead_panes();
        for dead_id in dead {
            if self.close_pane_by_id(dead_id) {
                return true;
            }
        }
        self.root.all_leaf_ids().is_empty()
    }

    /// Zoom follows focus. A stale target (e.g. a recently closed agent card)
    /// must leave both the input target and the visible pane untouched.
    pub fn focus_pane(&mut self, id: PaneId) -> bool {
        if self.root.find_terminal(id).is_none() {
            return false;
        }
        self.active_pane_id = id;
        if self.is_zoomed() {
            self.zoomed_pane_id = Some(id);
        }
        true
    }

    pub fn focus_next(&mut self) {
        let leaves = self.root.all_leaf_ids();
        if let Some(pos) = leaves.iter().position(|&id| id == self.active_pane_id) {
            let next_pos = (pos + 1) % leaves.len();
            self.focus_pane(leaves[next_pos]);
        }
    }

    pub fn focus_prev(&mut self) {
        let leaves = self.root.all_leaf_ids();
        if let Some(pos) = leaves.iter().position(|&id| id == self.active_pane_id) {
            let prev_pos = if pos == 0 { leaves.len() - 1 } else { pos - 1 };
            self.focus_pane(leaves[prev_pos]);
        }
    }

    pub fn toggle_zoom(&mut self) -> bool {
        if self.zoomed_pane_id.is_some() {
            self.zoomed_pane_id = None;
            false
        } else {
            self.zoomed_pane_id = Some(self.active_pane_id);
            true
        }
    }

    pub fn is_zoomed(&self) -> bool {
        self.zoomed_pane_id.is_some()
    }

    pub fn find_splitter_at(&self, bounds: Rect, px: f32, py: f32) -> Option<SplitterBar> {
        if self.is_zoomed() {
            return None;
        }
        let mut splitters = Vec::new();
        self.root.compute_splitters(bounds, &mut splitters);
        let hit_margin = 5.0; // 5px margin on each side of the splitter line
        for s in splitters {
            match s.direction {
                SplitDirection::Horizontal => {
                    if px >= (s.bar_rect.x - hit_margin)
                        && px <= (s.bar_rect.x + s.bar_rect.width + hit_margin)
                        && py >= s.bar_rect.y
                        && py <= (s.bar_rect.y + s.bar_rect.height)
                    {
                        return Some(s);
                    }
                }
                SplitDirection::Vertical => {
                    if py >= (s.bar_rect.y - hit_margin)
                        && py <= (s.bar_rect.y + s.bar_rect.height + hit_margin)
                        && px >= s.bar_rect.x
                        && px <= (s.bar_rect.x + s.bar_rect.width)
                    {
                        return Some(s);
                    }
                }
            }
        }
        None
    }

    pub fn set_split_ratio(&mut self, split_id: u32, ratio: f32) -> bool {
        self.root.set_split_ratio(split_id, ratio)
    }

    pub fn adjust_pane_ratio(&mut self, pane_id: PaneId, delta: f32) -> bool {
        self.root.adjust_pane_ratio(pane_id, delta)
    }

    pub fn equalize_panes(&mut self) {
        self.root.equalize_ratios();
    }

    /// Return the IDs of all panes currently visible in this tab (either the single
    /// zoomed pane if valid, or all leaf panes in the split tree).
    pub fn visible_leaf_ids(&self) -> Vec<PaneId> {
        if let Some(zid) = self.zoomed_pane_id {
            if self.root.find_terminal(zid).is_some() {
                return vec![zid];
            }
        }
        self.root.all_leaf_ids()
    }

    /// Return the effective `OSC 9;4` progress indicator for this tab (active pane
    /// first, falling back to any other pane in the tab with active progress).
    pub fn tab_progress(&self) -> Option<skterm_core::TerminalProgress> {
        self.active_terminal()
            .and_then(|t| t.state.progress)
            .or_else(|| {
                self.root
                    .all_leaf_ids()
                    .into_iter()
                    .find_map(|pid| self.root.find_terminal(pid)?.state.progress)
            })
    }

    /// Whether any visible pane in this tab is currently inside a DEC Mode `?2026`
    /// (Synchronized Output) batch within its 1000ms safety timeout.
    pub fn is_synchronized_output_active(&self) -> bool {
        self.visible_leaf_ids().into_iter().any(|id| {
            self.root.find_terminal(id).is_some_and(|t| {
                t.state.synchronized_output
                    && t.state
                        .synchronized_output_since
                        .is_some_and(|since| since.elapsed() < SYNCHRONIZED_OUTPUT_TIMEOUT)
            })
        })
    }

    /// Whether rendering this tab should be deferred for DEC Mode `?2026`
    /// (Synchronized Output).
    ///
    /// Returns `true` only when at least one visible pane is in an active `?2026`
    /// batch *and* no non-synchronized visible pane has dirty output waiting to be
    /// presented. This preserves atomic updates for single-pane and synchronized
    /// apps while preventing a stalled `?2026` split pane from freezing sibling
    /// panes.
    pub fn should_defer_for_synchronized_output(&self) -> bool {
        self.should_defer_for_synchronized_output_at(std::time::Instant::now())
    }

    /// Clock-injected variant of [`Tab::should_defer_for_synchronized_output`] so
    /// callers with an explicit `now` timestamp evaluate `?2026` timeouts
    /// consistently against the same instant as [`Tab::poll_synchronized_output_timeout`].
    pub fn should_defer_for_synchronized_output_at(&self, now: std::time::Instant) -> bool {
        let mut any_sync = false;
        let mut any_unsync_dirty = false;
        for id in self.visible_leaf_ids() {
            if let Some(t) = self.root.find_terminal(id) {
                let sync_active = t.state.synchronized_output
                    && t.state
                        .synchronized_output_since
                        .is_some_and(|since| now < since + SYNCHRONIZED_OUTPUT_TIMEOUT);
                if sync_active {
                    any_sync = true;
                } else if t.grid().is_dirty() {
                    any_unsync_dirty = true;
                }
            }
        }
        any_sync && !any_unsync_dirty
    }

    /// Enforce the 1000ms safety timeout for DEC Mode `?2026` (Synchronized Output)
    /// across all visible panes in this tab.
    ///
    /// Returns `(expired, next_deadline)` where `expired` is `true` if any pane's
    /// synchronized output timed out and was cleared, and `next_deadline` is the
    /// earliest remaining timeout among panes still in synchronized output.
    pub fn poll_synchronized_output_timeout(
        &mut self,
        now: std::time::Instant,
    ) -> (bool, Option<std::time::Instant>) {
        let mut expired = false;
        let mut earliest_deadline: Option<std::time::Instant> = None;
        for id in self.visible_leaf_ids() {
            if let Some(term) = self.root.find_terminal_mut(id) {
                if term.state.synchronized_output {
                    if let Some(since) = term.state.synchronized_output_since {
                        let timeout_at = since + SYNCHRONIZED_OUTPUT_TIMEOUT;
                        if now < timeout_at {
                            earliest_deadline = Some(match earliest_deadline {
                                Some(cur) if cur <= timeout_at => cur,
                                _ => timeout_at,
                            });
                            continue;
                        }
                    }
                    term.state.synchronized_output = false;
                    term.state.synchronized_output_since = None;
                    expired = true;
                }
            }
        }
        (expired, earliest_deadline)
    }

    /// Whether any visible pane in this tab still has a dirty screen grid that has
    /// not yet been presented to the window surface.
    pub fn has_dirty_visible_pane(&self) -> bool {
        self.visible_leaf_ids().into_iter().any(|id| {
            self.root
                .find_terminal(id)
                .is_some_and(|t| t.grid().is_dirty())
        })
    }

    /// Advance active Kitty Graphics animations across all visible panes in this tab.
    /// Returns `(any_frame_changed, earliest_next_deadline)`.
    pub fn tick_visible_animations(
        &mut self,
        now: std::time::Instant,
    ) -> (bool, Option<std::time::Instant>) {
        let mut dirty = false;
        let mut earliest: Option<std::time::Instant> = None;
        for id in self.visible_leaf_ids() {
            if let Some(term) = self.root.find_terminal_mut(id) {
                let (pane_dirty, pane_next) = term.tick_animations(now);
                if pane_dirty {
                    dirty = true;
                }
                if let Some(at) = pane_next {
                    earliest = Some(earliest.map_or(at, |cur| cur.min(at)));
                }
            }
        }
        (dirty, earliest)
    }
}

/// What a `Workspace::poll_all_ptys` sweep actually changed.
///
/// Separating "some pane produced bytes" from "something the user can see
/// changed" is what lets the event loop skip redraws for background tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PollOutcome {
    /// The visible tab produced output, so terminal content changed.
    pub active_tab_dirty: bool,
    /// A background tab's activity dot just turned on, so the tab bar changed.
    pub tab_bar_dirty: bool,
    /// Any pane at all produced output, visible or not. Used for window-level
    /// activity tracking, not for deciding whether to repaint.
    pub any_output: bool,
    /// An OSC 7501 program status record changed in any pane, so the global AI Agents
    /// sidebar and tab/window titles should refresh immediately.
    pub program_status_changed: bool,
}

impl PollOutcome {
    /// Whether anything currently on screen changed and a repaint is warranted.
    pub fn needs_redraw(&self) -> bool {
        self.active_tab_dirty || self.tab_bar_dirty || self.program_status_changed
    }
}

/// Stored GUI theme defaults `(fg, bg, cursor, palette_16, is_dark)` applied to
/// every existing and newly spawned pane in a [`Workspace`].
type StoredThemeColors = ([u8; 3], [u8; 3], [u8; 3], [[u8; 3]; 16], bool);

/// Workspace holding multiple tabs and managing global layouts.
pub struct Workspace {
    pub tabs: Vec<Tab>,
    pub active_tab_idx: usize,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    next_tab_id: u32,
    next_pane_id: u32,
    default_theme_colors: Option<StoredThemeColors>,
}

impl Workspace {
    pub fn new(rows: usize, cols: usize) -> anyhow::Result<Self> {
        Self::new_with_options(rows, cols, 10000, PtySpawnOptions::default())
    }

    pub fn new_with_options(
        rows: usize,
        cols: usize,
        scrollback_lines: usize,
        options: PtySpawnOptions,
    ) -> anyhow::Result<Self> {
        let mut next_tab_id = 1;
        let mut next_pane_id = 1;

        let initial_tab = Tab::new_with_options(
            next_tab_id,
            "Tab 1".to_string(),
            rows,
            cols,
            next_pane_id,
            scrollback_lines,
            options,
        )?;
        next_tab_id += 1;
        next_pane_id += 1;

        Ok(Self {
            tabs: vec![initial_tab],
            active_tab_idx: 0,
            sidebar_open: false,
            sidebar_width: 220.0,
            next_tab_id,
            next_pane_id,
            default_theme_colors: None,
        })
    }

    #[cfg(test)]
    pub fn new_headless(rows: usize, cols: usize) -> Self {
        let terminal = Terminal::new_headless(rows, cols, 100);
        let tab = Tab {
            id: 1,
            title: "Tab 1".to_string(),
            root: PaneNode::Leaf { id: 1, terminal },
            active_pane_id: 1,
            zoomed_pane_id: None,
            next_split_id: 1,
            has_unseen_output: false,
        };
        Self {
            tabs: vec![tab],
            active_tab_idx: 0,
            sidebar_open: false,
            sidebar_width: 220.0,
            next_tab_id: 2,
            next_pane_id: 2,
            default_theme_colors: None,
        }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active_tab_idx)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active_tab_idx)
    }

    pub fn new_tab(&mut self, rows: usize, cols: usize) -> anyhow::Result<TabId> {
        self.new_tab_with_options(rows, cols, 10000, PtySpawnOptions::default())
    }

    pub fn new_tab_with_options(
        &mut self,
        rows: usize,
        cols: usize,
        scrollback_lines: usize,
        options: PtySpawnOptions,
    ) -> anyhow::Result<TabId> {
        let tab_id = self.next_tab_id;
        let pane_id = self.next_pane_id;
        self.next_tab_id += 1;
        self.next_pane_id += 1;

        let title = format!("Tab {}", self.tabs.len() + 1);
        let mut tab = Tab::new_with_options(
            tab_id,
            title,
            rows,
            cols,
            pane_id,
            scrollback_lines,
            options,
        )?;
        if let Some((fg, bg, cursor, palette_16, is_dark)) = self.default_theme_colors {
            tab.root
                .apply_theme_colors(fg, bg, cursor, palette_16, is_dark);
        }
        self.tabs.push(tab);
        self.active_tab_idx = self.tabs.len() - 1;
        Ok(tab_id)
    }

    pub fn split_active_pane(
        &mut self,
        direction: SplitDirection,
        rows: usize,
        cols: usize,
        scrollback_lines: usize,
        options: PtySpawnOptions,
    ) -> anyhow::Result<PaneId> {
        let mut next_id = self.next_pane_id;
        let theme_colors = self.default_theme_colors;
        let res = if let Some(tab) = self.active_tab_mut() {
            let new_pane_id = tab.split_active_with_options(
                direction,
                &mut next_id,
                rows,
                cols,
                scrollback_lines,
                options,
            )?;
            if let Some((fg, bg, cursor, palette_16, is_dark)) = theme_colors {
                if let Some(term) = tab.root.find_terminal_mut(new_pane_id) {
                    term.set_default_colors(fg, bg, cursor, palette_16);
                    term.set_color_scheme(is_dark);
                }
            }
            Ok(new_pane_id)
        } else {
            Err(anyhow::anyhow!("No active tab in workspace"))
        };
        self.next_pane_id = next_id;
        res
    }

    pub fn close_active_pane(&mut self) -> bool {
        if self.tabs.is_empty() {
            return true;
        }

        if self.tabs[self.active_tab_idx].close_active() {
            return self.close_tab_at(self.active_tab_idx);
        }
        false
    }

    /// Keep the selected tab by identity, not by its former position. If it
    /// closed, prefer its right neighbour, then its left neighbour.
    pub fn close_tab_at(&mut self, idx: usize) -> bool {
        if idx >= self.tabs.len() {
            return false;
        }
        let selected = self.tabs[self.active_tab_idx].id;
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.active_tab_idx = 0;
            return true;
        }
        let next = self
            .tabs
            .iter()
            .position(|t| t.id == selected)
            .unwrap_or_else(|| idx.min(self.tabs.len() - 1));
        self.select_tab(next);
        false
    }

    pub fn has_dead_sessions(&self) -> bool {
        self.tabs.iter().any(|tab| tab.root.any_dead())
    }

    pub fn cleanup_dead_sessions(&mut self) -> bool {
        self.remove_empty_tabs(Tab::cleanup_dead_panes)
    }

    fn remove_empty_tabs(&mut self, mut cleanup: impl FnMut(&mut Tab) -> bool) -> bool {
        let mut i = 0;
        while i < self.tabs.len() {
            if cleanup(&mut self.tabs[i]) {
                self.close_tab_at(i);
            } else {
                i += 1;
            }
        }
        self.tabs.is_empty()
    }

    pub fn select_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.active_tab_idx = idx;
            self.tabs[idx].has_unseen_output = false;
        }
    }

    /// Resolve both IDs before switching tabs. The sidebar may still contain
    /// a card whose tab or pane exited after the last scan.
    pub fn focus_tab_pane(&mut self, tab_id: TabId, pane_id: PaneId) -> bool {
        let Some(idx) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return false;
        };
        if !self.tabs[idx].focus_pane(pane_id) {
            return false;
        }
        self.select_tab(idx);
        true
    }

    pub fn next_tab(&mut self) {
        if !self.tabs.is_empty() {
            self.select_tab((self.active_tab_idx + 1) % self.tabs.len());
        }
    }

    pub fn prev_tab(&mut self) {
        if !self.tabs.is_empty() {
            let prev = self
                .active_tab_idx
                .checked_sub(1)
                .unwrap_or(self.tabs.len() - 1);
            self.select_tab(prev);
        }
    }

    pub(crate) fn cycle_pane(&mut self, previous: bool) {
        if let Some(tab) = self.active_tab_mut() {
            if previous {
                tab.focus_prev();
            } else {
                tab.focus_next();
            }
        }
    }

    pub fn toggle_zoom_active_pane(&mut self) -> bool {
        if let Some(tab) = self.active_tab_mut() {
            tab.toggle_zoom()
        } else {
            false
        }
    }

    pub fn is_active_tab_zoomed(&self) -> bool {
        self.active_tab().is_some_and(|t| t.is_zoomed())
    }

    pub fn set_split_ratio(&mut self, split_id: u32, ratio: f32) -> bool {
        if let Some(tab) = self.active_tab_mut() {
            tab.set_split_ratio(split_id, ratio)
        } else {
            false
        }
    }

    pub fn adjust_active_pane_ratio(&mut self, delta: f32) -> bool {
        if let Some(tab) = self.active_tab_mut() {
            let active_id = tab.active_pane_id;
            tab.adjust_pane_ratio(active_id, delta)
        } else {
            false
        }
    }

    pub fn equalize_active_panes(&mut self) {
        if let Some(tab) = self.active_tab_mut() {
            tab.equalize_panes();
        }
    }

    pub fn move_tab_left(&mut self) -> bool {
        if self.active_tab_idx > 0 && self.tabs.len() > 1 {
            self.tabs.swap(self.active_tab_idx, self.active_tab_idx - 1);
            self.active_tab_idx -= 1;
            true
        } else {
            false
        }
    }

    pub fn move_tab_right(&mut self) -> bool {
        if self.active_tab_idx + 1 < self.tabs.len() {
            self.tabs.swap(self.active_tab_idx, self.active_tab_idx + 1);
            self.active_tab_idx += 1;
            true
        } else {
            false
        }
    }

    pub fn rename_active_tab(&mut self, new_title: String) {
        if let Some(tab) = self.active_tab_mut() {
            tab.title = new_title.clone();
            if let Some(term) = tab.active_terminal_mut() {
                let trimmed = new_title.trim();
                term.custom_label = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                };
            }
        }
    }

    /// Drain every pane's PTY in this workspace and report what actually changed
    /// *on screen*.
    ///
    /// The distinction matters for idle power: output in a background tab is not
    /// visible, so it must not drive a full GPU re-render of the tab the user is
    /// actually looking at. A `tail -f` or `cargo watch` in a background tab used
    /// to pin the render path continuously.
    pub fn poll_all_ptys(&mut self) -> PollOutcome {
        self.poll_all_ptys_with(|tab| tab.root.poll_all_ptys())
    }

    pub(crate) fn poll_all_ptys_with(
        &mut self,
        mut poll_tab: impl FnMut(&mut Tab) -> bool,
    ) -> PollOutcome {
        let mut outcome = PollOutcome::default();
        let active_idx = self.active_tab_idx;
        for (idx, tab) in self.tabs.iter_mut().enumerate() {
            let prev_progress = if idx != active_idx {
                tab.tab_progress()
            } else {
                None
            };
            let had_output = poll_tab(tab);
            if tab.root.take_program_status_dirty() {
                outcome.program_status_changed = true;
            }
            if idx != active_idx && tab.tab_progress() != prev_progress {
                outcome.tab_bar_dirty = true;
            }
            if had_output {
                outcome.any_output = true;
                if idx == active_idx {
                    outcome.active_tab_dirty = true;
                } else if !tab.has_unseen_output {
                    // The activity dot is turning on for the first time, which is
                    // itself a visible change to the tab bar. Further output while
                    // the dot is already lit changes nothing on screen.
                    tab.has_unseen_output = true;
                    outcome.tab_bar_dirty = true;
                }
            }
        }
        outcome
    }

    pub fn content_bounds(
        &self,
        screen_w: f32,
        screen_h: f32,
        tab_bar_h: f32,
        scale_factor: f32,
    ) -> Rect {
        // The agents panel is docked to the right as a floating card, so the
        // terminal keeps the left edge and gives up the card plus the gutters on
        // either side of it.
        let reserved = if self.sidebar_open {
            skterm_render::AgentPanelLayout::reserved_width(
                self.sidebar_width * scale_factor,
                scale_factor,
            )
        } else {
            0.0
        };
        Rect::new(
            0.0,
            tab_bar_h,
            (screen_w - reserved).max(0.0),
            (screen_h - tab_bar_h).max(0.0),
        )
    }

    pub fn compute_active_pane_rects(
        &self,
        screen_w: f32,
        screen_h: f32,
        tab_bar_h: f32,
    ) -> Vec<(PaneId, Rect)> {
        self.compute_active_pane_rects_with_scale(screen_w, screen_h, tab_bar_h, 1.0)
    }

    pub fn compute_active_pane_rects_with_scale(
        &self,
        screen_w: f32,
        screen_h: f32,
        tab_bar_h: f32,
        scale_factor: f32,
    ) -> Vec<(PaneId, Rect)> {
        let mut rects = Vec::new();
        if let Some(tab) = self.active_tab() {
            let bounds = self.content_bounds(screen_w, screen_h, tab_bar_h, scale_factor);
            if let Some(zid) = tab.zoomed_pane_id {
                if tab.root.find_terminal(zid).is_some() {
                    rects.push((zid, bounds));
                    return rects;
                }
            }
            tab.root.compute_layout(bounds, &mut rects);
        }
        rects
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_pane_sizes(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        cell_w: f32,
        cell_h: f32,
        pad_x: f32,
        pad_y: f32,
        tab_bar_h: f32,
    ) {
        self.sync_pane_sizes_with_scale(
            screen_w, screen_h, cell_w, cell_h, pad_x, pad_y, tab_bar_h, 1.0,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_pane_sizes_with_scale(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        cell_w: f32,
        cell_h: f32,
        pad_x: f32,
        pad_y: f32,
        tab_bar_h: f32,
        scale_factor: f32,
    ) {
        let rects =
            self.compute_active_pane_rects_with_scale(screen_w, screen_h, tab_bar_h, scale_factor);
        if let Some(tab) = self.active_tab_mut() {
            for (id, rect) in rects {
                if let Some(terminal) = tab.root.find_terminal_mut(id) {
                    let avail_w = (rect.width - pad_x * 2.0).max(cell_w);
                    let avail_h = (rect.height - pad_y * 2.0).max(cell_h);
                    let cols = (avail_w / cell_w).floor() as usize;
                    let rows = (avail_h / cell_h).floor() as usize;
                    let _ =
                        terminal.resize_with_cell_size(rows.max(1), cols.max(1), cell_w, cell_h);
                }
            }
        }
    }

    /// Update cursor shape across all tabs and panes.
    pub fn update_cursor_shape(&mut self, shape: CursorShape) {
        for tab in &mut self.tabs {
            tab.root.update_cursor_shape(shape);
        }
    }

    /// Sync active GUI theme default colors (`OSC 4/10/11/12/21;?`) and dark/light
    /// color scheme (`?2031` / `CSI ? 996 n`) across all existing panes, and remember
    /// them so every subsequently spawned tab or split pane inherits them automatically.
    pub fn apply_theme_colors(
        &mut self,
        fg: [u8; 3],
        bg: [u8; 3],
        cursor: [u8; 3],
        palette_16: [[u8; 3]; 16],
        is_dark: bool,
    ) {
        self.default_theme_colors = Some((fg, bg, cursor, palette_16, is_dark));
        for tab in &mut self.tabs {
            tab.root
                .apply_theme_colors(fg, bg, cursor, palette_16, is_dark);
        }
    }

    /// Poll `OSC 9;4` 15-second stale progress timeouts across all tabs and panes.
    /// Returns `(any_cleared, earliest_next_timeout)` so the event loop can request a
    /// redraw when stale progress expires and arm `ControlFlow::WaitUntil` for active bars.
    pub fn poll_progress_timeouts(
        &mut self,
        now: std::time::Instant,
    ) -> (bool, Option<std::time::Instant>) {
        const PROGRESS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
        let mut cleared = false;
        let mut earliest: Option<std::time::Instant> = None;
        for tab in &mut self.tabs {
            for id in tab.root.all_leaf_ids() {
                if let Some(term) = tab.root.find_terminal_mut(id) {
                    if term.poll_progress_timeout(now) {
                        cleared = true;
                    } else if term.state.progress.is_some() {
                        if let Some(updated_at) = term.state.progress_updated_at {
                            let deadline = updated_at + PROGRESS_TIMEOUT;
                            earliest = Some(earliest.map_or(deadline, |cur| cur.min(deadline)));
                        }
                    }
                }
            }
        }
        (cleared, earliest)
    }

    /// Return the earliest instant at which any pane's 1.5s `is_active_output()`
    /// window will expire, or `Some(now)` if a pane's active-output window has
    /// expired since `last_scan`.
    pub fn next_active_output_expiry(
        &self,
        now: std::time::Instant,
        last_scan: Option<std::time::Instant>,
    ) -> Option<std::time::Instant> {
        let mut earliest: Option<std::time::Instant> = None;
        for tab in &self.tabs {
            let mut leaves = Vec::new();
            tab.root.collect_leaves(&mut leaves);
            for (_, term) in leaves {
                let expiry = term.last_output_time + std::time::Duration::from_millis(1500);
                if now < expiry {
                    earliest = Some(match earliest {
                        Some(cur) if cur <= expiry => cur,
                        _ => expiry,
                    });
                } else if last_scan.is_some_and(|scan| scan < expiry) {
                    return Some(now);
                }
            }
        }
        earliest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn three_tabs() -> Workspace {
        let mut ws = Workspace::new_headless(24, 80);
        for id in [2, 3] {
            ws.tabs.push(Tab {
                id,
                title: format!("Tab {id}"),
                root: PaneNode::Leaf {
                    id,
                    terminal: Terminal::new_headless(24, 80, 100),
                },
                active_pane_id: id,
                zoomed_pane_id: None,
                next_split_id: 1,
                has_unseen_output: true,
            });
        }
        ws.select_tab(1);
        ws
    }

    #[test]
    fn zoom_follows_keyboard_focus_and_survives_navigation() {
        let mut ws = Workspace::new_headless(24, 80);
        let tab = ws.active_tab_mut().unwrap();
        let mut sibling = Some(Terminal::new_headless(24, 80, 100));
        assert!(tab
            .root
            .split_pane(1, SplitDirection::Horizontal, 2, &mut sibling, 1));
        assert!(tab.toggle_zoom());
        tab.focus_next();
        assert_eq!(tab.active_pane_id, 2);
        assert_eq!(tab.visible_leaf_ids(), [2]);
        tab.focus_prev();
        assert_eq!(tab.active_pane_id, 1);
        assert_eq!(tab.visible_leaf_ids(), [1]);
        assert!(!tab.close_active());
        assert_eq!(tab.active_pane_id, 2);
        assert_eq!(tab.visible_leaf_ids(), [2]);
    }

    #[test]
    fn selecting_a_background_tab_resizes_its_visible_grid_after_window_resize() {
        let routes: [fn(&mut Workspace); 3] = [
            |ws| ws.select_tab(0),
            Workspace::prev_tab,
            |ws| assert!(ws.focus_tab_pane(1, 1)),
        ];
        for select in routes {
            let mut ws = three_tabs();
            let sync = |ws: &mut Workspace| {
                ws.sync_pane_sizes_with_scale(1000.0, 672.0, 10.0, 20.0, 0.0, 0.0, 72.0, 2.0);
            };
            sync(&mut ws);
            assert_eq!(
                ws.tabs[0].active_terminal().unwrap().grid().active().rows,
                24
            );
            select(&mut ws);
            sync(&mut ws);
            let grid = ws.tabs[0].active_terminal().unwrap().grid().active();
            assert_eq!((grid.rows, grid.cols), (30, 100));
        }
    }

    #[test]
    fn closing_background_tab_preserves_selected_identity() {
        let mut ws = three_tabs();
        assert!(!ws.close_tab_at(0));
        assert_eq!(ws.active_tab().unwrap().id, 2);
        assert!(!ws.close_tab_at(1));
        assert_eq!(ws.active_tab().unwrap().id, 2);
    }

    #[test]
    fn background_exit_and_stale_agent_cards_do_not_redirect_input() {
        let mut ws = three_tabs();
        assert!(!ws.remove_empty_tabs(|tab| tab.id == 1));
        assert_eq!(ws.active_tab().unwrap().id, 2);
        assert!(!ws.focus_tab_pane(1, 1));
        assert!(!ws.focus_tab_pane(3, 99));
        assert_eq!(ws.active_tab().unwrap().id, 2);
        let tab = &mut ws.tabs[1];
        let mut sibling = Some(Terminal::new_headless(24, 80, 100));
        assert!(tab
            .root
            .split_pane(3, SplitDirection::Horizontal, 4, &mut sibling, 1));
        tab.toggle_zoom();
        assert!(ws.focus_tab_pane(3, 4));
        assert_eq!(ws.active_tab().unwrap().visible_leaf_ids(), [4]);
        assert!(ws.remove_empty_tabs(|_| true));
    }

    #[test]
    fn closing_current_tab_prefers_right_then_left_and_clears_activity() {
        let mut ws = three_tabs();
        assert!(!ws.close_active_pane());
        assert_eq!(ws.active_tab().unwrap().id, 3);
        assert!(!ws.active_tab().unwrap().has_unseen_output);
        assert!(!ws.close_tab_at(1));
        assert_eq!(ws.active_tab().unwrap().id, 1);
        assert!(ws.close_tab_at(0));
        assert!(ws.active_tab().is_none());
    }

    #[test]
    fn workspace_apply_theme_colors_syncs_osc_queries_and_color_scheme_2031() {
        let mut ws = Workspace::new_headless(24, 80);
        let mut palette = [[0u8; 3]; 16];
        palette[1] = [0xaa, 0x22, 0x33];

        // Enable ?2031 color-scheme update notifications on the headless pane
        {
            let term = ws.active_tab_mut().unwrap().active_terminal_mut().unwrap();
            term.feed_bytes(b"\x1b[?2031h");
            let _ = term.take_pending_responses();
        }

        // Apply light theme colors -> should update defaults and emit CSI ? 997 ; 2 n
        ws.apply_theme_colors(
            [0x11, 0x22, 0x33],
            [0xfd, 0xf6, 0xe3],
            [0x44, 0x55, 0x66],
            palette,
            false,
        );

        let term = ws.active_tab_mut().unwrap().active_terminal_mut().unwrap();
        assert_eq!(term.take_pending_responses(), b"\x1b[?997;2n");

        // Verify OSC 10/11/12/4;? queries return the synced theme RGBs
        term.feed_bytes(b"\x1b]10;?\x1b\\\x1b]11;?\x1b\\\x1b]12;?\x1b\\\x1b]4;1;?\x1b\\");
        let resp = String::from_utf8(term.take_pending_responses()).unwrap();
        assert!(resp.contains("10;rgb:1111/2222/3333"), "got {resp:?}");
        assert!(resp.contains("11;rgb:fdfd/f6f6/e3e3"), "got {resp:?}");
        assert!(resp.contains("12;rgb:4444/5555/6666"), "got {resp:?}");
        assert!(resp.contains("4;1;rgb:aaaa/2222/3333"), "got {resp:?}");

        // Switching back to dark emits CSI ? 997 ; 1 n
        ws.apply_theme_colors(
            [0xee, 0xee, 0xee],
            [0x00, 0x00, 0x00],
            [0xff, 0xff, 0xff],
            palette,
            true,
        );
        let term = ws.active_tab_mut().unwrap().active_terminal_mut().unwrap();
        assert_eq!(term.take_pending_responses(), b"\x1b[?997;1n");
    }

    #[test]
    fn workspace_poll_progress_timeouts_schedules_and_clears_stale_osc9_4() {
        let mut ws = Workspace::new_headless(24, 80);
        let t0 = Instant::now();
        {
            let term = ws.active_tab_mut().unwrap().active_terminal_mut().unwrap();
            term.feed_bytes(b"\x1b]9;4;1;50\x07");
            term.state.progress_updated_at = Some(t0);
        }

        // At +5s: still active, returns exact 15s deadline
        let (cleared_early, next_due) = ws.poll_progress_timeouts(t0 + Duration::from_secs(5));
        assert!(!cleared_early);
        assert_eq!(next_due, Some(t0 + Duration::from_secs(15)));

        // At +15s: stale progress cleared, no further wake scheduled
        let (cleared_due, next_after) = ws.poll_progress_timeouts(t0 + Duration::from_secs(15));
        assert!(cleared_due);
        assert_eq!(next_after, None);
        assert!(ws
            .active_tab()
            .unwrap()
            .active_terminal()
            .unwrap()
            .state
            .progress
            .is_none());
    }

    #[test]
    fn tab_tick_visible_animations_advances_kitty_frames_and_returns_deadline() {
        let mut ws = Workspace::new_headless(10, 20);
        let t0 = Instant::now();
        {
            let term = ws.active_tab_mut().unwrap().active_terminal_mut().unwrap();
            // Transmit 1x1 RGBA base frame (red) with id=7, add frame 2 (green) z=40ms, start running (s=3)
            let red_b64 = skterm_core::encode_base64_standard(&[255, 0, 0, 255]);
            let green_b64 = skterm_core::encode_base64_standard(&[0, 255, 0, 255]);
            let seq = format!(
                "\x1b_Ga=T,f=32,s=1,v=1,i=7,q=2;{red_b64}\x1b\\\
                 \x1b_Ga=f,f=32,s=1,v=1,i=7,z=40,q=2;{green_b64}\x1b\\\
                 \x1b_Ga=a,i=7,s=3,z=40,q=2;\x1b\\"
            );
            term.feed_bytes(seq.as_bytes());
            if let Some(img) = term.grid_mut().kitty_images.get_mut(&7) {
                img.next_frame_at = Some(t0 + Duration::from_millis(40));
            }
        }

        // Before deadline: no frame change, returns exact upcoming deadline
        let tab = ws.active_tab_mut().unwrap();
        let (dirty1, next1) = tab.tick_visible_animations(t0 + Duration::from_millis(10));
        assert!(!dirty1);
        assert_eq!(next1, Some(t0 + Duration::from_millis(40)));

        // At deadline: advances frame, marks dirty, and returns next deadline
        let (dirty2, next2) = tab.tick_visible_animations(t0 + Duration::from_millis(40));
        assert!(dirty2);
        assert!(next2.is_some_and(|d| d > t0 + Duration::from_millis(40)));
    }

    #[test]
    fn tab_should_defer_for_synchronized_output_does_not_starve_dirty_split_sibling() {
        let mut ws = Workspace::new_headless(24, 80);
        let tab = ws.active_tab_mut().unwrap();
        let pane1 = tab.active_pane_id;
        let pane2 = 2;
        let mut sibling = Some(Terminal::new_headless(24, 80, 100));
        assert!(tab
            .root
            .split_pane(pane1, SplitDirection::Horizontal, pane2, &mut sibling, 1));

        // Clear initial dirty flags on both panes.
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

        // Neither pane in ?2026 -> never defer.
        assert!(!tab.is_synchronized_output_active());
        assert!(!tab.should_defer_for_synchronized_output());

        // Pane 1 enters ?2026 while Pane 2 is clean -> defer to keep Pane 1 atomic.
        tab.root
            .find_terminal_mut(pane1)
            .unwrap()
            .feed_bytes(b"\x1b[?2026hpartial");
        assert!(tab.is_synchronized_output_active());
        assert!(tab.should_defer_for_synchronized_output());

        // Pane 2 receives visible output while Pane 1 is still in ?2026 ->
        // do NOT starve Pane 2!
        tab.root
            .find_terminal_mut(pane2)
            .unwrap()
            .feed_bytes(b"p10k prompt");
        assert!(tab.is_synchronized_output_active());
        assert!(!tab.should_defer_for_synchronized_output());

        // If Pane 1 is zoomed, Pane 2 is hidden so Pane 1's ?2026 defers again.
        tab.zoomed_pane_id = Some(pane1);
        assert!(tab.should_defer_for_synchronized_output());
        tab.zoomed_pane_id = None;

        // Once Pane 2's dirty state is cleared while Pane 1 is still in ?2026 -> defer again.
        tab.root
            .find_terminal_mut(pane2)
            .unwrap()
            .grid_mut()
            .clear_dirty();
        assert!(tab.should_defer_for_synchronized_output());

        // Clock-injected timeout boundary matches poll_synchronized_output_timeout (1000ms).
        let t0 = Instant::now();
        tab.root
            .find_terminal_mut(pane1)
            .unwrap()
            .state
            .synchronized_output_since = Some(t0);
        assert!(tab.should_defer_for_synchronized_output_at(t0 + Duration::from_millis(999)));
        assert!(!tab.should_defer_for_synchronized_output_at(t0 + Duration::from_secs(1)));

        // When Pane 1 exits ?2026 -> stop deferring.
        tab.root
            .find_terminal_mut(pane1)
            .unwrap()
            .feed_bytes(b"\x1b[?2026l");
        assert!(!tab.is_synchronized_output_active());
        assert!(!tab.should_defer_for_synchronized_output());
    }

    #[test]
    fn workspace_poll_all_ptys_marks_tab_bar_dirty_when_background_progress_changes() {
        let mut ws = Workspace::new_headless(24, 80);
        // Add a second headless tab and make tab 0 active so tab 1 is in the background.
        ws.tabs.push(Tab {
            id: 2,
            title: "Tab 2".to_string(),
            root: PaneNode::Leaf {
                id: 2,
                terminal: Terminal::new_headless(24, 80, 100),
            },
            active_pane_id: 2,
            zoomed_pane_id: None,
            next_split_id: 1,
            has_unseen_output: true, // activity dot already lit
        });
        ws.active_tab_idx = 0;

        // Plain output in background tab with activity dot already lit -> tab_bar_dirty stays false.
        let outcome_plain = ws.poll_all_ptys_with(|tab| {
            if tab.id == 2 {
                tab.active_terminal_mut()
                    .unwrap()
                    .feed_bytes(b"log line\r\n");
                true
            } else {
                false
            }
        });
        assert!(outcome_plain.any_output);
        assert!(!outcome_plain.active_tab_dirty);
        assert!(!outcome_plain.tab_bar_dirty);
        assert!(!outcome_plain.needs_redraw());

        // Background tab sets OSC 9;4 progress (1;50) -> tab_bar_dirty MUST become true.
        let outcome_prog1 = ws.poll_all_ptys_with(|tab| {
            if tab.id == 2 {
                tab.active_terminal_mut()
                    .unwrap()
                    .feed_bytes(b"\x1b]9;4;1;50\x07");
                true
            } else {
                false
            }
        });
        assert!(outcome_prog1.tab_bar_dirty);
        assert!(outcome_prog1.needs_redraw());

        // Repeating identical OSC 9;4 progress (1;50) -> no visual tab bar change.
        let outcome_same = ws.poll_all_ptys_with(|tab| {
            if tab.id == 2 {
                tab.active_terminal_mut()
                    .unwrap()
                    .feed_bytes(b"\x1b]9;4;1;50\x07");
                true
            } else {
                false
            }
        });
        assert!(!outcome_same.tab_bar_dirty);

        // Updating progress to 1;90 -> tab_bar_dirty becomes true again.
        let outcome_prog2 = ws.poll_all_ptys_with(|tab| {
            if tab.id == 2 {
                tab.active_terminal_mut()
                    .unwrap()
                    .feed_bytes(b"\x1b]9;4;1;90\x07");
                true
            } else {
                false
            }
        });
        assert!(outcome_prog2.tab_bar_dirty);

        // Clearing progress (0;0) -> tab_bar_dirty becomes true.
        let outcome_clear = ws.poll_all_ptys_with(|tab| {
            if tab.id == 2 {
                tab.active_terminal_mut()
                    .unwrap()
                    .feed_bytes(b"\x1b]9;4;0;0\x07");
                true
            } else {
                false
            }
        });
        assert!(outcome_clear.tab_bar_dirty);
        assert!(ws.tabs[1].tab_progress().is_none());
    }
}
