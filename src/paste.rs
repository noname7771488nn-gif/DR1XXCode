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

/// Decode the base64 payload of a `data:<mime>;base64,...` URL.
pub fn data_url_bytes(url: &str) -> Option<Vec<u8>> {
    let (_, b64) = url.split_once("base64,")?;
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()
}

/// MIME type embedded into a data URL (`image/png` for `data:image/png;base64,...`).
pub fn data_url_mime(url: &str) -> String {
    url.strip_prefix("data:")
        .and_then(|rest| rest.split(';').next())
        .filter(|m| !m.is_empty())
        .unwrap_or("application/octet-stream")
        .to_string()
}

/// Rebuild a composer attachment from a stored prompt file (`{ uri, name }`)
/// or a persisted draft attachment. Images get a decoded preview again.
pub fn from_data_url(name: String, data_url: String) -> PastedFile {
    let mime = data_url_mime(&data_url);
    let bytes = data_url_bytes(&data_url);
    let size_bytes = bytes.as_ref().map(|b| b.len()).unwrap_or(0);
    let preview_rgba = if mime == "image/png" || mime == "image/jpeg" {
        bytes.as_ref().and_then(|b| image::load_from_memory(b).ok()).map(|im| {
            let rgba = im.to_rgba8();
            let (w, h) = rgba.dimensions();
            (w, h, rgba.into_raw())
        })
    } else {
        None
    };
    PastedFile {
        name,
        mime,
        data_url,
        preview_rgba,
        size_bytes,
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

/// Open the native "attach files" picker. Returns absolute paths of the
/// selected files (empty when the user cancels). Images and arbitrary files
/// are then loaded through [`read_file`], just like drag & drop / paste.
pub fn pick_files() -> Result<Vec<std::path::PathBuf>, String> {
    #[cfg(windows)]
    {
        win_pick_files()
    }
    #[cfg(target_os = "macos")]
    {
        mac_pick_files()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        unix_pick_files()
    }
}

#[cfg(windows)]
fn win_pick_files() -> Result<Vec<std::path::PathBuf>, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut core::ffi::c_void,
        h_instance: *mut core::ffi::c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: usize,
        lpfn_hook: *mut core::ffi::c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut core::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
        fn CommDlgExtendedError() -> u32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    const OFN_ALLOWMULTISELECT: u32 = 0x0000_0200;
    const OFN_EXPLORER: u32 = 0x0008_0000;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_HIDEREADONLY: u32 = 0x0000_0004;

    let filter: Vec<u16> = "Все файлы\0*.*\0Изображения\0*.png;*.jpg;*.jpeg;*.gif;*.webp;*.bmp\0Документы\0*.pdf;*.txt;*.md;*.json;*.csv;*.log\0\0"
        .encode_utf16()
        .collect();
    let title = wide("Прикрепить файлы");
    let mut buf = vec![0u16; 65_536];
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: std::ptr::null_mut(),
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: buf.as_mut_ptr(),
        n_max_file: buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: OFN_ALLOWMULTISELECT
            | OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_HIDEREADONLY,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null_mut(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        let err = unsafe { CommDlgExtendedError() };
        if err == 0 {
            return Ok(Vec::new()); // user cancelled
        }
        return Err(format!("диалог выбора файлов завершился с ошибкой 0x{err:08X}"));
    }
    // Multi-select buffer: directory\0file1\0file2\0\0. Single select: full path\0\0.
    let mut parts: Vec<String> = Vec::new();
    let mut start = 0usize;
    while start < buf.len() {
        let end = buf[start..]
            .iter()
            .position(|&c| c == 0)
            .map(|p| start + p)
            .unwrap_or(buf.len());
        if end == start {
            break;
        }
        let s = OsString::from_wide(&buf[start..end])
            .to_string_lossy()
            .into_owned();
        parts.push(s);
        start = end + 1;
    }
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    if parts.len() == 1 {
        return Ok(vec![std::path::PathBuf::from(&parts[0])]);
    }
    let dir = std::path::PathBuf::from(&parts[0]);
    Ok(parts[1..].iter().map(|name| dir.join(name)).collect())
}

#[cfg(target_os = "macos")]
fn mac_pick_files() -> Result<Vec<std::path::PathBuf>, String> {
    let script = r#"set chosenFiles to choose file with prompt "Прикрепить файлы" with multiple selections allowed
set AppleScript's text item delimiters to linefeed
set out to ""
repeat with f in chosenFiles
	set out to out & (POSIX path of f) & linefeed
end repeat
return out"#;
    let out = std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|e| format!("не удалось открыть диалог выбора файлов: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("-128") {
            return Ok(Vec::new()); // cancelled
        }
        return Err("диалог выбора файлов отменён или недоступен".to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(std::path::PathBuf::from)
        .collect())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn unix_pick_files() -> Result<Vec<std::path::PathBuf>, String> {
    use std::process::Command;
    let zenity = Command::new("zenity")
        .args([
            "--file-selection",
            "--multiple",
            "--separator=\n",
            "--title=Прикрепить файлы",
        ])
        .output();
    match zenity {
        Ok(out) => {
            if out.status.success() {
                return Ok(String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(std::path::PathBuf::from)
                    .collect());
            }
            // zenity returns 1 when cancelled; 255/-1 when no display.
            if out.status.code() == Some(1) {
                return Ok(Vec::new());
            }
        }
        Err(_) => {}
    }
    let kdialog = Command::new("kdialog")
        .args(["--getopenfilename", ".", "*", "--multiple", "--separate-output", "--title", "Прикрепить файлы"])
        .output()
        .map_err(|e| format!("не найден zenity или kdialog: {e}"))?;
    if kdialog.status.success() {
        return Ok(String::from_utf8_lossy(&kdialog.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(std::path::PathBuf::from)
            .collect());
    }
    if kdialog.status.code() == Some(1) {
        return Ok(Vec::new());
    }
    Err("не удалось открыть диалог выбора файлов".to_string())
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
