//! Kitty image transmission, placements and animation. The VTE dispatcher
//! routes commands here, keeping protocol-specific operations off its hot path.

use super::TerminalState;
use crate::graphics::{
    composite_rgba_patch, decode_kitty_pixels, load_transmission_payload, AnimationFrame,
    AnimationState, GraphicImage, KittyControlParams, KittyParseStep, VirtualPlacement,
};
use std::sync::Arc;
use tracing::info;

impl TerminalState {
    /// Dispatch an Application Program Command (`ESC _ <apc_bytes> ST`).
    pub fn handle_apc(&mut self, apc_bytes: &[u8]) {
        if let Some(cmd_bytes) = apc_bytes.strip_prefix(b"G") {
            self.handle_kitty_graphics(cmd_bytes);
        }
    }

    /// Report an `ENOMEM` error when a single APC sequence exceeded `MAX_APC_BYTES`.
    pub fn handle_apc_overflow(&mut self, apc_prefix: &[u8]) {
        self.kitty_parser.reset();
        if let Some(cmd_prefix) = apc_prefix.strip_prefix(b"G") {
            let header_bytes = cmd_prefix.split(|&b| b == b';').next().unwrap_or(&[]);
            if let Ok(header) = std::str::from_utf8(header_bytes) {
                let mut params = KittyControlParams::default();
                params.apply_header(header);
                if let Some(resp) =
                    params.format_response(None, false, "ENOMEM:APC payload exceeds size limit")
                {
                    self.pending_responses.extend_from_slice(&resp);
                }
            }
        }
    }

