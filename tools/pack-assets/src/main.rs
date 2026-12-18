use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const TPAK_MAGIC: &[u8; 4] = b"TPAK";
const TPAK_VERSION: u32 = 1;
const ZSTD_LEVEL: i32 = 10;

struct FrameEntry {
    width: u32,
    height: u32,
    png_offset_in_blob: u32,
    png_len: u32,
}

struct AnimEntry {
    name: String,
    frames: Vec<FrameEntry>,
    compressed_blob: Vec<u8>,
    uncompressed_len: u64,
}

fn parse_png_dimensions(png: &[u8]) -> Result<(u32, u32), String> {
    if png.len() < 24 || &png[..8] != PNG_MAGIC {
        return Err("invalid PNG signature".into());
    }
    if &png[12..16] != b"IHDR" {
        return Err("expected IHDR chunk at byte 12".into());
    }
    let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let height = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    Ok((width, height))
}

fn parse_anim_line(line: &str) -> Option<(String, Vec<String>)> {
    let trimmed = line.trim();
    if !trimmed.starts_with('"') {
        return None;
    }
    let rest = &trimmed[1..];
    let name_end = rest.find('"')?;
    let name = rest[..name_end].to_string();
    let after_name = &rest[name_end + 1..];
    let list_start = after_name.find('[')?;
    let list_part = &after_name[list_start + 1..];

    let mut b64_items = Vec::new();
    let mut chars = list_part.char_indices();
    while let Some((idx, ch)) = chars.next() {
        if ch == '\'' {
            let start = idx + 1;
            let mut end = None;
            for (j, c2) in chars.by_ref() {
                if c2 == '\'' {
                    end = Some(j);
                    break;
                }
            }
            if let Some(end_idx) = end {
                b64_items.push(list_part[start..end_idx].to_string());
            }
        } else if ch == ']' {
            break;
        }
    }
    Some((name, b64_items))
}

fn parse_from_dir_arg() -> Option<std::path::PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--from-dir" {
            return args.next().map(std::path::PathBuf::from);
        }
    }
    None
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let from_dir = parse_from_dir_arg();
    let source_path = Path::new("AI_TITANS_BOT.py");
    let out_dir = Path::new("assets");
    fs::create_dir_all(out_dir)?;
    let out_path = out_dir.join("sprites.pak");

    let file = File::open(source_path)?;
    let reader = BufReader::new(file);

    let mut in_frames = false;
    let mut anims: Vec<AnimEntry> = Vec::new();
    let mut total_frames: usize = 0;
    let mut total_raw_png_bytes: usize = 0;

    for (line_idx, line_res) in reader.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = line_res?;
        if !in_frames {
            if line.trim_start().starts_with("FRAMES = {") {
                in_frames = true;
            }
            continue;
        }
        if line.trim() == "}" {
            break;
        }
        let Some((name, b64_frames)) = parse_anim_line(&line) else {
            continue;
        };
        if b64_frames.is_empty() {
            return Err(format!("animation {name} at line {line_no} has 0 frames").into());
        }

        let mut raw_blob = Vec::new();
        let mut frame_entries = Vec::with_capacity(b64_frames.len());
        for (fi, b64) in b64_frames.iter().enumerate() {
            let png_bytes = if let Some(ref dir) = from_dir {
                let frame_path = dir.join(&name).join(format!("{fi:04}.png"));
                fs::read(&frame_path)
                    .map_err(|e| format!("failed to read {}: {e}", frame_path.display()))?
            } else {
                BASE64
                    .decode(b64.as_bytes())
                    .map_err(|e| format!("base64 error in {name}[{fi}]: {e}"))?
            };
            let (width, height) = parse_png_dimensions(&png_bytes)
                .map_err(|e| format!("PNG error in {name}[{fi}]: {e}"))?;

            let offset = u32::try_from(raw_blob.len())?;
            let len = u32::try_from(png_bytes.len())?;
            raw_blob.extend_from_slice(&png_bytes);
            frame_entries.push(FrameEntry {
                width,
                height,
                png_offset_in_blob: offset,
                png_len: len,
            });
            total_frames += 1;
            total_raw_png_bytes += png_bytes.len();
        }

        let uncompressed_len = u64::try_from(raw_blob.len())?;
        let compressed_blob = zstd::bulk::compress(&raw_blob, ZSTD_LEVEL)?;
        anims.push(AnimEntry {
            name,
            frames: frame_entries,
            compressed_blob,
            uncompressed_len,
        });
    }

    if anims.len() != 47 || total_frames != 2089 {
        return Err(format!(
            "unexpected counts: {} animations (expected 47), {} frames (expected 2089)",
            anims.len(),
            total_frames
        )
        .into());
    }

    // Calculate header + manifest size so we can write absolute blob offsets cleanly.
    let mut manifest_size: usize = 4 + 4 + 4; // magic + version + anim_count
    for anim in &anims {
        // name_len (2) + name + frame_count (4) + blob_offset (8) + comp_len (8) + uncomp_len (8)
        manifest_size += 2 + anim.name.len() + 4 + 8 + 8 + 8;
        // each frame: width (4) + height (4) + png_offset_in_blob (4) + png_len (4)
        manifest_size += anim.frames.len() * 16;
    }

    let mut writer = BufWriter::new(File::create(&out_path)?);
    writer.write_all(TPAK_MAGIC)?;
    writer.write_all(&TPAK_VERSION.to_le_bytes())?;
    writer.write_all(&(anims.len() as u32).to_le_bytes())?;

    let mut current_offset = u64::try_from(manifest_size)?;
    for anim in &anims {
        let name_bytes = anim.name.as_bytes();
        writer.write_all(&u16::try_from(name_bytes.len())?.to_le_bytes())?;
        writer.write_all(name_bytes)?;
        writer.write_all(&u32::try_from(anim.frames.len())?.to_le_bytes())?;
        writer.write_all(&current_offset.to_le_bytes())?;
        let comp_len = u64::try_from(anim.compressed_blob.len())?;
        writer.write_all(&comp_len.to_le_bytes())?;
        writer.write_all(&anim.uncompressed_len.to_le_bytes())?;
        for f in &anim.frames {
            writer.write_all(&f.width.to_le_bytes())?;
            writer.write_all(&f.height.to_le_bytes())?;
            writer.write_all(&f.png_offset_in_blob.to_le_bytes())?;
            writer.write_all(&f.png_len.to_le_bytes())?;
        }
        current_offset += comp_len;
    }

    for anim in &anims {
        writer.write_all(&anim.compressed_blob)?;
    }
    writer.flush()?;

    let pak_size = fs::metadata(&out_path)?.len();
    println!(
        "Packed {} animations, {} frames | raw PNG: {} bytes | sprites.pak: {} bytes ({:.2} MB)",
        anims.len(),
        total_frames,
        total_raw_png_bytes,
        pak_size,
        pak_size as f64 / (1024.0 * 1024.0)
    );

    Ok(())
}
