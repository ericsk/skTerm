//! `skterm-render`: wgpu-based GPU text & quad rendering pipeline, glyph atlas, and shaders.

pub mod agent_panel;
pub mod atlas;
pub mod box_drawing;
pub mod pipeline;
pub mod renderer;
pub mod shader;

pub use agent_panel::{AgentPanelHit, AgentPanelLayout, PanelRect};
pub use atlas::{
    is_terminal_friendly_font, load_system_color_emoji_font, ColorEmojiFont, DecodedColorGlyph,
    FontStyle, GlyphAtlas, GlyphInfo, GlyphKey, GraphemeKey,
};
pub use pipeline::{color_to_rgba, BgInstance, GlyphInstance, TerminalPipeline};
pub use renderer::{
    cell_span_center_offset, cell_target_cells, char_display_cells, classify_image_z_layer,
    clip_image_quad_to_bounds, color_to_rgba_themed, color_to_rgba_with_dynamic_palette,
    contrast_cursor_fg, for_each_ellipsized_glyph, partition_image_z_layers,
    select_surface_present_config, text_display_cells, wide_cell_center_offset, AgentPanelState,
    AgentSidebarItem, AgentStatus, ImageZLayer, PaneRenderItem, PreeditOverlayLayout,
    RenderSurfaceOutcome, RenderTheme, ScrollbarMetrics, TabItem, TermRenderer, TopDropdownMenu,
    TopDropdownMenuItem, TopRightButtons, KITTY_Z_BELOW_BG_THRESHOLD,
};