    /// Parse and execute a Kitty Graphics Protocol command body (`<control>;<payload>`).
    pub fn handle_kitty_graphics(&mut self, cmd_bytes: &[u8]) {
        match self.kitty_parser.feed_chunk(cmd_bytes) {
            KittyParseStep::NeedMoreChunks => {}
            KittyParseStep::Error {
                params,
                code,
                message,
            } => {
                let err_msg = format!("{code}:{message}");
                if let Some(resp) = params.format_response(None, false, &err_msg) {
                    self.pending_responses.extend_from_slice(&resp);
                }
            }
            KittyParseStep::Complete { params, payload } => match params.action {
                'q' => {
                    let check_res = if payload.is_empty()
                        && params.medium == 'd'
                        && params.data_width == 0
                        && params.data_height == 0
                    {
                        Ok(())
                    } else {
                        load_transmission_payload(&params, payload)
                            .and_then(|raw| decode_kitty_pixels(&params, raw).map(|_| ()))
                    };
                    match check_res {
                        Ok(()) => {
                            if let Some(resp) = params.format_response(None, true, "OK") {
                                self.pending_responses.extend_from_slice(&resp);
                            }
                        }
                        Err((code, msg)) => {
                            let err_msg = format!("{code}:{msg}");
                            if let Some(resp) = params.format_response(None, false, &err_msg) {
                                self.pending_responses.extend_from_slice(&resp);
                            }
                        }
                    }
                }
                't' | 'T' => {
                    let res = load_transmission_payload(&params, payload)
                        .and_then(|raw| decode_kitty_pixels(&params, raw));
                    match res {
                        Ok((w, h, rgba)) => {
                            let image_id = if params.image_id != 0 {
                                params.image_id
                            } else {
                                self.grid.alloc_internal_kitty_id()
                            };
                            self.grid
                                .store_kitty_image(image_id, params.image_number, w, h, rgba);
                            if params.action == 'T' {
                                if let Err((code, msg)) = self.execute_kitty_put(&params, image_id)
                                {
                                    let err_msg = format!("{code}:{msg}");
                                    if let Some(resp) =
                                        params.format_response(Some(image_id), false, &err_msg)
                                    {
                                        self.pending_responses.extend_from_slice(&resp);
                                    }
                                    return;
                                }
                            }
                            if let Some(resp) = params.format_response(Some(image_id), true, "OK") {
                                self.pending_responses.extend_from_slice(&resp);
                            }
                        }
                        Err((code, msg)) => {
                            let err_msg = format!("{code}:{msg}");
                            if let Some(resp) = params.format_response(None, false, &err_msg) {
                                self.pending_responses.extend_from_slice(&resp);
                            }
                        }
                    }
                }
                'p' => {
                    let resolved_id = if params.image_id != 0 {
                        Some(params.image_id)
                    } else if params.image_number != 0 {
                        self.grid
                            .kitty_number_to_id
                            .get(&params.image_number)
                            .copied()
                    } else {
                        None
                    };
                    let Some(image_id) = resolved_id else {
                        let err = if params.image_id == 0 && params.image_number == 0 {
                            "EINVAL:Put command requires image ID or number"
                        } else {
                            "ENOENT:Put command refers to non-existent image number"
                        };
                        if let Some(resp) = params.format_response(None, false, err) {
                            self.pending_responses.extend_from_slice(&resp);
                        }
                        return;
                    };

                    match self.execute_kitty_put(&params, image_id) {
                        Ok(()) => {
                            if let Some(resp) = params.format_response(Some(image_id), true, "OK") {
                                self.pending_responses.extend_from_slice(&resp);
                            }
                        }
                        Err((code, msg)) => {
                            let err_msg = format!("{code}:{msg}");
                            if let Some(resp) =
                                params.format_response(Some(image_id), false, &err_msg)
                            {
                                self.pending_responses.extend_from_slice(&resp);
                            }
                        }
                    }
                }
                'd' => {
                    self.execute_kitty_delete(&params);
                }
                'f' => match self.execute_kitty_frame(&params, payload) {
                    Ok((image_id, frame_num)) => {
                        if let Some(resp) =
                            params.format_frame_response(Some(image_id), frame_num, true, "OK")
                        {
                            self.pending_responses.extend_from_slice(&resp);
                        }
                    }
                    Err((code, msg)) => {
                        let err_msg = format!("{code}:{msg}");
                        if let Some(resp) = params.format_response(None, false, &err_msg) {
                            self.pending_responses.extend_from_slice(&resp);
                        }
                    }
                },
                'c' => match self.execute_kitty_compose(&params) {
                    Ok(image_id) => {
                        if let Some(resp) = params.format_response(Some(image_id), true, "OK") {
                            self.pending_responses.extend_from_slice(&resp);
                        }
                    }
                    Err((code, msg)) => {
                        let err_msg = format!("{code}:{msg}");
                        if let Some(resp) = params.format_response(None, false, &err_msg) {
                            self.pending_responses.extend_from_slice(&resp);
                        }
                    }
                },
                'a' => match self.execute_kitty_animate(&params) {
                    Ok(image_id) => {
                        if let Some(resp) = params.format_response(Some(image_id), true, "OK") {
                            self.pending_responses.extend_from_slice(&resp);
                        }
                    }
                    Err((code, msg)) => {
                        let err_msg = format!("{code}:{msg}");
                        if let Some(resp) = params.format_response(None, false, &err_msg) {
                            self.pending_responses.extend_from_slice(&resp);
                        }
                    }
                },
                _ => {
                    if let Some(resp) =
                        params.format_response(None, false, "EINVAL:Unsupported Kitty action")
                    {
                        self.pending_responses.extend_from_slice(&resp);
                    }
                }
            },
        }
    }

