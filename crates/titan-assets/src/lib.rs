use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;

use lru::LruCache;
use png::{ColorType, Decoder, Transformations};
use thiserror::Error;

const TPAK_MAGIC: &[u8; 4] = b"TPAK";
const TPAK_VERSION: u32 = 1;
pub const DEFAULT_BUDGET_BYTES: usize = 200 * 1024 * 1024;

#[cfg(feature = "embed-assets")]
static EMBEDDED_PAK: &[u8] = include_bytes!("../../../assets/sprites.pak");

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid sprites.pak format: {0}")]
    InvalidFormat(String),
    #[error("animation not found: {0}")]
    AnimationNotFound(String),
    #[error("zstd decompression error: {0}")]
    Zstd(String),
    #[error("PNG decode error: {0}")]
    Png(String),
}

#[derive(Debug, Clone)]
pub struct SpriteFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl SpriteFrame {
    pub fn byte_size(&self) -> usize {
        self.rgba.len()
    }
}

#[derive(Debug, Clone)]
pub struct FrameMeta {
    pub width: u32,
    pub height: u32,
    pub png_offset_in_blob: u32,
    pub png_len: u32,
}

#[derive(Debug, Clone)]
pub struct AnimationMeta {
    pub name: String,
    pub frame_count: u32,
    pub blob_offset: u64,
    pub blob_compressed_len: u64,
    pub blob_uncompressed_len: u64,
    pub frames: Vec<FrameMeta>,
}

