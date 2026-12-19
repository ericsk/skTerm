//! Pane-scoped image uploads, cache accounting, and draw planning.

use super::{classify_image_z_layer, ImageZLayer};
use crate::pipeline::{ImageInstance, TerminalPipeline};
use std::collections::HashMap;
use wgpu::{
    Device, Extent3d, Queue, TexelCopyBufferLayout, TextureDimension, TextureFormat, TextureUsages,
};

/// Maximum GPU texture memory retained before LRU eviction (256 MiB).
pub(super) const MAX_GPU_IMAGE_CACHE_BYTES: usize = 256 * 1024 * 1024;

/// Texture IDs are allocated by each ScreenGrid, not by the renderer or the Kitty client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct TextureKey {
    pane_id: u32,
    texture_id: u32,
}

pub(super) struct ImageSource<'a> {
    key: TextureKey,
    width_px: u32,
    height_px: u32,
    rgba_data: &'a [u8],
}

impl<'a> ImageSource<'a> {
    pub(super) fn placement(pane_id: u32, img: &'a skterm_core::GraphicImage) -> Self {
        Self {
            key: TextureKey {
                pane_id,
                texture_id: img.id,
            },
            width_px: img.width_px,
            height_px: img.height_px,
            rgba_data: &img.rgba_data,
        }
    }

    pub(super) fn placeholder(pane_id: u32, img: &'a skterm_core::StoredImage) -> Self {
        Self {
            key: TextureKey {
                pane_id,
                texture_id: img.texture_id,
            },
            width_px: img.width_px,
            height_px: img.height_px,
            rgba_data: &img.rgba_data,
        }
    }

    pub(super) fn upload(
        self,
        device: &Device,
        queue: &Queue,
        pipeline: &TerminalPipeline,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let size = Extent3d {
            width: self.width_px,
            height: self.height_px,
            depth_or_array_layers: 1,
        };
        let TextureKey {
            pane_id,
            texture_id,
        } = self.key;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("skterm_image_{pane_id}_{texture_id}")),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            self.rgba_data,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width_px * 4),
                rows_per_image: Some(self.height_px),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("skterm_image_bg_{pane_id}_{texture_id}")),
            layout: &pipeline.image_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }
}

struct CachedImage<T> {
    resource: T,
    byte_size: usize,
    last_used_frame: u64,
}

/// Cache policy is independent of the surface and creates GPU resources only on misses.
pub(super) struct ImageCache<T> {
    entries: HashMap<TextureKey, CachedImage<T>>,
    bytes: usize,
    frame: u64,
}

impl<T> ImageCache<T> {
    pub(super) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            frame: 0,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }

    pub(super) fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    pub(super) fn ensure_uploaded(
        &mut self,
        mut source: ImageSource<'_>,
        upload: impl FnOnce(ImageSource<'_>) -> T,
    ) -> Option<TextureKey> {
        if source.width_px == 0 || source.height_px == 0 {
            return None;
        }
        let stride = source.width_px.checked_mul(4)? as usize;
        let byte_size = stride.checked_mul(source.height_px as usize)?;
        source.rgba_data = source.rgba_data.get(..byte_size)?;
        let key = source.key;
        let entry = self.entries.entry(key).or_insert_with(|| {
            let resource = upload(source);
            self.bytes = self.bytes.saturating_add(byte_size);
            CachedImage {
                resource,
                byte_size,
                last_used_frame: self.frame,
            }
        });
        entry.last_used_frame = self.frame;
        Some(key)
    }

    pub(super) fn evict_stale(&mut self, budget: usize) {
        if self.bytes <= budget {
            return;
        }
        let mut stale: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.last_used_frame < self.frame)
            .map(|(&key, entry)| (entry.last_used_frame, key))
            .collect();
        stale.sort_unstable_by_key(|&(f, _)| f);
        for (_, victim) in stale {
            if self.bytes <= budget {
                break;
            }
            if let Some(removed) = self.entries.remove(&victim) {
                self.bytes = self.bytes.saturating_sub(removed.byte_size);
            }
        }
    }
}