    fn execute_kitty_put(
        &mut self,
        params: &KittyControlParams,
        image_id: u32,
    ) -> Result<(), (&'static str, &'static str)> {
        let Some(stored) = self.grid.kitty_images.get(&image_id).cloned() else {
            return Err(("ENOENT", "Put command refers to non-existent image"));
        };

        let sx = params.x.min(stored.width_px.saturating_sub(1));
        let sy = params.y.min(stored.height_px.saturating_sub(1));
        let sw = if params.w == 0 {
            stored.width_px.saturating_sub(sx)
        } else {
            params.w.min(stored.width_px.saturating_sub(sx))
        }
        .max(1);
        let sh = if params.h == 0 {
            stored.height_px.saturating_sub(sy)
        } else {
            params.h.min(stored.height_px.saturating_sub(sy))
        }
        .max(1);

        let display_cols = (params.cols > 0).then_some(params.cols);
        let display_rows = (params.rows > 0).then_some(params.rows);

        if params.unicode_placeholder {
            let vp = VirtualPlacement {
                image_id,
                placement_id: params.placement_id,
                cols: display_cols,
                rows: display_rows,
                src_rect: [sx, sy, sw, sh],
            };
            self.grid
                .virtual_placements
                .insert((image_id, params.placement_id), vp);
            self.grid.active_mut().images_dirty = true;
            return Ok(());
        }

        // Flush pending auto-wrap if placing directly at the cursor with cursor movement enabled.
        if params.parent_id == 0
            && params.cursor_policy == 0
            && self.grid.active().cursor.pending_wrap
        {
            if self.auto_wrap {
                let bg = self.bg;
                let active = self.grid.active_mut();
                let r = active.cursor.row;
                active.grid[r].is_wrapped = true;
                active.newline_with_bg(bg);
            } else {
                self.grid.active_mut().cursor.pending_wrap = false;
            }
        }

        let (anchor_row, anchor_col) = if params.parent_id != 0 {
            let parent = self
                .grid
                .active()
                .images
                .iter()
                .rev()
                .find(|p| {
                    p.image_id == params.parent_id
                        && (params.parent_placement_id == 0
                            || p.placement_id == params.parent_placement_id)
                })
                .ok_or(("ENOENT", "Parent placement not found"))?;
            let max_col = self.grid.active().cols.saturating_sub(1) as isize;
            let r = parent.row + params.parent_offset_v as isize;
            let c =
                (parent.col as isize + params.parent_offset_h as isize).clamp(0, max_col) as usize;
            (r, c)
        } else {
            let cur = &self.grid.active().cursor;
            (cur.row as isize, cur.col)
        };

        let cell_w = self.grid.cell_width_px.max(1.0);
        let cell_h = self.grid.cell_height_px.max(1.0);

        let mut img = GraphicImage {
            id: stored.texture_id,
            image_id,
            image_number: stored.image_number,
            placement_id: params.placement_id,
            row: anchor_row,
            col: anchor_col,
            width_px: stored.width_px,
            height_px: stored.height_px,
            src_rect: [sx, sy, sw, sh],
            cell_offset: [params.cell_x_offset, params.cell_y_offset],
            display_cols,
            display_rows,
            custom_display_cells: None,
            width_cells: 1,
            height_cells: 1,
            rgba_data: stored.rgba_data,
            z_index: params.z_index,
        };

        let [off_x, off_y, disp_w, disp_h] = img.compute_display_box(cell_w, cell_h);
        img.width_cells = display_cols
            .map(|c| c as usize)
            .unwrap_or_else(|| (((off_x + disp_w) / cell_w).ceil() as usize).max(1));
        img.height_cells = display_rows
            .map(|r| r as usize)
            .unwrap_or_else(|| (((off_y + disp_h) / cell_h).ceil() as usize).max(1));

        let width_cells = img.width_cells;
        let height_cells = img.height_cells;

        if params.placement_id != 0 {
            self.grid
                .active_mut()
                .images
                .retain(|p| !(p.image_id == image_id && p.placement_id == params.placement_id));
        }

        info!(
            "Placed Kitty Graphics image id={} ({}x{} px, {}x{} cells) at ({}, {})",
            image_id,
            img.width_px,
            img.height_px,
            width_cells,
            height_cells,
            anchor_row,
            anchor_col
        );
        self.grid.active_mut().add_image(img);

        if params.cursor_policy == 0 && params.parent_id == 0 {
            let bg = self.bg;
            let auto_wrap = self.auto_wrap;
            let active = self.grid.active_mut();
            for _ in 0..height_cells.saturating_sub(1) {
                active.linefeed_with_bg(bg);
            }
            let end_col = anchor_col + width_cells;
            if end_col < active.cols {
                active.cursor.col = end_col;
                active.cursor.pending_wrap = false;
            } else {
                active.cursor.col = active.cols.saturating_sub(1);
                active.cursor.pending_wrap = auto_wrap;
            }
            active.last_placeholder_pos = None;
        }

        Ok(())
    }

