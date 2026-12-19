//! Editable preferences, independent from egui, the GPU and the native window.

use crate::config::{Config, ShellConfig};

#[derive(Default)]
pub(super) struct PreferencesForm {
    /// Committed value, compared against the live config to detect changes.
    pub(super) font_family: String,
    /// What the user is currently typing in manual mode.
    pub(super) font_family_input: String,
    /// Cached `family -> resolved file` rows shown under the input.
    pub(super) font_preview: Vec<(String, Option<String>)>,
    /// The input string `font_preview` was built from, so it is only recomputed
    /// when the text actually changes rather than every frame.
    pub(super) font_preview_src: String,
    /// Search box inside the "add installed font" picker.
    pub(super) font_picker_filter: String,
    pub(super) font_size: f32,
    pub(super) line_height: f32,
    pub(super) columns: u16,
    pub(super) rows: u16,
    pub(super) padding_x: f32,
    pub(super) padding_y: f32,
    pub(super) opacity: f32,
    pub(super) startup_mode: String,
    pub(super) decorations: String,
    pub(super) tab_bar_style: String,
    pub(super) language: String,
    pub(super) auto_check_updates: bool,

    pub(super) theme: String,
    pub(super) fg_override: String,
    pub(super) bg_override: String,
    pub(super) cursor_override: String,
    pub(super) selection_override: String,
    pub(super) palette_overrides: [String; 16],

    pub(super) term: String,
    pub(super) custom_shell_enabled: bool,
    pub(super) shell_program: String,
    pub(super) shell_args: String,
    pub(super) working_directory: String,
    pub(super) scrollback_lines: usize,
    pub(super) option_as_alt: String,
    pub(super) bell: String,
    pub(super) right_click_action: String,
    pub(super) osc52: String,
    pub(super) shell_integration: bool,
    pub(super) semantic_prompt_marks: bool,

    pub(super) cursor_shape: String,
    pub(super) cursor_blink: bool,
    pub(super) blink_interval_ms: u64,
}

impl PreferencesForm {
    pub(super) fn from_config(config: &Config) -> Self {
        let mut form = Self::default();
        form.load_from_config(config);
        form
    }

    /// Re-sync the runtime-derived window geometry into the form.
    pub(super) fn sync_window_geometry(&mut self, columns: u16, rows: u16) {
        self.columns = columns;
        self.rows = rows;
    }

    pub(super) fn load_from_config(&mut self, config: &Config) {
        self.font_family = config.font.family.clone();
        self.font_family_input = config.font.family.clone();
        self.font_preview_src.clear();
        self.font_size = config.font.size;
        self.line_height = config.font.line_height;
        self.columns = config.window.columns;
        self.rows = config.window.rows;
        self.padding_x = config.window.padding_x;
        self.padding_y = config.window.padding_y;
        self.opacity = config.window.opacity;
        self.startup_mode = config.window.startup_mode.clone();
        self.decorations = config.window.decorations.clone();
        self.tab_bar_style = config.window.tab_bar_style.clone();
        self.language = config.window.language.clone();
        self.auto_check_updates = config.window.auto_check_updates;

        self.theme = config.colors.theme.clone();
        self.fg_override = config.colors.foreground.clone().unwrap_or_default();
        self.bg_override = config.colors.background.clone().unwrap_or_default();
        self.cursor_override = config.colors.cursor.clone().unwrap_or_default();
        self.selection_override = config.colors.selection.clone().unwrap_or_default();
        if let Some(pal) = &config.colors.palette {
            for (idx, slot) in self.palette_overrides.iter_mut().enumerate() {
                *slot = pal
                    .get_index(idx)
                    .map(|s| s.to_string())
                    .unwrap_or_default();
            }
        } else {
            for slot in &mut self.palette_overrides {
                slot.clear();
            }
        }

        self.term = config.terminal.term.clone();
        if let Some(shell) = &config.terminal.shell {
            self.custom_shell_enabled = true;
            self.shell_program = shell.program.clone();
            self.shell_args = shell.args.join(" ");
        } else {
            self.custom_shell_enabled = false;
            self.shell_program = String::new();
            self.shell_args = String::new();
        }
        self.working_directory = config
            .terminal
            .working_directory
            .clone()
            .unwrap_or_default();
        self.scrollback_lines = config.terminal.scrollback_lines;
        self.option_as_alt = config.terminal.option_as_alt.clone();
        self.bell = config.terminal.bell.clone();
        self.right_click_action = config.terminal.right_click_action.clone();
        self.osc52 = config.terminal.osc52.clone();
        self.shell_integration = config.terminal.shell_integration;
        self.semantic_prompt_marks = config.terminal.semantic_prompt_marks;

        self.cursor_shape = config.cursor.shape.clone();
        self.cursor_blink = config.cursor.blink;
        self.blink_interval_ms = config.cursor.blink_interval_ms;
    }