enum AssetSource {
    #[cfg(feature = "embed-assets")]
    Embedded(&'static [u8]),
    Owned(Vec<u8>),
}

impl AssetSource {
    fn as_bytes(&self) -> &[u8] {
        match self {
            #[cfg(feature = "embed-assets")]
            Self::Embedded(bytes) => bytes,
            Self::Owned(bytes) => bytes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccentStyle {
    /// Target center hue in degrees [0, 360) for remapped cyan/blue accents.
    pub target_hue_deg: f32,
    /// Saturation multiplier applied to true accent pixels.
    pub sat_scale: f32,
    /// Luminance multiplier applied to true accent pixels (e.g. slightly deeper for Red).
    pub lum_scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteProcessing {
    pub contrast: f32,
    pub vibrance: f32,
    pub hue_shift_deg: f32,
    pub accent_style: Option<AccentStyle>,
    pub oled_shadow_crush: f32,
    pub oled_s_curve: f32,
    pub smooth_edges: bool,
}

impl Default for SpriteProcessing {
    fn default() -> Self {
        Self {
            contrast: 1.06,
            vibrance: 1.24,
            hue_shift_deg: 0.0,
            accent_style: None,
            oled_shadow_crush: 0.035,
            oled_s_curve: 0.24,
            smooth_edges: false,
        }
    }
}

impl SpriteProcessing {
    pub fn cyan() -> Self {
        Self {
            accent_style: Some(AccentStyle {
                target_hue_deg: 192.0,
                sat_scale: 1.08,
                lum_scale: 1.00,
            }),
            ..Default::default()
        }
    }

    pub fn purple() -> Self {
        Self {
            accent_style: Some(AccentStyle {
                target_hue_deg: 268.0,
                sat_scale: 1.12,
                lum_scale: 0.96,
            }),
            ..Default::default()
        }
    }

    pub fn red() -> Self {
        Self {
            accent_style: Some(AccentStyle {
                target_hue_deg: 356.0,
                sat_scale: 1.18,
                lum_scale: 0.90,
            }),
            ..Default::default()
        }
    }

    pub fn green() -> Self {
        Self {
            accent_style: Some(AccentStyle {
                target_hue_deg: 142.0,
                sat_scale: 1.12,
                lum_scale: 0.98,
            }),
            ..Default::default()
        }
    }

    pub fn gold() -> Self {
        Self {
            accent_style: Some(AccentStyle {
                target_hue_deg: 43.0,
                sat_scale: 1.15,
                lum_scale: 1.02,
            }),
            ..Default::default()
        }
    }
}

pub struct AssetStore {
    source: AssetSource,
    manifest: HashMap<String, AnimationMeta>,
    order: Vec<String>,
    cache: LruCache<String, Arc<Vec<SpriteFrame>>>,
    cached_bytes: usize,
    budget_bytes: usize,
    processing: SpriteProcessing,
}

impl AssetStore {
    #[cfg(feature = "embed-assets")]
    pub fn from_embedded(budget_bytes: usize) -> Result<Self, AssetError> {
        Self::from_source(AssetSource::Embedded(EMBEDDED_PAK), budget_bytes)
    }

    pub fn from_file(path: impl AsRef<Path>, budget_bytes: usize) -> Result<Self, AssetError> {
        let data = fs::read(path)?;
        Self::from_source(AssetSource::Owned(data), budget_bytes)
    }

    pub fn from_bytes(bytes: Vec<u8>, budget_bytes: usize) -> Result<Self, AssetError> {
        Self::from_source(AssetSource::Owned(bytes), budget_bytes)
    }

    fn from_source(source: AssetSource, budget_bytes: usize) -> Result<Self, AssetError> {
        let data = source.as_bytes();
        let (manifest, order) = parse_manifest(data)?;
        Ok(Self {
            source,
            manifest,
            order,
            cache: LruCache::new(NonZeroUsize::new(64).expect("non-zero capacity")),
            cached_bytes: 0,
            budget_bytes: budget_bytes.max(1),
            processing: SpriteProcessing::default(),
        })
    }

    pub fn processing(&self) -> SpriteProcessing {
        self.processing
    }

    pub fn set_processing(&mut self, processing: SpriteProcessing) {
        if self.processing != processing {
            self.processing = processing;
            self.cache.clear();
            self.cached_bytes = 0;
        }
    }

    pub fn animation_count(&self) -> usize {
        self.manifest.len()
    }

    pub fn total_frame_count(&self) -> usize {
        self.manifest.values().map(|a| a.frames.len()).sum()
    }

    pub fn animation_names(&self) -> &[String] {
        &self.order
    }

    pub fn animation_meta(&self, name: &str) -> Option<&AnimationMeta> {
        self.manifest.get(name)
    }

    pub fn cached_bytes(&self) -> usize {
        self.cached_bytes
    }

    pub fn budget_bytes(&self) -> usize {
        self.budget_bytes
    }

    pub fn is_cached(&self, name: &str) -> bool {
        self.cache.contains(name)
    }

    pub fn get_animation(&mut self, name: &str) -> Result<Arc<Vec<SpriteFrame>>, AssetError> {
        if let Some(hit) = self.cache.get(name) {
            return Ok(Arc::clone(hit));
        }

        let meta = self
            .manifest
            .get(name)
            .ok_or_else(|| AssetError::AnimationNotFound(name.to_string()))?
            .clone();

        let frames = Arc::new(decode_animation(
            self.source.as_bytes(),
            &meta,
            self.processing,
        )?);
        let entry_bytes = animation_byte_size(&frames);

        let key = name.to_string();
        if let Some((_, evicted)) = self.cache.push(key.clone(), Arc::clone(&frames)) {
            self.cached_bytes = self.cached_bytes.saturating_sub(animation_byte_size(&evicted));
        }
        self.cached_bytes += entry_bytes;
        self.evict_over_budget(&key);

        Ok(frames)
    }

    fn evict_over_budget(&mut self, keep_key: &str) {
        while self.cached_bytes > self.budget_bytes && self.cache.len() > 1 {
            let should_keep_oldest = self
                .cache
                .peek_lru()
                .map(|(k, _)| k.as_str() == keep_key)
                .unwrap_or(false);
            if should_keep_oldest {
                // Promote keep_key so the next oldest entry is evicted instead.
                let _ = self.cache.get(keep_key);
            }
            let Some((evicted_key, evicted_val)) = self.cache.pop_lru() else {
                break;
            };
            if evicted_key == keep_key {
                self.cache.put(evicted_key, evicted_val);
                break;
            }
            self.cached_bytes = self
                .cached_bytes
                .saturating_sub(animation_byte_size(&evicted_val));
        }
    }
}

fn animation_byte_size(frames: &[SpriteFrame]) -> usize {
    frames.iter().map(SpriteFrame::byte_size).sum()
}

struct ByteReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], AssetError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| AssetError::InvalidFormat("offset overflow".into()))?;
        if end > self.buf.len() {
            return Err(AssetError::InvalidFormat("unexpected EOF in manifest".into()));
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u16(&mut self) -> Result<u16, AssetError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, AssetError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, AssetError> {
        let b = self.read_bytes(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

fn parse_manifest(data: &[u8]) -> Result<(HashMap<String, AnimationMeta>, Vec<String>), AssetError> {
    let mut r = ByteReader::new(data);
    let magic = r.read_bytes(4)?;
    if magic != TPAK_MAGIC {
        return Err(AssetError::InvalidFormat("bad TPAK magic".into()));
    }
    let version = r.read_u32()?;
    if version != TPAK_VERSION {
        return Err(AssetError::InvalidFormat(format!(
            "unsupported TPAK version {version}"
        )));
    }
    let anim_count = r.read_u32()? as usize;
    let mut map = HashMap::with_capacity(anim_count);
    let mut order = Vec::with_capacity(anim_count);

    for _ in 0..anim_count {
        let name_len = r.read_u16()? as usize;
        let name_bytes = r.read_bytes(name_len)?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| AssetError::InvalidFormat("invalid UTF-8 animation name".into()))?;
        let frame_count = r.read_u32()?;
        let blob_offset = r.read_u64()?;
        let blob_compressed_len = r.read_u64()?;
        let blob_uncompressed_len = r.read_u64()?;

        let mut frames = Vec::with_capacity(frame_count as usize);
        for _ in 0..frame_count {
            frames.push(FrameMeta {
                width: r.read_u32()?,
                height: r.read_u32()?,
                png_offset_in_blob: r.read_u32()?,
                png_len: r.read_u32()?,
            });
        }

        let end_u64 = blob_offset
            .checked_add(blob_compressed_len)
            .ok_or_else(|| AssetError::InvalidFormat("blob range overflow".into()))?;
        if usize::try_from(end_u64).unwrap_or(usize::MAX) > data.len() {
            return Err(AssetError::InvalidFormat(format!(
                "blob out of bounds for {name}"
            )));
        }

        order.push(name.clone());
        map.insert(
            name.clone(),
            AnimationMeta {
                name,
                frame_count,
                blob_offset,
                blob_compressed_len,
                blob_uncompressed_len,
                frames,
            },
        );
    }

    Ok((map, order))
}

fn decode_animation(
    data: &[u8],
    meta: &AnimationMeta,
    processing: SpriteProcessing,
) -> Result<Vec<SpriteFrame>, AssetError> {
    let start = meta.blob_offset as usize;
    let end = start + meta.blob_compressed_len as usize;
    let compressed = &data[start..end];
    let capacity = usize::try_from(meta.blob_uncompressed_len)
        .map_err(|_| AssetError::Zstd("blob too large for address space".into()))?;
    let blob = zstd::bulk::decompress(compressed, capacity)
        .map_err(|e| AssetError::Zstd(e.to_string()))?;

    let mut out = Vec::with_capacity(meta.frames.len());
    for f in &meta.frames {
        let f_start = f.png_offset_in_blob as usize;
        let f_end = f_start + f.png_len as usize;
        if f_end > blob.len() {
            return Err(AssetError::InvalidFormat(format!(
                "frame slice out of bounds in {}",
                meta.name
            )));
        }
        let mut frame = decode_png_rgba(&blob[f_start..f_end])?;
        post_process_rgba(frame.width, frame.height, &mut frame.rgba, processing);
        out.push(frame);
    }
    Ok(out)
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = 0.5 * (max + min);
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h.rem_euclid(360.0), s, l)
}

fn hue_to_rgb(p: f32, q: f32, t: f32) -> f32 {
    let t = t.rem_euclid(1.0);
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s < 1e-6 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hk = h / 360.0;
    (
        hue_to_rgb(p, q, hk + 1.0 / 3.0),
        hue_to_rgb(p, q, hk),
        hue_to_rgb(p, q, hk - 1.0 / 3.0),
    )
}

pub fn heal_narrow_vertical_slits(width: u32, height: u32, rgba: &mut [u8]) {
    let w = width as usize;
    let h = height as usize;
    if w < 6 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }

    for y in 0..h {
        let row = y * w;
        let mut x = 0usize;
        while x < w {
            if rgba[(row + x) * 4 + 3] < 220 {
                let x0 = x;
                while x < w && rgba[(row + x) * 4 + 3] < 220 {
                    x += 1;
                }
                let x1 = x - 1;
                let run_len = x1 - x0 + 1;
                if run_len <= 4 && x0 >= 2 && x1 + 2 < w {
                    let left_ok = rgba[(row + x0 - 1) * 4 + 3] >= 220
                        && rgba[(row + x0 - 2) * 4 + 3] >= 220;
                    let right_ok = rgba[(row + x1 + 1) * 4 + 3] >= 220
                        && rgba[(row + x1 + 2) * 4 + 3] >= 220;
                    if left_ok && right_ok {
                        let lp = (row + x0 - 1) * 4;
                        let rp = (row + x1 + 1) * 4;
                        let (lr, lg, lb) = (rgba[lp] as f32, rgba[lp + 1] as f32, rgba[lp + 2] as f32);
                        let (rr, rg, rb) = (rgba[rp] as f32, rgba[rp + 1] as f32, rgba[rp + 2] as f32);
                        let span = (run_len + 1) as f32;
                        for (offset, gx) in (x0..=x1).enumerate() {
                            let t = (offset + 1) as f32 / span;
                            let p = (row + gx) * 4;
                            rgba[p] = (lr + (rr - lr) * t).round() as u8;
                            rgba[p + 1] = (lg + (rg - lg) * t).round() as u8;
                            rgba[p + 2] = (lb + (rb - lb) * t).round() as u8;
                            rgba[p + 3] = 255;
                        }
                    }
                }
            } else {
                x += 1;
            }
        }
    }
}

#[inline]
fn magenta_excess(r: u8, g: u8, b: u8) -> i32 {
    (r.min(b) as i32) - (g as i32)
}

#[inline]
fn is_magenta_fringe(r: u8, g: u8, b: u8) -> bool {
    magenta_excess(r, g, b) >= 14 && (r as i32 - b as i32) <= 32
}

fn avg_clean_opaque_neighbor(
    orig: &[u8],
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    radius: isize,
) -> Option<(u8, u8, u8)> {
    let mut sum_r = 0u32;
    let mut sum_g = 0u32;
    let mut sum_b = 0u32;
    let mut count = 0u32;
    for dy in -radius..=radius {
        let ny = y as isize + dy;
        if ny < 0 || ny >= h as isize {
            continue;
        }
        for dx in -radius..=radius {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = x as isize + dx;
            if nx < 0 || nx >= w as isize {
                continue;
            }
            let p = ((ny as usize) * w + (nx as usize)) * 4;
            let na = orig[p + 3];
            if na >= 220 && !is_magenta_fringe(orig[p], orig[p + 1], orig[p + 2]) {
                sum_r += orig[p] as u32;
                sum_g += orig[p + 1] as u32;
                sum_b += orig[p + 2] as u32;
                count += 1;
            }
        }
    }
    if count > 0 {
        Some((
            (sum_r / count) as u8,
            (sum_g / count) as u8,
            (sum_b / count) as u8,
        ))
    } else {
        None
    }
}

/// Remove residual `#ff00ff` chroma-key fringe/spill around sprite edges without affecting
/// interior artwork or downstream `Purple` accent hue shifts.
pub fn defringe_magenta_edges(width: u32, height: u32, rgba: &mut [u8]) {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }

    let has_magenta = rgba
        .chunks_exact(4)
        .any(|px| px[3] > 0 && is_magenta_fringe(px[0], px[1], px[2]));
    if !has_magenta {
        return;
    }

    let orig = rgba.to_vec();

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let p = idx * 4;
            let (r, g, b, orig_a) = (orig[p], orig[p + 1], orig[p + 2], orig[p + 3]);
            if orig_a == 0 || !is_magenta_fringe(r, g, b) {
                continue;
            }

            let mut is_edge = orig_a < 255 || x < 2 || x + 2 >= w || y < 2 || y + 2 >= h;
            if !is_edge {
                'edge_check: for dy in -2isize..=2 {
                    let ny = (y as isize + dy) as usize;
                    for dx in -2isize..=2 {
                        let nx = (x as isize + dx) as usize;
                        if orig[(ny * w + nx) * 4 + 3] < 128 {
                            is_edge = true;
                            break 'edge_check;
                        }
                    }
                }
            }
            if !is_edge {
                continue;
            }