/// skterm-render version and basic info
pub fn render_info() -> &'static str {
    concat!("skterm-render v", env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    fn block_on_ready<F: std::future::Future>(fut: F) -> F::Output {
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        let mut fut = std::pin::pin!(fut);
        loop {
            match fut.as_mut().poll(&mut cx) {
                std::task::Poll::Ready(v) => return v,
                std::task::Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    let instance = wgpu::Instance::default();
    let adapter = block_on_ready(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    }))
    .inspect_err(|err| eprintln!("Skipping headless GPU check: {err}"))
    .ok()?;
    block_on_ready(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .inspect_err(|err| eprintln!("Skipping headless GPU check: {err}"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_info() {
        assert_eq!(
            render_info(),
            concat!("skterm-render v", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn test_color_conversions() {
        use skterm_core::{Color, NamedColor};
        let red = color_to_rgba(Color::Named(NamedColor::Red), false);
        assert!(red[0] >= 0.8);
        assert!(red[1] < 0.5);

        let rgb = color_to_rgba(Color::Rgb(255, 128, 0), false);
        assert_eq!(rgb, [1.0, 128.0 / 255.0, 0.0, 1.0]);
    }

    #[test]
    fn test_theme_color_overrides() {
        use skterm_core::{Color, NamedColor};
        use std::collections::HashMap;
        let theme = RenderTheme::default();
        assert_eq!(
            color_to_rgba_themed(Color::DefaultFg, false, false, &theme),
            theme.default_fg
        );
        assert_eq!(
            color_to_rgba_themed(Color::DefaultBg, true, false, &theme),
            theme.default_bg
        );
        // Verify bold_is_bright promotes ANSI 0..7 to 8..15 when palette is present
        let mut themed = theme;
        let mut palette = [[0.0f32; 4]; 16];
        palette[9] = [1.0, 0.2, 0.2, 1.0];
        themed.ansi_palette = Some(palette);
        assert_eq!(
            color_to_rgba_themed(Color::Indexed(1), false, true, &themed),
            palette[9]
        );

        // Verify per-pane dynamic OSC 4 palette overrides take precedence over static theme
        let mut dyn_pal = HashMap::new();
        dyn_pal.insert(2u8, (0, 255, 128));
        dyn_pal.insert(10u8, (128, 255, 0));
        assert_eq!(
            color_to_rgba_with_dynamic_palette(
                Color::Named(NamedColor::Green),
                false,
                false,
                &themed,
                Some(&dyn_pal),
            ),
            [0.0, 1.0, 128.0 / 255.0, 1.0]
        );
        assert_eq!(
            color_to_rgba_with_dynamic_palette(
                Color::Named(NamedColor::Green),
                false,
                true,
                &themed,
                Some(&dyn_pal),
            ),
            [128.0 / 255.0, 1.0, 0.0, 1.0]
        );
    }

    #[test]
    fn test_scrollbar_metrics() {
        // No scrollback lines -> no scrollbar
        assert!(
            ScrollbarMetrics::compute(0.0, 0.0, 800.0, 600.0, 1.0, 0, 24, 0, false, false)
                .is_none()
        );

        // With scrollback lines
        let m_bottom =
            ScrollbarMetrics::compute(0.0, 0.0, 800.0, 600.0, 1.0, 100, 25, 0, false, false)
                .expect("Should compute scrollbar metrics");

        // At scroll_offset = 0 (bottom), thumb should be at bottom of travel
        assert_eq!(m_bottom.thumb_y, m_bottom.track_y + m_bottom.travel);
        assert!(m_bottom.thumb_h > 0.0);
        assert!(m_bottom.thumb_x < 800.0);
        assert!(m_bottom.hit_x <= m_bottom.thumb_x);
        assert!(800.0 <= m_bottom.hit_x + m_bottom.hit_w + 1.0);

        // At scroll_offset = scrollback_len (top), thumb should be at top of travel
        let m_top =
            ScrollbarMetrics::compute(0.0, 0.0, 800.0, 600.0, 1.0, 100, 25, 100, false, false)
                .expect("Should compute scrollbar metrics");
        assert_eq!(m_top.thumb_y, m_top.track_y);
    }

    #[test]
    fn test_preedit_overlay_layout_zhuyin_and_kana() {
        // Empty preedit returns None
        assert!(PreeditOverlayLayout::compute("", None, 20.0, 0.0, 800.0, 10.0, 10.0).is_none());

        // Zhuyin radicals "ㄐㄧˇ" -> 'ㄐ' (2 cells) + 'ㄧ' (2 cells) + 'ˇ' (1 cell) = 5 cells
        let zhuyin = "ㄐㄧˇ";
        assert_eq!(text_display_cells(zhuyin), 5);
        let layout = PreeditOverlayLayout::compute(
            zhuyin,
            Some((zhuyin.len(), zhuyin.len())),
            50.0,
            0.0,
            800.0,
            10.0,
            10.0,
        )
        .expect("zhuyin preedit layout");
        assert_eq!(layout.start_x, 50.0);
        assert_eq!(layout.box_w, 50.0);
        assert_eq!(layout.selected_clause, None);
        assert_eq!(layout.caret_x, 100.0);

        // Japanese Kana multi-clause conversion: "きょうは" (4 full-width kana = 8 cells)
        // with first 2 kana ("きょ" = 6 UTF-8 bytes = 4 cells) selected as active clause
        let kana = "きょうは";
        assert_eq!(text_display_cells(kana), 8);
        let layout_kana =
            PreeditOverlayLayout::compute(kana, Some((0, 6)), 100.0, 0.0, 800.0, 10.0, 10.0)
                .expect("kana preedit layout");
        assert_eq!(layout_kana.start_x, 100.0);
        assert_eq!(layout_kana.box_w, 80.0);
        assert_eq!(layout_kana.selected_clause, Some((100.0, 40.0)));
        assert_eq!(layout_kana.caret_x, 140.0);

        // Right-edge clamping when cursor is near the right border of the pane
        let clamped = PreeditOverlayLayout::compute(kana, None, 760.0, 0.0, 800.0, 10.0, 10.0)
            .expect("clamped preedit layout");
        // max_right = 800 - 10 = 790, box_w = 80 -> start_x shifts left to 710
        assert_eq!(clamped.start_x, 710.0);
        assert_eq!(clamped.box_w, 80.0);

        // Ghostty/cmux grid-column span calculation (`compute_grid_cols`)
        assert!(PreeditOverlayLayout::compute_grid_cols("", 5, 80).is_none());
        // Cangjie radical "日月" -> 4 cells at col 10 -> 10..14
        assert_eq!(
            PreeditOverlayLayout::compute_grid_cols("日月", 10, 80),
            Some((10, 14))
        );
        // Zhuyin "ㄐㄧˇ" -> 5 cells at col 5 -> 5..10
        assert_eq!(
            PreeditOverlayLayout::compute_grid_cols(zhuyin, 5, 80),
            Some((5, 10))
        );
        // Right-edge shift when cursor_col + width > cols (78 + 8 > 80 -> shifts to 72..80)
        assert_eq!(
            PreeditOverlayLayout::compute_grid_cols(kana, 78, 80),
            Some((72, 80))
        );
        // Truncates cleanly if wider than the entire row (cols = 5, kana = 8 cells -> 2 chars = 4 cells)
        assert_eq!(
            PreeditOverlayLayout::compute_grid_cols(kana, 2, 5),
            Some((0, 4))
        );
    }

    #[test]
    fn test_tab_title_cjk_glyph_layout_and_ellipsis() {
        // Realistic 16pt @ 2x Retina metrics:
        // Primary monospace Latin/digits ('Menlo' 32px): advance = 19.265625px (cell_w = 20.0px)
        // CJK fallback ideographs ('Hiragino Sans GB' / 'PingFang' 32px): advance = 32.0px (1.0em, NOT 2 * cell_w = 40.0px!)
        let ascii_adv = 19.265625_f32;
        let cjk_adv = 32.0_f32;
        let advance_of = |c: char| -> f32 {
            if unicode_width::UnicodeWidthChar::width(c) == Some(0) {
                0.0
            } else if char_display_cells(c) > 1 {
                cjk_adv
            } else {
                ascii_adv
            }
        };

        let collect = |text: &str, x: f32, max_w: f32| -> Vec<(char, f32)> {
            let mut out = Vec::new();
            for_each_ellipsized_glyph(
                text,
                x,
                max_w,
                |c| (advance_of(c), ()),
                |c, gx, ()| out.push((c, gx)),
            );
            out
        };

        // 1. Mixed ASCII + CJK title that fits completely: advances by true typographic advance
        // rather than inflated 2 * cell_w (40px), keeping inter-character spacing uniform.
        let title = "16級資優生記事";
        let glyphs = collect(title, 20.0, 316.0);
        assert_eq!(glyphs.len(), 8);
        assert_eq!(glyphs[0], ('1', 20.0));
        assert!((glyphs[1].1 - (20.0 + ascii_adv)).abs() < 1e-3);
        assert!((glyphs[2].1 - (20.0 + 2.0 * ascii_adv)).abs() < 1e-3);
        // Each CJK char steps by exactly 32.0px (1.0em), NOT 40.0px (2 * cell_w)
        for pair in glyphs[2..].windows(2) {
            assert!((pair[1].1 - pair[0].1 - cjk_adv).abs() < 1e-3);
        }
        let &(last_c, last_x) = glyphs.last().unwrap();
        assert!(last_x + advance_of(last_c) <= 20.0 + 316.0);

        // 2. Overflowing mixed ASCII + CJK tab title ("16級資優班生活大小事") inside a 2x Retina
        // tab capsule (max_text_w = 316px): fits 8 CJK chars ("16級資優班生活大小…") instead of 6!
        let folder_title = "16級資優班生活大小事";
        let truncated_folder = collect(folder_title, 20.0, 316.0);
        let folder_str: String = truncated_folder.iter().map(|(c, _)| *c).collect();
        assert_eq!(folder_str, "16級資優班生活大小…");
        let &(end_c, end_x) = truncated_folder.last().unwrap();
        assert_eq!(end_c, '…');
        assert!(end_x + advance_of(end_c) <= 20.0 + 316.0 + 1e-3);

        // 3. Overflowing agent tab title ("agy · 16級資優班生活大小事") inside 316px
        let agent_title = "agy · 16級資優班生活大小事";
        let truncated_agent = collect(agent_title, 10.0, 316.0);
        let agent_str: String = truncated_agent.iter().map(|(c, _)| *c).collect();
        assert_eq!(agent_str, "agy · 16級資優班…");
        let &(a_end_c, a_end_x) = truncated_agent.last().unwrap();
        assert_eq!(a_end_c, '…');
        assert!(a_end_x + advance_of(a_end_c) <= 10.0 + 316.0 + 1e-3);

        // 4. Edge cases: zero/sub-ellipsis widths, leading wide CJK char, and 0-advance combining mark
        assert!(collect(agent_title, 0.0, 0.0).is_empty());
        assert!(collect(agent_title, 0.0, 15.0).is_empty());
        assert_eq!(collect("中文", 5.0, 25.0), vec![('…', 5.0)]);
        let combined = collect("e\u{0301}中文測試", 0.0, 45.0);
        let combined_str: String = combined.iter().map(|(c, _)| *c).collect();
        assert_eq!(combined_str, "e\u{0301}…");
    }

    #[test]
    fn test_wide_cell_center_offset() {
        // Single-cell characters (ASCII, Powerline triangles, modifier symbols) never shift
        assert_eq!(wide_cell_center_offset('6', 19.265, 20.0), 0.0);
        assert_eq!(wide_cell_center_offset('\u{E0B0}', 19.265, 20.0), 0.0);
        assert_eq!(wide_cell_center_offset('⌘', 20.0, 20.0), 0.0);

        // 2-cell CJK character (32px 1.0em advance inside 2 * 20px = 40px double-cell) centers by +4px
        assert_eq!(wide_cell_center_offset('級', 32.0, 20.0), 4.0);

        // True 2:1 CJK monospace font (32px advance inside 2 * 16px = 32px double-cell) needs 0px offset
        assert_eq!(wide_cell_center_offset('級', 32.0, 16.0), 0.0);
        assert_eq!(wide_cell_center_offset('級', 40.0, 20.0), 0.0);
    }

    #[test]
    fn test_clip_image_quad_to_bounds() {
        // Fully inside pane bounds: unchanged
        let (r, uv) = clip_image_quad_to_bounds(
            [10.0, 20.0, 40.0, 60.0],
            [0.0, 0.0, 1.0, 1.0],
            [0.0, 0.0, 200.0, 200.0],
        )
        .unwrap();
        assert_eq!(r, [10.0, 20.0, 40.0, 60.0]);
        assert_eq!(uv, [0.0, 0.0, 1.0, 1.0]);

        // Scrolled half-way off the top of a pane starting at y=50: top half clipped, UV v0 becomes 0.5
        let (r, uv) = clip_image_quad_to_bounds(
            [10.0, 20.0, 40.0, 60.0],
            [0.0, 0.0, 1.0, 1.0],
            [0.0, 50.0, 200.0, 200.0],
        )
        .unwrap();
        assert_eq!(r, [10.0, 50.0, 40.0, 30.0]);
        assert!((uv[0] - 0.0).abs() < 1e-6);
        assert!((uv[1] - 0.5).abs() < 1e-6);
        assert!((uv[2] - 1.0).abs() < 1e-6);
        assert!((uv[3] - 1.0).abs() < 1e-6);

        // Completely scrolled off-screen: returns None
        assert!(clip_image_quad_to_bounds(
            [10.0, -80.0, 40.0, 60.0],
            [0.0, 0.0, 1.0, 1.0],
            [0.0, 0.0, 200.0, 200.0]
        )
        .is_none());
    }

    #[test]
    fn test_bold_as_bright_without_ansi_palette_and_default_fg_preserved() {
        use skterm_core::{Color, NamedColor};
        use std::collections::HashMap;

        // Default theme has `ansi_palette: None`: bold ANSI 0..7 must still promote to 8..15!
        let default_theme = RenderTheme::default();
        assert!(default_theme.ansi_palette.is_none());
        assert_eq!(
            color_to_rgba_themed(Color::Named(NamedColor::Red), false, true, &default_theme),
            color_to_rgba(Color::Named(NamedColor::BrightRed), false),
            "Bold Named(Red) without ansi_palette must promote to BrightRed"
        );
        assert_eq!(
            color_to_rgba_themed(Color::Indexed(2), false, true, &default_theme),
            color_to_rgba(Color::Indexed(10), false),
            "Bold Indexed(2) without ansi_palette must promote to Indexed(10)"
        );
        // Background colors must NOT be promoted by bold_as_bright
        assert_eq!(
            color_to_rgba_themed(Color::Named(NamedColor::Red), true, true, &default_theme),
            color_to_rgba(Color::Named(NamedColor::Red), true)
        );

        // Bold DefaultFg must stay default_fg and NOT turn into OSC 4 index 15!
        let mut dyn_pal = HashMap::new();
        dyn_pal.insert(15u8, (255, 0, 255));
        assert_eq!(
            color_to_rgba_with_dynamic_palette(
                Color::DefaultFg,
                false,
                true,
                &default_theme,
                Some(&dyn_pal),
            ),
            default_theme.default_fg,
            "Bold DefaultFg must never turn into OSC 4 index 15"
        );
        // Even with a theme ansi_palette, bold DefaultFg must remain theme.default_fg (e.g. light themes)
        let mut pal = [[0.0f32; 4]; 16];
        pal[15] = [1.0, 1.0, 1.0, 1.0];
        let light_theme = RenderTheme {
            default_fg: [0.1, 0.1, 0.1, 1.0],
            ansi_palette: Some(pal),
            ..Default::default()
        };
        assert_eq!(
            color_to_rgba_themed(Color::DefaultFg, false, true, &light_theme),
            light_theme.default_fg
        );
    }

    #[test]
    fn test_kitty_z_index_layer_classification_and_partition() {
        assert_eq!(classify_image_z_layer(i32::MIN), ImageZLayer::BelowCellBg);
        assert_eq!(
            classify_image_z_layer(KITTY_Z_BELOW_BG_THRESHOLD - 1),
            ImageZLayer::BelowCellBg
        );
        assert_eq!(
            classify_image_z_layer(KITTY_Z_BELOW_BG_THRESHOLD),
            ImageZLayer::BelowText
        );
        assert_eq!(classify_image_z_layer(-1), ImageZLayer::BelowText);
        assert_eq!(classify_image_z_layer(0), ImageZLayer::AboveText);
        assert_eq!(classify_image_z_layer(42), ImageZLayer::AboveText);

        let mut zs = vec![
            5,
            -1,
            i32::MIN,
            0,
            KITTY_Z_BELOW_BG_THRESHOLD,
            -1_500_000_000,
        ];
        zs.sort_unstable();
        let (below_bg_end, below_text_end) = partition_image_z_layers(&zs);
        assert_eq!(
            &zs[..below_bg_end],
            &[i32::MIN, -1_500_000_000],
            "Tier 2 must hold z < INT32_MIN/2"
        );
        assert_eq!(
            &zs[below_bg_end..below_text_end],
            &[KITTY_Z_BELOW_BG_THRESHOLD, -1],
            "Tier 4 must hold INT32_MIN/2 <= z < 0"
        );
        assert_eq!(&zs[below_text_end..], &[0, 5], "Tier 6 must hold z >= 0");
    }

    #[test]
    fn test_contrast_cursor_fg_ensures_legibility() {
        // Dark theme bg + bright white cursor -> uses dark default_bg
        assert_eq!(
            contrast_cursor_fg([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]),
            [0.0, 0.0, 0.0, 1.0]
        );
        // Dark theme bg + very dark cursor -> falls back to pure white for legibility
        assert_eq!(
            contrast_cursor_fg([0.05, 0.05, 0.05, 1.0], [0.0, 0.0, 0.0, 1.0]),
            [1.0, 1.0, 1.0, 1.0]
        );
        // Light theme bg + bright yellow cursor -> falls back to pure black for legibility
        assert_eq!(
            contrast_cursor_fg([1.0, 0.95, 0.2, 1.0], [0.98, 0.98, 0.98, 1.0]),
            [0.0, 0.0, 0.0, 1.0]
        );
    }

    #[test]
    fn test_grapheme_cell_render_target_width_and_centering() {
        let mut term = skterm_core::Terminal::new_headless(4, 20, 10);
        // Feed NFD combining mark, VS16-promoted emoji, Regional Indicator flag, ZWJ emoji, and VS15-narrowed emoji
        term.feed_bytes(
            "e\u{0301}\u{2764}\u{FE0F}\u{1F1FA}\u{1F1F8}\u{1F468}\u{200D}\u{1F4BB}\u{231A}\u{FE0E}"
                .as_bytes(),
        );

        let row = term.grid().active().get_visible_row(0).unwrap();

        // col 0: NFD 'e' + U+0301 -> 1 cell
        assert_eq!(row.cell_grapheme(0), Some("e\u{0301}"));
        assert_eq!(cell_target_cells(row.cells[0].flags), 1);
        assert_eq!(cell_span_center_offset(1, 9.0, 9.0), 0.0);

        // col 1..2: Heart + VS16 -> promoted to 2 cells
        assert_eq!(row.cell_grapheme(1), Some("\u{2764}\u{FE0F}"));
        assert_eq!(cell_target_cells(row.cells[1].flags), 2);
        assert_eq!(cell_span_center_offset(2, 12.0, 9.0), 3.0);

        // col 3..4: Flag US -> 2 cells
        assert_eq!(row.cell_grapheme(3), Some("\u{1F1FA}\u{1F1F8}"));
        assert_eq!(cell_target_cells(row.cells[3].flags), 2);

        // col 5..6: ZWJ Technologist -> 2 cells
        assert_eq!(row.cell_grapheme(5), Some("\u{1F468}\u{200D}\u{1F4BB}"));
        assert_eq!(cell_target_cells(row.cells[5].flags), 2);

        // col 7: Watch + VS15 -> narrowed to 1 cell, must NOT center across 2 cells
        assert_eq!(row.cell_grapheme(7), Some("\u{231A}\u{FE0E}"));
        assert_eq!(cell_target_cells(row.cells[7].flags), 1);
        assert_eq!(cell_span_center_offset(1, 9.0, 9.0), 0.0);
    }

    #[test]
    fn test_select_surface_present_config() {
        use wgpu::PresentMode;

        // macOS always uses AutoVsync (resolves to Metal Fifo) + latency 2 (3 drawables)
        assert_eq!(
            select_surface_present_config(&[PresentMode::Fifo, PresentMode::Immediate], true),
            (PresentMode::AutoVsync, 2)
        );
        assert_eq!(
            select_surface_present_config(
                &[
                    PresentMode::Mailbox,
                    PresentMode::Immediate,
                    PresentMode::Fifo
                ],
                true
            ),
            (PresentMode::AutoVsync, 2)
        );

        // Non-macOS keeps Mailbox -> AutoNoVsync -> Immediate -> AutoVsync priority + latency 1
        assert_eq!(
            select_surface_present_config(
                &[
                    PresentMode::Fifo,
                    PresentMode::Immediate,
                    PresentMode::Mailbox
                ],
                false
            ),
            (PresentMode::Mailbox, 1)
        );
        assert_eq!(
            select_surface_present_config(
                &[
                    PresentMode::Fifo,
                    PresentMode::Immediate,
                    PresentMode::AutoNoVsync
                ],
                false
            ),
            (PresentMode::AutoNoVsync, 1)
        );
        assert_eq!(
            select_surface_present_config(&[PresentMode::Fifo, PresentMode::Immediate], false),
            (PresentMode::Immediate, 1)
        );
        assert_eq!(
            select_surface_present_config(&[PresentMode::Fifo], false),
            (PresentMode::AutoVsync, 1)
        );
    }
}