    pub(super) fn to_config(&self, base: &Config) -> Config {
        let mut cfg = base.clone();
        cfg.font.family = self.font_family.trim().to_string();
        cfg.font.size = self.font_size;
        cfg.font.line_height = self.line_height;

        cfg.window.columns = self.columns;
        cfg.window.rows = self.rows;
        cfg.window.padding_x = self.padding_x;
        cfg.window.padding_y = self.padding_y;
        cfg.window.opacity = self.opacity;
        cfg.window.startup_mode = self.startup_mode.clone();
        cfg.window.decorations = self.decorations.clone();
        cfg.window.tab_bar_style = self.tab_bar_style.clone();
        cfg.window.language = self.language.clone();
        cfg.window.auto_check_updates = self.auto_check_updates;

        cfg.colors.theme = self.theme.clone();
        cfg.colors.foreground = if self.fg_override.trim().is_empty() {
            None
        } else {
            Some(self.fg_override.trim().to_string())
        };
        cfg.colors.background = if self.bg_override.trim().is_empty() {
            None
        } else {
            Some(self.bg_override.trim().to_string())
        };
        cfg.colors.cursor = if self.cursor_override.trim().is_empty() {
            None
        } else {
            Some(self.cursor_override.trim().to_string())
        };
        cfg.colors.selection = if self.selection_override.trim().is_empty() {
            None
        } else {
            Some(self.selection_override.trim().to_string())
        };

        let mut pal = crate::config::PaletteConfig::default();
        for (idx, val) in self.palette_overrides.iter().enumerate() {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                pal.set_index(idx, Some(trimmed.to_string()));
            }
        }
        cfg.colors.palette = if pal.is_all_none() { None } else { Some(pal) };

        cfg.terminal.term = self.term.clone();
        if self.custom_shell_enabled && !self.shell_program.trim().is_empty() {
            // The single-line preview is lossy: a TOML argument may contain
            // spaces or be empty. Preserve the original argv until edited.
            if base.terminal.shell.as_ref().is_none_or(|shell| {
                shell.program != self.shell_program || shell.args.join(" ") != self.shell_args
            }) {
                cfg.terminal.shell = Some(ShellConfig {
                    program: self.shell_program.trim().to_string(),
                    args: self
                        .shell_args
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect(),
                });
            }
        } else {
            cfg.terminal.shell = None;
        }

        cfg.terminal.working_directory = if self.working_directory.trim().is_empty() {
            None
        } else {
            Some(self.working_directory.trim().to_string())
        };
        cfg.terminal.scrollback_lines = self.scrollback_lines;
        cfg.terminal.option_as_alt = self.option_as_alt.clone();
        cfg.terminal.bell = self.bell.clone();
        cfg.terminal.right_click_action = self.right_click_action.clone();
        cfg.terminal.osc52 = self.osc52.clone();
        cfg.terminal.shell_integration = self.shell_integration;
        cfg.terminal.semantic_prompt_marks = self.semantic_prompt_marks;

        cfg.cursor.shape = self.cursor_shape.clone();
        cfg.cursor.blink = self.cursor_blink;
        cfg.cursor.blink_interval_ms = self.blink_interval_ms;

        cfg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_settings_round_trip_without_a_window_or_write_back() {
        let mut base = Config::default();
        base.font.fallback_families = vec!["Fallback".into()];
        base.window.position_x = Some(12);
        base.terminal.shell = Some(ShellConfig {
            program: "shell".into(),
            args: vec!["--example".into(), "two words".into(), String::new()],
        });
        let mut form = PreferencesForm::from_config(&base);
        assert_eq!(form.to_config(&base), base);
        form.sync_window_geometry(100, 42);
        let mut expected = base.clone();
        expected.window.columns = 100;
        expected.window.rows = 42;
        assert_eq!(form.to_config(&base), expected);
        form.shell_args = "-l -i".into();
        assert_eq!(
            form.to_config(&base).terminal.shell.unwrap().args,
            ["-l", "-i"]
        );
        form.load_from_config(&Config::default());
        assert!(!form.custom_shell_enabled);
        assert_eq!(form.to_config(&Config::default()), Config::default());
    }
}