            let excess = magenta_excess(r, g, b);
            let clean_neighbor = avg_clean_opaque_neighbor(&orig, w, h, x, y, 1)
                .or_else(|| avg_clean_opaque_neighbor(&orig, w, h, x, y, 2));

            if orig_a < 220 {
                if excess >= 40 && orig_a < 180 {
                    rgba[p + 3] = 0;
                } else if let Some((ar, ag, ab)) = clean_neighbor {
                    rgba[p] = ar;
                    rgba[p + 1] = ag;
                    rgba[p + 2] = ab;
                    if excess >= 40 {
                        rgba[p + 3] = ((orig_a as u16) / 2) as u8;
                    }
                } else if excess >= 40 {
                    rgba[p + 3] = 0;
                } else {
                    rgba[p] = r.min(g);
                    rgba[p + 2] = b.min(g);
                }
            } else if let Some((ar, ag, ab)) = clean_neighbor {
                rgba[p] = ar;
                rgba[p + 1] = ag;
                rgba[p + 2] = ab;
            } else {
                rgba[p] = r.min(g);
                rgba[p + 2] = b.min(g);
            }
        }
    }
}

#[inline]
fn oled_tone_curve(v: f32, shadow_crush: f32, s_curve: f32) -> f32 {
    let crush = shadow_crush.clamp(0.0, 0.25);
    let c = ((v - crush) / (1.0 - crush)).clamp(0.0, 1.0);
    let smooth = c * c * (3.0 - 2.0 * c);
    (c + (smooth - c) * s_curve.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

pub fn post_process_rgba(width: u32, height: u32, rgba: &mut [u8], proc_cfg: SpriteProcessing) {
    const BASE_CYAN_HUE: f32 = 192.0;

    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }

    heal_narrow_vertical_slits(width, height, rgba);
    defringe_magenta_edges(width, height, rgba);

    // Pass A: Strict neutral-preserving accent recoloring, chromatic vibrance, and OLED contrast.
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max - min;
        let hsv_sat = if max > 1e-6 { chroma / max } else { 0.0 };

        let (mut hue, mut sat, mut lum) = rgb_to_hsl(r, g, b);
        let is_true_accent = (162.0..=230.0).contains(&hue) && chroma >= 0.18 && hsv_sat >= 0.22;

        if is_true_accent {
            if let Some(style) = proc_cfg.accent_style {
                hue = (style.target_hue_deg + (hue - BASE_CYAN_HUE) * 0.45).rem_euclid(360.0);
                sat = (sat * style.sat_scale).clamp(0.0, 1.0);
                lum = (lum * style.lum_scale).clamp(0.0, 1.0);
            } else if proc_cfg.hue_shift_deg.abs() > 0.1 {
                hue = (hue + proc_cfg.hue_shift_deg).rem_euclid(360.0);
            }
            if (proc_cfg.vibrance - 1.0).abs() > 0.001 && sat > 0.01 {
                let boost = 1.0 + (proc_cfg.vibrance - 1.0) * (1.0 - sat);
                sat = (sat * boost).clamp(0.0, 1.0);
            }
        } else if chroma >= 0.12 {
            // Non-accent chromatic artwork (e.g. balloons, basketball, fireworks): gentle vibrance only.
            if (proc_cfg.vibrance - 1.0).abs() > 0.001 && sat > 0.01 {
                let boost = 1.0 + (proc_cfg.vibrance - 1.0) * 0.75 * (1.0 - sat);
                sat = (sat * boost).clamp(0.0, 1.0);
            }
        }

        let (mut rr, mut gg, mut bb) = hsl_to_rgb(hue, sat, lum);
        rr = oled_tone_curve(rr, proc_cfg.oled_shadow_crush, proc_cfg.oled_s_curve);
        gg = oled_tone_curve(gg, proc_cfg.oled_shadow_crush, proc_cfg.oled_s_curve);
        bb = oled_tone_curve(bb, proc_cfg.oled_shadow_crush, proc_cfg.oled_s_curve);

        if (proc_cfg.contrast - 1.0).abs() > 0.001 {
            rr = ((rr - 0.5) * proc_cfg.contrast + 0.5).clamp(0.0, 1.0);
            gg = ((gg - 0.5) * proc_cfg.contrast + 0.5).clamp(0.0, 1.0);
            bb = ((bb - 0.5) * proc_cfg.contrast + 0.5).clamp(0.0, 1.0);
        }
        px[0] = (rr * 255.0).round() as u8;
        px[1] = (gg * 255.0).round() as u8;
        px[2] = (bb * 255.0).round() as u8;
    }

    let orig_a: Vec<u8> = rgba.chunks_exact(4).map(|px| px[3]).collect();

    // Pass B: Soften jagged 1px silhouette tips without blurring the interior.
    if proc_cfg.smooth_edges {
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if orig_a[idx] != 255 {
                    continue;
                }
                let has_transparent_4 = (x > 0 && orig_a[idx - 1] == 0)
                    || (x + 1 < w && orig_a[idx + 1] == 0)
                    || (y > 0 && orig_a[idx - w] == 0)
                    || (y + 1 < h && orig_a[idx + w] == 0);
                if !has_transparent_4 {
                    continue;
                }
                let mut opaque_8 = 0u16;
                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as isize + dx;
                        let ny = y as isize + dy;
                        if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                            let nidx = (ny as usize) * w + (nx as usize);
                            if orig_a[nidx] > 0 {
                                opaque_8 += 1;
                            }
                        }
                    }
                }
                if opaque_8 <= 4 {
                    rgba[idx * 4 + 3] = (140 + opaque_8 * 22).min(235) as u8;
                }
            }
        }
    }

    // Pass C: Color-bleed transparent pixels adjacent to opaque edges so GPU linear filtering
    // never interpolates opaque robot edges with (0, 0, 0) pure black padding.
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if orig_a[idx] != 0 {
                continue;
            }
            let mut sum_r = 0u32;
            let mut sum_g = 0u32;
            let mut sum_b = 0u32;
            let mut count = 0u32;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                        let nidx = (ny as usize) * w + (nx as usize);
                        if orig_a[nidx] > 0 {
                            let p = nidx * 4;
                            sum_r += rgba[p] as u32;
                            sum_g += rgba[p + 1] as u32;
                            sum_b += rgba[p + 2] as u32;
                            count += 1;
                        }
                    }
                }
            }
            if count > 0 {
                let p = idx * 4;
                rgba[p] = (sum_r / count) as u8;
                rgba[p + 1] = (sum_g / count) as u8;
                rgba[p + 2] = (sum_b / count) as u8;
            }
        }
    }
}