impl ImageCache<wgpu::BindGroup> {
    pub(super) fn draw_layer(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &TerminalPipeline,
        calls: &[ImageDrawCall],
        range: std::ops::Range<usize>,
    ) {
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(&pipeline.image_pipeline);
        pass.set_vertex_buffer(0, pipeline.image_instance_buffer.slice(..));
        for idx in range {
            let entry = &self.entries[&calls[idx].key];
            pass.set_bind_group(1, &entry.resource, &[]);
            let idx = idx as u32;
            pass.draw(0..6, idx..idx + 1);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ImageDrawCall {
    key: TextureKey,
    z_index: i32,
    order: u32,
    pub(super) instance: ImageInstance,
}

impl ImageDrawCall {
    pub(super) fn sort_by_layer(calls: &mut [Self]) -> (usize, usize) {
        calls.sort_unstable_by_key(|c| (c.z_index, c.order));
        let below_bg_end = calls
            .partition_point(|c| classify_image_z_layer(c.z_index) == ImageZLayer::BelowCellBg);
        let below_text_end =
            calls.partition_point(|c| classify_image_z_layer(c.z_index) != ImageZLayer::AboveText);
        (below_bg_end, below_text_end)
    }

    pub(super) fn push(
        calls: &mut Vec<Self>,
        key: TextureKey,
        z_index: i32,
        instance: ImageInstance,
    ) {
        calls.push(Self {
            key,
            z_index,
            order: calls.len() as u32,
            instance,
        });
    }

    pub(super) fn push_placeholder(
        calls: &mut Vec<Self>,
        key: TextureKey,
        instance: ImageInstance,
    ) {
        // Coalesce adjacent tiles from the same image to avoid subpixel seams.
        if let Some(last) = calls.last_mut() {
            let prev = &mut last.instance;
            if last.key == key
                && last.z_index == 0
                && (prev.rect[1] - instance.rect[1]).abs() < 1e-3
                && (prev.rect[3] - instance.rect[3]).abs() < 1e-3
                && (prev.rect[0] + prev.rect[2] - instance.rect[0]).abs() < 1e-2
                && (prev.uv[1] - instance.uv[1]).abs() < 1e-4
                && (prev.uv[3] - instance.uv[3]).abs() < 1e-4
                && (prev.uv[2] - instance.uv[0]).abs() < 1e-3
            {
                prev.rect[2] += instance.rect[2];
                prev.uv[2] = instance.uv[2];
                return;
            }
        }
        Self::push(calls, key, 0, instance);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::GlyphAtlas;
    use skterm_core::{encode_base64_standard, Terminal};
    use wgpu::{CompositeAlphaMode, PresentMode, SurfaceConfiguration};

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];

    fn terminal(color: [u8; 4]) -> Terminal {
        let mut term = Terminal::new_headless(4, 8, 0);
        let data = encode_base64_standard(&color);
        term.feed_bytes(format!("\x1b_Ga=T,i=42,f=32,s=1,v=1;{data}\x1b\\").as_bytes());
        term
    }

    fn placement(pane_id: u32, term: &Terminal) -> ImageSource<'_> {
        ImageSource::placement(pane_id, &term.grid().active().images[0])
    }

    #[test]
    fn first_textures_stay_distinct_across_reorder_animation_and_eviction() {
        let mut left = terminal(RED);
        let right = terminal(BLUE);
        assert_eq!(
            left.grid().active().images[0].id,
            right.grid().active().images[0].id
        );

        // Exercise the production cache with a single RGBA pixel in place of a GPU resource.
        let mut cache = ImageCache::new();
        let mut uploads = 0;
        let mut upload = |src: ImageSource<'_>| {
            uploads += 1;
            <[u8; 4]>::try_from(src.rgba_data).unwrap()
        };
        cache.begin_frame();
        let red = cache
            .ensure_uploaded(placement(7, &left), &mut upload)
            .unwrap();
        let blue = cache
            .ensure_uploaded(placement(19, &right), &mut upload)
            .unwrap();
        assert_eq!(cache.entries[&red].resource, RED);
        assert_eq!(cache.entries[&blue].resource, BLUE);
        assert_ne!(red, blue);

        cache.begin_frame();
        assert_eq!(
            cache.ensure_uploaded(placement(19, &right), &mut upload),
            Some(blue)
        );
        assert_eq!(
            cache.ensure_uploaded(placement(7, &left), &mut upload),
            Some(red)
        );
        assert_eq!(cache.bytes, 8);

        let frame = encode_base64_standard(&GREEN);
        left.feed_bytes(
            format!("\x1b_Ga=f,i=42,f=32,s=1,v=1,X=1;{frame}\x1b\\\x1b_Ga=a,i=42,c=2\x1b\\")
                .as_bytes(),
        );
        cache.begin_frame();
        let green = cache
            .ensure_uploaded(placement(7, &left), &mut upload)
            .unwrap();
        assert_ne!(green, red);
        let placeholder = ImageSource::placeholder(7, &left.grid().kitty_images[&42]);
        assert_eq!(cache.ensure_uploaded(placeholder, &mut upload), Some(green));
        assert_eq!(
            cache.ensure_uploaded(placement(19, &right), &mut upload),
            Some(blue)
        );
        assert_eq!(uploads, 3);
        assert_eq!(cache.bytes, 12);

        // A tiny budget evicts only the old animation frame, never either current image.
        cache.evict_stale(4);
        assert!(!cache.entries.contains_key(&red));
        assert_eq!(cache.entries[&green].resource, GREEN);
        assert_eq!(cache.entries[&blue].resource, BLUE);
        assert_eq!(cache.bytes, 8);
    }

    #[test]
    fn terminal_reset_does_not_reuse_a_cached_texture_key() {
        let mut term = terminal(RED);
        let before = placement(7, &term).key;
        term.feed_bytes(b"\x1bc");
        assert!(term.grid().active().images.is_empty());
        let data = encode_base64_standard(&BLUE);
        term.feed_bytes(format!("\x1b_Ga=T,i=42,f=32,s=1,v=1;{data}\x1b\\").as_bytes());
        assert_ne!(placement(7, &term).key, before);
    }

    #[test]
    fn offscreen_draw_samples_each_panes_own_texture() {
        let Some((device, queue)) = crate::headless_device() else {
            return;
        };
        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: TextureFormat::Rgba8Unorm,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 2,
            height: 1,
            present_mode: PresentMode::Fifo,
            alpha_mode: CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        let atlas = GlyphAtlas::new(&device, &queue, 14.0, None).unwrap();
        let pipeline = TerminalPipeline::new(&device, &config, &atlas).unwrap();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let mut cache = ImageCache::new();
        cache.begin_frame();
        let mut calls = Vec::new();
        for (x, pane_id, color, z_index) in [(1.0, 19, BLUE, 0), (0.0, 7, RED, -1)] {
            let term = terminal(color);
            let key = cache
                .ensure_uploaded(placement(pane_id, &term), |src| {
                    src.upload(&device, &queue, &pipeline, &sampler)
                })
                .unwrap();
            ImageDrawCall::push(
                &mut calls,
                key,
                z_index,
                ImageInstance {
                    rect: [x, 0.0, 1.0, 1.0],
                    uv: [0.0, 0.0, 1.0, 1.0],
                },
            );
        }
        let (below_bg_end, below_text_end) = ImageDrawCall::sort_by_layer(&mut calls);
        assert_eq!((below_bg_end, below_text_end), (0, 1));
        let instances: Vec<_> = calls.iter().map(|c| c.instance).collect();
        queue.write_buffer(
            &pipeline.image_instance_buffer,
            0,
            bytemuck::cast_slice(&instances),
        );

        let size = Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        };
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: config.format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations::default(),
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &pipeline.bind_group, &[]);
            // Separate ranges also exercise the nonzero first-instance offset of later tiers.
            cache.draw_layer(&mut pass, &pipeline, &calls, below_bg_end..below_text_end);
            cache.draw_layer(&mut pass, &pipeline, &calls, below_text_end..calls.len());
        }
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 8,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: TexelCopyBufferLayout::default(),
            },
            size,
        );
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| result.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let pixels = slice.get_mapped_range().unwrap();
        assert_eq!(&pixels[..4], &RED);
        assert_eq!(&pixels[4..8], &BLUE);
        eprintln!("GPU readback verified: distinct red and blue pane textures");
    }

    #[test]
    fn contiguous_placeholder_tiles_merge_only_within_the_same_pane() {
        let left = terminal(RED);
        let right = terminal(BLUE);
        let mut calls = Vec::new();
        for (x, pane_id, term) in [(0.0, 7, &left), (1.0, 19, &right), (2.0, 19, &right)] {
            let src = ImageSource::placeholder(pane_id, &term.grid().kitty_images[&42]);
            ImageDrawCall::push_placeholder(
                &mut calls,
                src.key,
                ImageInstance {
                    rect: [x, 0.0, 1.0, 1.0],
                    uv: [x * 0.25, 0.0, (x + 1.0) * 0.25, 1.0],
                },
            );
        }
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].key, placement(7, &left).key);
        assert_eq!(calls[0].instance.rect[2], 1.0);
        assert_eq!(calls[1].key, placement(19, &right).key);
        assert_eq!(calls[1].instance.rect[2], 2.0);
        assert_eq!(calls[1].instance.uv, [0.25, 0.0, 0.75, 1.0]);
    }
}
