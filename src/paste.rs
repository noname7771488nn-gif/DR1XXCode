// Clipboard image + dropped-file helpers for the composer attachments.
//
// Text paste is handled by egui-winit's own clipboard (eframe feature
// "clipboard"); this module covers rich content (images / files) that egui's
// built-in TextEdit never handles on its own.

use base64::Engine as _;
use std::path::Path;

/// A file or pasted image ready to be sent with a prompt.
pub struct PastedFile {
    /// Suggested file name, e.g. "image-1.png" or the original file name.
    pub name: String,
    /// MIME type encoded into the data URL.
    pub mime: String,
    /// Data URL accepted by the engine's prompt `files[].uri` field.
    pub data_url: String,
    /// Decoded RGBA pixels for the composer thumbnail (when decodable).
    pub preview_rgba: Option<(u32, u32, Vec<u8>)>,
    /// Encoded payload size in bytes.
    pub size_bytes: usize,
}

impl PastedFile {
    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }
}

/// Convert an image pasted from the system clipboard (`egui::Event::PasteImage`,
/// emitted by egui-winit when the clipboard holds an image instead of text)
/// into a PNG data URL attachment.
pub fn from_color_image(
    img: &eframe::egui::ColorImage,
    name: String,
) -> Option<PastedFile> {
    let [w, h] = img.size();
    if w == 0 || h == 0 || w > 16_384 || h > 16_384 {
        return None;
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for px in img.pixels() {
        let [r, g, b, a] = px.to_srgba_unmultiplied();
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    from_rgba(name, w as u32, h as u32, rgba)
}

/// Encode RGBA pixels as PNG and wrap them into a data URL.
pub fn from_rgba(name: String, w: u32, h: u32, rgba: Vec<u8>) -> Option<PastedFile> {
    use image::ImageEncoder as _;
    let mut png: Vec<u8> = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png);
    encoder
        .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)
        .ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    Some(PastedFile {
        name,
        mime: "image/png".to_string(),
        data_url: format!("data:image/png;base64,{b64}"),
        preview_rgba: Some((w, h, rgba)),
        size_bytes: png.len(),
    })
}

fn mime_for_ext(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "txt" | "md" | "log" | "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "css" | "html"
        | "xml" | "yaml" | "yml" | "toml" | "csv" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Load a dropped file from disk. Images get a decoded preview; any other file
/// is sent as-is as a data URL (up to 24 MB).
pub fn read_file(path: &Path) -> Result<PastedFile, String> {
    const MAX_BYTES: u64 = 24 * 1024 * 1024;
    let meta = std::fs::metadata(path).map_err(|e| format!("файл недоступен: {e}"))?;
    if !meta.is_file() {
        return Err("это не файл".to_string());
    }
    if meta.len() > MAX_BYTES {
        return Err("файл больше 24 МБ".to_string());
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mime = mime_for_ext(&ext);
    let bytes = std::fs::read(path).map_err(|e| format!("не удалось прочитать: {e}"))?;

    let preview_rgba = if mime == "image/png" || mime == "image/jpeg" {
        image::load_from_memory(&bytes).ok().map(|im| {
            let rgba = im.to_rgba8();
            let (w, h) = rgba.dimensions();
            (w, h, rgba.into_raw())
        })
    } else {
        None
    };

    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let size_bytes = bytes.len();
    Ok(PastedFile {
        name,
        mime: mime.to_string(),
        data_url: format!("data:{mime};base64,{b64}"),
        preview_rgba,
        size_bytes,
    })
}

/// Downscale RGBA pixels with box averaging so composer thumbnails stay small
/// regardless of how large the pasted screenshot is.
pub fn thumbnail_rgba(w: u32, h: u32, rgba: &[u8], max_side: u32) -> (u32, u32, Vec<u8>) {
    let longest = w.max(h);
    if longest <= max_side || w == 0 || h == 0 || rgba.len() < (w as usize * h as usize * 4) {
        return (w, h, rgba.to_vec());
    }
    let scale = max_side as f64 / longest as f64;
    let tw = ((w as f64 * scale).round() as u32).max(1);
    let th = ((h as f64 * scale).round() as u32).max(1);
    let mut out = vec![0u8; tw as usize * th as usize * 4];
    for ty in 0..th {
        let sy0 = (ty as u64 * h as u64 / th as u64) as u32;
        let sy1 = (((ty + 1) as u64 * h as u64 / th as u64) as u32).max(sy0 + 1).min(h);
        for tx in 0..tw {
            let sx0 = (tx as u64 * w as u64 / tw as u64) as u32;
            let sx1 = (((tx + 1) as u64 * w as u64 / tw as u64) as u32).max(sx0 + 1).min(w);
            let mut acc = [0u64; 4];
            let mut n = 0u64;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = (sy as usize * w as usize + sx as usize) * 4;
                    acc[0] += rgba[i] as u64;
                    acc[1] += rgba[i + 1] as u64;
                    acc[2] += rgba[i + 2] as u64;
                    acc[3] += rgba[i + 3] as u64;
                    n += 1;
                }
            }
            let n = n.max(1);
            let o = (ty as usize * tw as usize + tx as usize) * 4;
            out[o] = (acc[0] / n) as u8;
            out[o + 1] = (acc[1] / n) as u8;
            out[o + 2] = (acc[2] / n) as u8;
            out[o + 3] = (acc[3] / n) as u8;
        }
    }
    (tw, th, out)
}

/// Human readable file size, e.g. "412 КБ".
pub fn fmt_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} Б")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} КБ", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} МБ", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Short uppercase extension/badge for a non-image attachment chip.
pub fn file_badge(name: &str) -> String {
    let ext = Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_uppercase();
    if ext.is_empty() {
        "FILE".to_string()
    } else {
        ext.chars().take(4).collect()
    }
}