fn decode_png_rgba(png_bytes: &[u8]) -> Result<SpriteFrame, AssetError> {
    let mut decoder = Decoder::new(Cursor::new(png_bytes));
    // EXPAND turns indexed palettes + tRNS transparency into full RGBA8 (or RGB8 if no tRNS).
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| AssetError::Png(e.to_string()))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| AssetError::Png(e.to_string()))?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        ColorType::Rgba => raw.to_vec(),
        ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        ColorType::Indexed => {
            return Err(AssetError::Png(
                "unexpected unexpanded indexed PNG after Transformations::EXPAND".into(),
            ));
        }
    };

    Ok(SpriteFrame {
        width: info.width,
        height: info.height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_embedded_counts_and_dimensions() {
        let store = AssetStore::from_embedded(DEFAULT_BUDGET_BYTES).expect("load embedded pak");
        assert_eq!(store.animation_count(), 47);
        assert_eq!(store.total_frame_count(), 2089);

        for name in store.animation_names() {
            let meta = store.animation_meta(name).expect("meta exists");
            assert!(!meta.frames.is_empty(), "empty animation {name}");
            for f in &meta.frames {
                assert!(f.width > 0 && f.height > 0, "zero dim in {name}");
            }
        }
    }

    #[test]
    fn test_alpha_channel_integrity() {
        let mut store = AssetStore::from_embedded(DEFAULT_BUDGET_BYTES).expect("load embedded pak");
        for anim in ["idle", "wave"] {
            let frames = store.get_animation(anim).expect("decode anim");
            assert!(!frames.is_empty());
            let first = &frames[0];
            assert_eq!(
                first.rgba.len(),
                (first.width * first.height * 4) as usize
            );
            let has_transparent = first.rgba.chunks_exact(4).any(|px| px[3] == 0);
            let has_opaque = first.rgba.chunks_exact(4).any(|px| px[3] == 255);
            assert!(has_transparent, "{anim}[0] should have transparent background");
            assert!(has_opaque, "{anim}[0] should have opaque robot pixels");
        }
    }

    #[test]
    fn test_external_file_loading() {
        let pak_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/sprites.pak");
        let store = AssetStore::from_file(pak_path, DEFAULT_BUDGET_BYTES).expect("load file pak");
        assert_eq!(store.animation_count(), 47);
        assert_eq!(store.total_frame_count(), 2089);
    }

    #[test]
    fn test_lru_eviction() {
        // idle (48 * 150 * 207 * 4 ≈ 5.96 MB) alone exceeds 2 MB, so loading subsequent
        // animations must keep evicting previous entries so only the newest remains cached.
        let budget = 2 * 1024 * 1024;
        let mut store = AssetStore::from_embedded(budget).expect("load embedded pak");

        for name in ["idle", "left", "right", "wave", "dance"] {
            let _ = store.get_animation(name).expect("decode anim");
        }
        assert!(!store.is_cached("idle"));
        assert!(!store.is_cached("left"));
        assert!(!store.is_cached("right"));
        assert!(!store.is_cached("wave"));
        assert!(store.is_cached("dance"));

        // With a 55 MB budget, two 2x animations (~23.8 MB each) fit and the oldest gets evicted on the 3rd.
        let mut store2 = AssetStore::from_embedded(55 * 1024 * 1024).expect("load embedded pak");
        let _ = store2.get_animation("idle").unwrap(); // ~23.8 MB
        let _ = store2.get_animation("down").unwrap(); // ~23.8 MB -> ~47.7 MB (both fit)
        assert!(store2.is_cached("idle"));
        assert!(store2.is_cached("down"));
        let _ = store2.get_animation("up").unwrap(); // ~23.8 MB -> would be ~71.5 MB -> evicts idle
        assert!(!store2.is_cached("idle"));
        assert!(store2.is_cached("down"));
        assert!(store2.is_cached("up"));
        assert!(store2.cached_bytes() <= store2.budget_bytes());
    }

    #[test]
    fn test_edge_color_bleed_eliminates_black_halo() {
        // 3x3 image: center pixel is bright cyan (0, 220, 255, 255), surrounding pixels (0, 0, 0, 0)
        let mut rgba = vec![0u8; 3 * 3 * 4];
        let c = (1 * 3 + 1) * 4;
        rgba[c] = 0;
        rgba[c + 1] = 220;
        rgba[c + 2] = 255;
        rgba[c + 3] = 255;

        post_process_rgba(3, 3, &mut rgba, SpriteProcessing::default());

        // Neighboring transparent pixel (0, 0) must remain alpha=0 but carry dilated color != (0,0,0)
        assert_eq!(rgba[3], 0);
        assert!(
            rgba[1] > 100 && rgba[2] > 150,
            "expected color bleed into transparent border, got {:?}",
            &rgba[0..4]
        );
    }

    #[test]
    fn test_accent_theme_recolor_and_cache_invalidation() {
        let mut store = AssetStore::from_embedded(DEFAULT_BUDGET_BYTES).expect("load embedded pak");
        let _ = store.get_animation("idle").expect("decode idle");
        assert!(store.is_cached("idle"));

        store.set_processing(SpriteProcessing {
            hue_shift_deg: 85.0,
            ..Default::default()
        });
        assert!(!store.is_cached("idle"));
        assert_eq!(store.cached_bytes(), 0);

        let recolored = store.get_animation("idle").expect("re-decode idle");
        assert!(!recolored.is_empty());
    }

    #[test]
    fn test_heal_narrow_vertical_slits() {
        // 24x1 row:
        // x=0..=3 opaque (100, 120, 140, 255)
        // x=4..=7 transparent 4px slit -> should be healed to a==255
        // x=8..=11 opaque (100, 120, 140, 255)
        // x=12..=21 transparent 10px real gap -> must remain a==0
        // x=22..=23 opaque
        let w = 24u32;
        let mut rgba = vec![0u8; w as usize * 4];
        for x in [0usize, 1, 2, 3, 8, 9, 10, 11, 22, 23] {
            let p = x * 4;
            rgba[p] = 100;
            rgba[p + 1] = 120;
            rgba[p + 2] = 140;
            rgba[p + 3] = 255;
        }
        heal_narrow_vertical_slits(w, 1, &mut rgba);
        for x in 4..=7 {
            assert_eq!(rgba[x * 4 + 3], 255, "4px interior slit at x={x} should heal");
            assert_eq!(rgba[x * 4], 100);
        }
        for x in 12..=21 {
            assert_eq!(rgba[x * 4 + 3], 0, "10px real gap at x={x} must remain transparent");
        }

        // Verify actual embedded idle[0] arm slits at y=270, x=94 & x=202 are healed
        let mut store = AssetStore::from_embedded(DEFAULT_BUDGET_BYTES).expect("load embedded pak");
        let idle = store.get_animation("idle").expect("decode idle");
        let f0 = &idle[0];
        let w0 = f0.width as usize;
        assert_eq!(f0.rgba[(270 * w0 + 94) * 4 + 3], 255);
        assert_eq!(f0.rgba[(270 * w0 + 202) * 4 + 3], 255);
    }

    #[test]
    fn test_magenta_defringe_preserves_interior_and_purple_theme() {
        // 7x7 image with 1px transparent border around a 5x5 core:
        // - (0, 1): semi-transparent #ff00ff outer halo (255, 6, 255, 50) -> alpha stripped to 0
        // - (1, 1): opaque magenta-spilled edge pixel (200, 120, 220, 240) adjacent to neutral white -> despilled
        // - (3, 3): interior opaque magenta pixel (>2px from transparency) -> preserved untouched
        // - (5, 1): opaque cyan edge pixel (0, 220, 255, 255) under Purple theme (+85 deg) -> becomes vibrant purple
        let w = 7u32;
        let h = 7u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 1..=5 {
            for x in 1..=5 {
                let p = (y * w as usize + x) * 4;
                rgba[p] = 230;
                rgba[p + 1] = 230;
                rgba[p + 2] = 230;
                rgba[p + 3] = 255;
            }
        }
        // Semi-transparent #ff00ff outer halo
        let halo_p = (1 * w as usize + 0) * 4;
        rgba[halo_p] = 255;
        rgba[halo_p + 1] = 6;
        rgba[halo_p + 2] = 255;
        rgba[halo_p + 3] = 50;

        // Opaque magenta-spilled border pixel
        let border_p = (1 * w as usize + 1) * 4;
        rgba[border_p] = 200;
        rgba[border_p + 1] = 120;
        rgba[border_p + 2] = 220;
        rgba[border_p + 3] = 240;

        // Interior magenta pixel (>2px away from any alpha < 128 and >2px from image boundary)
        let mut interior_rgba = vec![0u8; 9 * 9 * 4];
        for y in 1..=7 {
            for x in 1..=7 {
                let p = (y * 9 + x) * 4;
                interior_rgba[p] = 230;
                interior_rgba[p + 1] = 230;
                interior_rgba[p + 2] = 230;
                interior_rgba[p + 3] = 255;
            }
        }
        let center_p = (4 * 9 + 4) * 4;
        interior_rgba[center_p] = 210;
        interior_rgba[center_p + 1] = 80;
        interior_rgba[center_p + 2] = 210;
        interior_rgba[center_p + 3] = 255;
        defringe_magenta_edges(9, 9, &mut interior_rgba);
        assert_eq!(interior_rgba[center_p], 210);
        assert_eq!(interior_rgba[center_p + 1], 80);
        assert_eq!(interior_rgba[center_p + 2], 210);
        assert_eq!(interior_rgba[center_p + 3], 255);

        // Cyan edge pixel under Purple theme
        let cyan_p = (1 * w as usize + 5) * 4;
        rgba[cyan_p] = 0;
        rgba[cyan_p + 1] = 220;
        rgba[cyan_p + 2] = 255;
        rgba[cyan_p + 3] = 255;

        post_process_rgba(
            w,
            h,
            &mut rgba,
            SpriteProcessing {
                hue_shift_deg: 85.0,
                ..Default::default()
            },
        );

        assert_eq!(rgba[halo_p + 3], 0, "semi-transparent magenta halo must be stripped");
        assert!(
            !is_magenta_fringe(rgba[border_p], rgba[border_p + 1], rgba[border_p + 2]),
            "border pixel must be despilled, got {:?}",
            &rgba[border_p..border_p + 4]
        );
        assert!(
            rgba[cyan_p] > rgba[cyan_p + 1] && rgba[cyan_p + 2] > rgba[cyan_p + 1],
            "Purple accent theme must keep cyan edge shifted to purple, got {:?}",
            &rgba[cyan_p..cyan_p + 4]
        );

        // Real embedded asset check across Cyan and Gold themes
        for hue_shift_deg in [0.0, -145.0] {
            let mut store =
                AssetStore::from_embedded(DEFAULT_BUDGET_BYTES).expect("load embedded pak");
            store.set_processing(SpriteProcessing {
                hue_shift_deg,
                ..Default::default()
            });
            for (anim, idx_fn) in [
                ("idle", (|len: usize| len / 2) as fn(usize) -> usize),
                ("sleep_breath", (|_| 0) as fn(usize) -> usize),
            ] {
                let frames = store.get_animation(anim).expect("decode anim");
                let frame = &frames[idx_fn(frames.len())];
                let strong_semi_mag = frame
                    .rgba
                    .chunks_exact(4)
                    .filter(|px| {
                        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
                        a > 0 && a < 180 && is_magenta_fringe(r, g, b) && magenta_excess(r, g, b) >= 40
                    })
                    .count();
                assert_eq!(
                    strong_semi_mag, 0,
                    "animation {anim} (hue={hue_shift_deg}) still had {strong_semi_mag} semi-transparent strong magenta halo pixels"
                );
            }
        }
    }

    #[test]
    fn test_all_five_themes_strict_neutral_and_tuned_accents() {
        let presets: [(&str, SpriteProcessing, fn(f32) -> bool); 5] = [
            ("Cyan", SpriteProcessing::cyan(), |h| (175.0..=210.0).contains(&h)),
            ("Purple", SpriteProcessing::purple(), |h| (250.0..=285.0).contains(&h)),
            ("Red", SpriteProcessing::red(), |h| h >= 340.0 || h <= 15.0),
            ("Green", SpriteProcessing::green(), |h| (125.0..=160.0).contains(&h)),
            ("Gold", SpriteProcessing::gold(), |h| (32.0..=54.0).contains(&h)),
        ];

        for (name, cfg, hue_ok) in presets {
            // 4x1 synthetic buffer:
            // [0] pure white (240, 240, 240)
            // [1] cool white shell (244, 252, 253)
            // [2] dark metallic armor (40, 42, 46)
            // [3] true cyan accent (0, 220, 255)
            let mut rgba = vec![
                240, 240, 240, 255,
                244, 252, 253, 255,
                40, 42, 46, 255,
                0, 220, 255, 255,
            ];
            post_process_rgba(4, 1, &mut rgba, cfg);

            // 1. Pure white stays strictly neutral & crisp
            let (wr, wg, wb) = (rgba[0], rgba[1], rgba[2]);
            assert_eq!(wr, wg, "{name}: pure white R!=G ({wr}, {wg}, {wb})");
            assert_eq!(wg, wb, "{name}: pure white G!=B ({wr}, {wg}, {wb})");
            assert!(wr >= 235, "{name}: pure white should stay crisp >=235, got {wr}");

            // 2. Cool white shell stays near-neutral without unwanted tint bleed
            let (cr, cg, cb) = (rgba[4], rgba[5], rgba[6]);
            let c_spread = cr.max(cg).max(cb) - cr.min(cg).min(cb);
            assert!(
                c_spread <= 12,
                "{name}: cool white shell gained tint spread={c_spread}: ({cr}, {cg}, {cb})"
            );

            // 3. Dark metallic armor stays neutral and gets OLED shadow crush
            let (dr, dg, db) = (rgba[8], rgba[9], rgba[10]);
            let d_spread = dr.max(dg).max(db) - dr.min(dg).min(db);
            assert!(
                d_spread <= 10,
                "{name}: dark armor gained tint spread={d_spread}: ({dr}, {dg}, {db})"
            );
            assert!(
                dr < 40,
                "{name}: dark armor should have deeper OLED black (<40), got ({dr}, {dg}, {db})"
            );

            // 4. True cyan accent shifts to intended theme hue with high saturation
            let (ar, ag, ab) = (rgba[12] as f32 / 255.0, rgba[13] as f32 / 255.0, rgba[14] as f32 / 255.0);
            let (hue, sat, _) = rgb_to_hsl(ar, ag, ab);
            assert!(
                hue_ok(hue),
                "{name}: accent hue {hue:.1} out of expected range (rgb={:?})",
                &rgba[12..15]
            );
            assert!(
                sat >= 0.75,
                "{name}: accent saturation {sat:.2} too low (rgb={:?})",
                &rgba[12..15]
            );
        }
    }
}