    fn execute_kitty_delete(&mut self, params: &KittyControlParams) {
        let sel = params.delete_target;
        let free_data = sel.is_ascii_uppercase();
        let kind = sel.to_ascii_lowercase();

        let cur_row = self.grid.active().cursor.row as isize;
        let cur_col = self.grid.active().cursor.col;

        let mut candidate_ids: Vec<u32> = Vec::new();

        let changed = match kind {
            'a' => {
                // Delete all visible placements on the active screen.
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    let visible = p.row + (p.height_cells.max(1) as isize) > 0
                        && p.row < active.rows as isize;
                    if visible {
                        if p.image_id != 0 {
                            candidate_ids.push(p.image_id);
                        }
                        false
                    } else {
                        true
                    }
                });
                if active.images.len() != before {
                    active.images_dirty = true;
                }
                if free_data {
                    let vp_before = self.grid.virtual_placements.len();
                    let all_ids: Vec<u32> = self.grid.kitty_images.keys().copied().collect();
                    self.grid.virtual_placements.clear();
                    if self.grid.virtual_placements.len() != vp_before {
                        self.grid.active_mut().images_dirty = true;
                    }
                    for id in all_ids {
                        if !self.grid.is_kitty_image_referenced(id) {
                            self.grid.remove_stored_kitty_image(id);
                        }
                    }
                }
                return;
            }
            'i' => {
                let target_id = params.image_id;
                if target_id == 0 {
                    return;
                }
                candidate_ids.push(target_id);
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    !(p.image_id == target_id
                        && (params.placement_id == 0 || p.placement_id == params.placement_id))
                });
                let images_changed = active.images.len() != before;
                let vp_before = self.grid.virtual_placements.len();
                if params.placement_id == 0 {
                    self.grid
                        .virtual_placements
                        .retain(|&(iid, _), _| iid != target_id);
                } else {
                    self.grid
                        .virtual_placements
                        .remove(&(target_id, params.placement_id));
                }
                images_changed || self.grid.virtual_placements.len() != vp_before
            }
            'n' => {
                let Some(&target_id) = self.grid.kitty_number_to_id.get(&params.image_number)
                else {
                    return;
                };
                candidate_ids.push(target_id);
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    !(p.image_id == target_id
                        && (params.placement_id == 0 || p.placement_id == params.placement_id))
                });
                let images_changed = active.images.len() != before;
                let vp_before = self.grid.virtual_placements.len();
                if params.placement_id == 0 {
                    self.grid
                        .virtual_placements
                        .retain(|&(iid, _), _| iid != target_id);
                } else {
                    self.grid
                        .virtual_placements
                        .remove(&(target_id, params.placement_id));
                }
                images_changed || self.grid.virtual_placements.len() != vp_before
            }
            'c' => {
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    if p.intersects_cell(cur_row, cur_col) {
                        if p.image_id != 0 {
                            candidate_ids.push(p.image_id);
                        }
                        false
                    } else {
                        true
                    }
                });
                active.images.len() != before
            }
            'p' | 'q' => {
                // 1-based cell coordinates `(y, x)`, plus `z_index` match for `q`.
                if params.x == 0 || params.y == 0 {
                    return;
                }
                let target_row = (params.y - 1) as isize;
                let target_col = (params.x - 1) as usize;
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    let hit = p.intersects_cell(target_row, target_col)
                        && (kind != 'q' || p.z_index == params.z_index);
                    if hit {
                        if p.image_id != 0 {
                            candidate_ids.push(p.image_id);
                        }
                        false
                    } else {
                        true
                    }
                });
                active.images.len() != before
            }
            'r' => {
                let lo = params.x;
                let hi = params.y;
                if lo == 0 || hi < lo {
                    return;
                }
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    if p.image_id >= lo && p.image_id <= hi {
                        candidate_ids.push(p.image_id);
                        false
                    } else {
                        true
                    }
                });
                let images_changed = active.images.len() != before;
                for &id in self.grid.kitty_images.keys() {
                    if id >= lo && id <= hi {
                        candidate_ids.push(id);
                    }
                }
                let vp_before = self.grid.virtual_placements.len();
                self.grid
                    .virtual_placements
                    .retain(|&(iid, _), _| !(iid >= lo && iid <= hi));
                images_changed || self.grid.virtual_placements.len() != vp_before
            }
            'x' => {
                if params.x == 0 {
                    return;
                }
                let target_col = (params.x - 1) as usize;
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    let hit = p.row + (p.height_cells.max(1) as isize) > 0
                        && p.row < active.rows as isize
                        && target_col >= p.col
                        && target_col < p.col + p.width_cells.max(1);
                    if hit {
                        if p.image_id != 0 {
                            candidate_ids.push(p.image_id);
                        }
                        false
                    } else {
                        true
                    }
                });
                active.images.len() != before
            }
            'y' => {
                if params.y == 0 {
                    return;
                }
                let target_row = (params.y - 1) as isize;
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    let hit = target_row >= p.row
                        && target_row < p.row + (p.height_cells.max(1) as isize);
                    if hit {
                        if p.image_id != 0 {
                            candidate_ids.push(p.image_id);
                        }
                        false
                    } else {
                        true
                    }
                });
                active.images.len() != before
            }
            'z' => {
                let active = self.grid.active_mut();
                let before = active.images.len();
                active.images.retain(|p| {
                    let visible = p.row + (p.height_cells.max(1) as isize) > 0
                        && p.row < active.rows as isize;
                    if visible && p.z_index == params.z_index {
                        if p.image_id != 0 {
                            candidate_ids.push(p.image_id);
                        }
                        false
                    } else {
                        true
                    }
                });
                active.images.len() != before
            }
            'f' => {
                let target_ids: Vec<u32> = if params.image_id != 0 {
                    vec![params.image_id]
                } else if params.image_number != 0 {
                    self.grid
                        .kitty_number_to_id
                        .get(&params.image_number)
                        .copied()
                        .into_iter()
                        .collect()
                } else {
                    // `i=0` and `I=0`: apply to all stored Kitty images.
                    self.grid.kitty_images.keys().copied().collect()
                };

                let mut to_refresh = Vec::new();
                for id in target_ids {
                    if let Some(stored) = self.grid.kitty_images.get_mut(&id) {
                        let was_active_nonzero = stored.active_frame != 0;
                        stored.animation_state = AnimationState::Stopped;
                        stored.next_frame_at = None;
                        stored.loops_completed = 0;

                        if free_data {
                            // Uppercase `d=F`: drop all extra animation frames and reclaim storage bytes.
                            let old_bytes = stored.byte_len();
                            if stored.frames.len() > 1 {
                                stored.frames.truncate(1);
                                stored.frames.shrink_to_fit();
                            }
                            if !stored.frames.is_empty() {
                                stored.active_frame = 0;
                                stored.rgba_data = Arc::clone(&stored.frames[0].rgba_data);
                            }
                            let new_bytes = stored.byte_len();
                            self.grid.kitty_storage_bytes = self
                                .grid
                                .kitty_storage_bytes
                                .saturating_sub(old_bytes.saturating_sub(new_bytes));
                            if was_active_nonzero || old_bytes != new_bytes {
                                to_refresh.push(id);
                            }
                        } else if !stored.frames.is_empty() {
                            // Lowercase `d=f`: stop animation and reset display to base frame without freeing extra frames.
                            stored.active_frame = 0;
                            stored.rgba_data = Arc::clone(&stored.frames[0].rgba_data);
                            if was_active_nonzero {
                                to_refresh.push(id);
                            }
                        }
                    }
                }
                for id in to_refresh {
                    self.refresh_kitty_texture_bindings(id);
                }
                return;
            }
            _ => return,
        };

        if changed {
            self.grid.active_mut().images_dirty = true;
        }

        if free_data {
            candidate_ids.sort_unstable();
            candidate_ids.dedup();
            for id in candidate_ids {
                if !self.grid.is_kitty_image_referenced(id) {
                    self.grid.remove_stored_kitty_image(id);
                }
            }
        }
    }

    fn resolve_target_kitty_id(
        &self,
        params: &KittyControlParams,
    ) -> Result<u32, (&'static str, &'static str)> {
        if params.image_id != 0 {
            if self.grid.kitty_images.contains_key(&params.image_id) {
                Ok(params.image_id)
            } else {
                Err(("ENOENT", "Image ID not found"))
            }
        } else if params.image_number != 0 {
            self.grid
                .kitty_number_to_id
                .get(&params.image_number)
                .copied()
                .ok_or(("ENOENT", "Image number not found"))
        } else {
            Err(("EINVAL", "Image ID or number is required"))
        }
    }

    fn refresh_kitty_texture_bindings(&mut self, image_id: u32) {
        let new_tex_id = self.grid.alloc_texture_id();
        let Some(stored) = self.grid.kitty_images.get_mut(&image_id) else {
            return;
        };
        stored.texture_id = new_tex_id;
        let rgba_arc = Arc::clone(&stored.rgba_data);

        for buf in [&mut self.grid.primary, &mut self.grid.alternate] {
            let mut touched = false;
            for p in &mut buf.images {
                if p.image_id == image_id {
                    p.id = new_tex_id;
                    p.rgba_data = Arc::clone(&rgba_arc);
                    touched = true;
                }
            }
            if touched {
                buf.images_dirty = true;
            }
        }
        self.grid.active_mut().images_dirty = true;
    }

    fn execute_kitty_frame(
        &mut self,
        params: &KittyControlParams,
        payload: Vec<u8>,
    ) -> Result<(u32, u32), (&'static str, &'static str)> {
        let image_id = self.resolve_target_kitty_id(params)?;
        let (img_w, img_h) = {
            let stored = self
                .grid
                .kitty_images
                .get(&image_id)
                .ok_or(("ENOENT", "Image not found"))?;
            (stored.width_px, stored.height_px)
        };

        let mut frame_params = params.clone();
        if frame_params.data_width == 0 {
            frame_params.data_width = img_w;
        }
        if frame_params.data_height == 0 {
            frame_params.data_height = img_h;
        }

        let (patch_w, patch_h, patch_rgba) = if payload.is_empty() && frame_params.medium == 'd' {
            (0, 0, Vec::new())
        } else {
            let raw = load_transmission_payload(&frame_params, payload)?;
            decode_kitty_pixels(&frame_params, raw)?
        };

        let overwrite = params.cell_x_offset == 1;
        let explicit_gap_ms = if params.has_z {
            Some(if params.z_index < 0 {
                0
            } else {
                params.z_index as u32
            })
        } else {
            None
        };
        let fill = params.cell_y_offset.to_be_bytes();

        let (frame_num, old_bytes, new_bytes) = {
            let stored = self
                .grid
                .kitty_images
                .get_mut(&image_id)
                .ok_or(("ENOENT", "Image not found"))?;
            let old_bytes = stored.byte_len();

            let edit_idx = if params.cols > 0 {
                let idx = (params.cols - 1) as usize;
                if idx < stored.frames.len() {
                    Some(idx)
                } else {
                    None
                }
            } else {
                None
            };

            let frame_num = if let Some(idx) = edit_idx {
                let mut canvas = (*stored.frames[idx].rgba_data).clone();
                if patch_w > 0 && patch_h > 0 {
                    composite_rgba_patch(
                        &mut canvas,
                        img_w,
                        img_h,
                        &patch_rgba,
                        patch_w,
                        patch_h,
                        params.x,
                        params.y,
                        overwrite,
                    );
                }
                let arc = Arc::new(canvas);
                stored.frames[idx].rgba_data = Arc::clone(&arc);
                if let Some(gap) = explicit_gap_ms {
                    stored.frames[idx].gap_ms = gap;
                }
                if stored.active_frame == idx {
                    stored.rgba_data = arc;
                }
                (idx + 1) as u32
            } else {
                let mut canvas = if params.rows > 0 {
                    let base_idx = (params.rows - 1) as usize;
                    if let Some(base) = stored.frames.get(base_idx) {
                        (*base.rgba_data).clone()
                    } else {
                        fill.repeat((img_w as usize) * (img_h as usize))
                    }
                } else {
                    fill.repeat((img_w as usize) * (img_h as usize))
                };

                if patch_w > 0 && patch_h > 0 {
                    composite_rgba_patch(
                        &mut canvas,
                        img_w,
                        img_h,
                        &patch_rgba,
                        patch_w,
                        patch_h,
                        params.x,
                        params.y,
                        overwrite,
                    );
                }
                let frame_num = (stored.frames.len() + 1) as u32;
                let arc = Arc::new(canvas);
                let gap_ms = match explicit_gap_ms {
                    Some(0) if params.z_index < 0 => 0,
                    Some(g) if g > 0 => g,
                    _ => 40,
                };
                stored.frames.push(AnimationFrame {
                    frame_number: frame_num,
                    rgba_data: arc,
                    gap_ms,
                });
                // If an image in `Loading` mode was parked at the previous last frame waiting
                // for new frames, schedule advancing into the newly arrived frame.
                if stored.animation_state == AnimationState::Loading
                    && stored.next_frame_at.is_none()
                {
                    let cur_gap = stored
                        .frames
                        .get(stored.active_frame)
                        .map(|f| f.gap_ms.max(1))
                        .unwrap_or(40);
                    stored.next_frame_at = Some(
                        std::time::Instant::now()
                            + std::time::Duration::from_millis(cur_gap as u64),
                    );
                }
                frame_num
            };

            let new_bytes = stored.byte_len();
            (frame_num, old_bytes, new_bytes)
        };

        self.grid.kitty_storage_bytes = self
            .grid
            .kitty_storage_bytes
            .saturating_sub(old_bytes)
            .saturating_add(new_bytes);
        self.grid.enforce_kitty_storage_quota(image_id);
        self.refresh_kitty_texture_bindings(image_id);
        Ok((image_id, frame_num))
    }

    fn execute_kitty_compose(
        &mut self,
        params: &KittyControlParams,
    ) -> Result<u32, (&'static str, &'static str)> {
        let image_id = self.resolve_target_kitty_id(params)?;
        let overwrite = params.cursor_policy == 1;

        {
            let stored = self
                .grid
                .kitty_images
                .get_mut(&image_id)
                .ok_or(("ENOENT", "Image not found"))?;

            let src_idx = params.rows.saturating_sub(1) as usize;
            let dst_idx = params.cols.saturating_sub(1) as usize;
            if src_idx >= stored.frames.len() || dst_idx >= stored.frames.len() {
                return Err(("ENOENT", "Animation frame index out of range"));
            }

            let img_w = stored.width_px;
            let img_h = stored.height_px;
            let sx = params.x.min(img_w);
            let sy = params.y.min(img_h);
            let copy_w = if params.w == 0 {
                img_w.saturating_sub(sx)
            } else {
                params.w.min(img_w.saturating_sub(sx))
            };
            let copy_h = if params.h == 0 {
                img_h.saturating_sub(sy)
            } else {
                params.h.min(img_h.saturating_sub(sy))
            };

            if copy_w > 0 && copy_h > 0 {
                let src_buf = &stored.frames[src_idx].rgba_data;
                let stride = img_w as usize * 4;
                let mut rect_bytes = Vec::with_capacity((copy_w * copy_h * 4) as usize);
                for r in 0..copy_h as usize {
                    let start = (sy as usize + r) * stride + (sx as usize) * 4;
                    rect_bytes.extend_from_slice(&src_buf[start..start + (copy_w as usize) * 4]);
                }

                let mut dst_canvas = (*stored.frames[dst_idx].rgba_data).clone();
                composite_rgba_patch(
                    &mut dst_canvas,
                    img_w,
                    img_h,
                    &rect_bytes,
                    copy_w,
                    copy_h,
                    params.cell_x_offset,
                    params.cell_y_offset,
                    overwrite,
                );
                let arc = Arc::new(dst_canvas);
                stored.frames[dst_idx].rgba_data = Arc::clone(&arc);
                if stored.active_frame == dst_idx {
                    stored.rgba_data = arc;
                }
            }
        }

        self.refresh_kitty_texture_bindings(image_id);
        Ok(image_id)
    }

    fn execute_kitty_animate(
        &mut self,
        params: &KittyControlParams,
    ) -> Result<u32, (&'static str, &'static str)> {
        let image_id = self.resolve_target_kitty_id(params)?;
        let now = std::time::Instant::now();
        let switched = {
            let stored = self
                .grid
                .kitty_images
                .get_mut(&image_id)
                .ok_or(("ENOENT", "Image not found"))?;

            if params.rows > 0 && params.has_z {
                let idx = (params.rows - 1) as usize;
                if let Some(frame) = stored.frames.get_mut(idx) {
                    frame.gap_ms = params.z_index.max(0) as u32;
                }
            }

            if params.data_height > 0 {
                stored.loop_count = params.data_height;
                stored.loops_completed = 0;
            }

            let mut frame_switched = false;
            if params.cols > 0 {
                let idx = (params.cols - 1) as usize;
                if let Some(frame) = stored.frames.get(idx) {
                    stored.active_frame = idx;
                    stored.rgba_data = Arc::clone(&frame.rgba_data);
                    frame_switched = true;
                }
            }

            match params.data_width {
                1 => {
                    stored.animation_state = AnimationState::Stopped;
                    stored.next_frame_at = None;
                }
                2 => {
                    stored.animation_state = AnimationState::Loading;
                    stored.loops_completed = 0;
                    if stored.frames.len() > 1 && stored.active_frame + 1 < stored.frames.len() {
                        let gap = stored
                            .frames
                            .get(stored.active_frame)
                            .map(|f| f.gap_ms.max(1))
                            .unwrap_or(40);
                        stored.next_frame_at =
                            Some(now + std::time::Duration::from_millis(gap as u64));
                    } else {
                        stored.next_frame_at = None;
                    }
                }
                3 => {
                    stored.animation_state = AnimationState::Running;
                    stored.loops_completed = 0;
                    if stored.frames.len() > 1 {
                        let gap = stored
                            .frames
                            .get(stored.active_frame)
                            .map(|f| f.gap_ms.max(1))
                            .unwrap_or(40);
                        stored.next_frame_at =
                            Some(now + std::time::Duration::from_millis(gap as u64));
                    } else {
                        stored.next_frame_at = None;
                    }
                }
                _ => {
                    if frame_switched && stored.animation_state != AnimationState::Stopped {
                        let gap = stored
                            .frames
                            .get(stored.active_frame)
                            .map(|f| f.gap_ms.max(1))
                            .unwrap_or(40);
                        stored.next_frame_at =
                            Some(now + std::time::Duration::from_millis(gap as u64));
                    }
                }
            }

            frame_switched
        };

        if switched {
            self.refresh_kitty_texture_bindings(image_id);
        }
        Ok(image_id)
    }

    /// Advance active Kitty Graphics animations due at or before `now`.
    /// Returns `(any_frame_changed, earliest_next_deadline)`.
    pub fn tick_animations(
        &mut self,
        now: std::time::Instant,
    ) -> (bool, Option<std::time::Instant>) {
        let mut advanced_ids: Vec<u32> = Vec::new();
        let mut earliest_deadline: Option<std::time::Instant> = None;

        for stored in self.grid.kitty_images.values_mut() {
            if stored.animation_state == AnimationState::Stopped || stored.frames.len() <= 1 {
                stored.next_frame_at = None;
                continue;
            }
            if let Some(due) = stored.next_frame_at {
                if now >= due {
                    if stored.active_frame + 1 < stored.frames.len() {
                        stored.active_frame += 1;
                        stored.rgba_data =
                            Arc::clone(&stored.frames[stored.active_frame].rgba_data);
                        advanced_ids.push(stored.image_id);
                        let gap = stored.frames[stored.active_frame].gap_ms.max(1);
                        stored.next_frame_at =
                            Some(now + std::time::Duration::from_millis(gap as u64));
                    } else {
                        match stored.animation_state {
                            AnimationState::Loading => {
                                stored.next_frame_at = None;
                            }
                            AnimationState::Running => {
                                stored.loops_completed = stored.loops_completed.saturating_add(1);
                                let max_loops = if stored.loop_count <= 1 {
                                    None
                                } else {
                                    Some(stored.loop_count - 1)
                                };
                                if let Some(limit) = max_loops {
                                    if stored.loops_completed >= limit {
                                        stored.animation_state = AnimationState::Stopped;
                                        stored.next_frame_at = None;
                                        continue;
                                    }
                                }
                                stored.active_frame = 0;
                                stored.rgba_data = Arc::clone(&stored.frames[0].rgba_data);
                                advanced_ids.push(stored.image_id);
                                let gap = stored.frames[0].gap_ms.max(1);
                                stored.next_frame_at =
                                    Some(now + std::time::Duration::from_millis(gap as u64));
                            }
                            AnimationState::Stopped => {
                                stored.next_frame_at = None;
                            }
                        }
                    }
                }
            }
            if let Some(next) = stored.next_frame_at {
                earliest_deadline = Some(earliest_deadline.map_or(next, |cur| cur.min(next)));
            }
        }

        let dirty = !advanced_ids.is_empty();
        for id in advanced_ids {
            self.refresh_kitty_texture_bindings(id);
        }
        (dirty, earliest_deadline)
    }
}
