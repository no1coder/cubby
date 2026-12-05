use crate::classifier::contains_secret;
use image::RgbaImage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrBlock {
    pub id: usize,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub line_height: f32,
    pub bg_color: String,
    pub fg_color: String,
    pub is_solid_bg: bool,
    pub skipped_secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrResult {
    pub full_text: String,
    pub blocks: Vec<OcrBlock>,
    pub language_used: String,
    pub image_width: u32,
    pub image_height: u32,
}

#[derive(Debug, Clone)]
struct RawLine {
    text: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

pub fn recognize_png(png_bytes: &[u8], prefer_lang: Option<&str>) -> Result<OcrResult, String> {
    let dyn_img = image::load_from_memory(png_bytes)
        .map_err(|e| format!("解码图片失败：{e}"))?;
    let rgba = dyn_img.to_rgba8();
    recognize_rgba(&rgba, prefer_lang)
}

#[cfg(windows)]
pub fn recognize_rgba(rgba: &RgbaImage, prefer_lang: Option<&str>) -> Result<OcrResult, String> {
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    let w = rgba.width();
    let h = rgba.height();
    if w == 0 || h == 0 {
        return Err("图片尺寸为空".to_string());
    }

    // WinRT SoftwareBitmap expects BGRA8 pixel buffer
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for px in rgba.pixels() {
        bgra.push(px[2]); // B
        bgra.push(px[1]); // G
        bgra.push(px[0]); // R
        bgra.push(px[3]); // A
    }

    let writer = DataWriter::new().map_err(|e| format!("WinRT DataWriter init failed: {e}"))?;
    writer
        .WriteBytes(&bgra)
        .map_err(|e| format!("WinRT WriteBytes failed: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("WinRT DetachBuffer failed: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        w as i32,
        h as i32,
    )
    .map_err(|e| format!("SoftwareBitmap creation failed: {e}"))?;

    let run_engine = |engine: &OcrEngine| -> Result<Vec<RawLine>, String> {
        let async_op = engine
            .RecognizeAsync(&bitmap)
            .map_err(|e| format!("OcrEngine::RecognizeAsync failed: {e}"))?;
        let ocr_res = async_op
            .join()
            .map_err(|e| format!("OCR recognition failed: {e}"))?;
        let lines = ocr_res
            .Lines()
            .map_err(|e| format!("Failed reading OCR lines: {e}"))?;

        let mut out = Vec::new();
        let count = lines.Size().unwrap_or(0);
        for i in 0..count {
            let Ok(line) = lines.GetAt(i) else { continue };
            let text = line.Text().map(|s| s.to_string()).unwrap_or_default();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(words) = line.Words() else { continue };
            let wcount = words.Size().unwrap_or(0);
            if wcount == 0 {
                continue;
            }
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = f32::MIN;
            let mut max_y = f32::MIN;
            for j in 0..wcount {
                if let Ok(word) = words.GetAt(j) {
                    if let Ok(r) = word.BoundingRect() {
                        min_x = min_x.min(r.X);
                        min_y = min_y.min(r.Y);
                        max_x = max_x.max(r.X + r.Width);
                        max_y = max_y.max(r.Y + r.Height);
                    }
                }
            }
            if max_x > min_x && max_y > min_y {
                out.push(RawLine {
                    text: clean_ocr_line(trimmed),
                    x: min_x,
                    y: min_y,
                    width: max_x - min_x,
                    height: max_y - min_y,
                });
            }
        }
        Ok(out)
    };

    // Build preferred language order
    let mut tried_lang = String::new();
    let mut raw_lines: Vec<RawLine> = Vec::new();

    let mut try_tag = |tag: &str| -> bool {
        if let Ok(lang) = Language::CreateLanguage(&tag.into()) {
            if OcrEngine::IsLanguageSupported(&lang).unwrap_or(false) {
                if let Ok(engine) = OcrEngine::TryCreateFromLanguage(&lang) {
                    if let Ok(lines) = run_engine(&engine) {
                        if !lines.is_empty() {
                            tried_lang = tag.to_string();
                            raw_lines = lines;
                            return true;
                        }
                    }
                }
            }
        }
        false
    };

    let want = prefer_lang.unwrap_or("auto");
    let mut matched = false;
    if want != "auto" && !want.is_empty() {
        matched = try_tag(want);
    }
    if !matched {
        // Prefer en-US first for sharp Latin/English spacing, then fallback to Chinese / user profile
        if want == "zh" || want == "zh-Hans-CN" {
            matched = try_tag("zh-Hans-CN") || try_tag("en-US");
        } else {
            matched = try_tag("en-US") || try_tag("zh-Hans-CN");
        }
    }
    if !matched {
        if let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() {
            if let Ok(lines) = run_engine(&engine) {
                tried_lang = engine
                    .RecognizerLanguage()
                    .and_then(|l| l.LanguageTag())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|_| "system".into());
                raw_lines = lines;
            }
        }
    }

    // Sort lines top-to-bottom, left-to-right
    raw_lines.sort_by(|a, b| {
        let same_row = (a.y - b.y).abs() <= a.height.min(b.height) * 0.5;
        if same_row {
            a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal)
        }
    });

    let merged = group_lines_into_blocks(raw_lines);
    let mut blocks = Vec::with_capacity(merged.len());
    for (idx, b) in merged.into_iter().enumerate() {
        let (bg_color, fg_color, is_solid_bg) = sample_block_colors(rgba, b.x, b.y, b.width, b.height);
        let skipped_secret = contains_secret(&b.text);
        blocks.push(OcrBlock {
            id: idx,
            text: b.text,
            x: b.x,
            y: b.y,
            width: b.width,
            height: b.height,
            line_height: b.line_height,
            bg_color,
            fg_color,
            is_solid_bg,
            skipped_secret,
        });
    }

    let full_text = blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    Ok(OcrResult {
        full_text,
        blocks,
        language_used: tried_lang,
        image_width: w,
        image_height: h,
    })
}

fn clean_ocr_line(s: &str) -> String {
    // WinRT zh-Hans OCR sometimes puts spaces between CJK chars; collapse spaces strictly between CJK chars
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for i in 0..chars.len() {
        let c = chars[i];
        if c == ' ' && i > 0 && i + 1 < chars.len() && is_cjk(chars[i - 1]) && is_cjk(chars[i + 1]) {
            continue;
        }
        out.push(c);
    }
    out
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF)
}

struct MergedBlock {
    text: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    line_height: f32,
}

fn group_lines_into_blocks(lines: Vec<RawLine>) -> Vec<MergedBlock> {
    let mut blocks: Vec<MergedBlock> = Vec::new();
    for line in lines {
        let mut merged = false;
        if let Some(last) = blocks.last_mut() {
            let gap = line.y - (last.y + last.height);
            let left_diff = (line.x - last.x).abs();
            let ratio = line.height / last.line_height.max(1.0);
            let horiz_overlap =
                (last.x + last.width).min(line.x + line.width) - last.x.max(line.x);
            let min_w = last.width.min(line.width).max(1.0);
            // Merge paragraph lines with aligned left edge, tight vertical gap, matching font size
            if gap >= -last.line_height * 0.2
                && gap <= last.line_height * 0.65
                && left_diff <= last.line_height * 0.85
                && (0.72..=1.38).contains(&ratio)
                && horiz_overlap > min_w * 0.35
            {
                let joiner = if last.text.ends_with('-') {
                    last.text.pop();
                    ""
                } else if last.text.chars().last().map(is_cjk).unwrap_or(false)
                    && line.text.chars().next().map(is_cjk).unwrap_or(false)
                {
                    ""
                } else {
                    " "
                };
                last.text.push_str(joiner);
                last.text.push_str(&line.text);
                let new_x = last.x.min(line.x);
                let new_y = last.y.min(line.y);
                let new_r = (last.x + last.width).max(line.x + line.width);
                let new_b = (last.y + last.height).max(line.y + line.height);
                last.x = new_x;
                last.y = new_y;
                last.width = new_r - new_x;
                last.height = new_b - new_y;
                merged = true;
            }
        }
        if !merged {
            blocks.push(MergedBlock {
                text: line.text,
                x: line.x,
                y: line.y,
                width: line.width,
                height: line.height,
                line_height: line.height,
            });
        }
    }
    blocks
}

fn sample_block_colors(img: &RgbaImage, x: f32, y: f32, w: f32, h: f32) -> (String, String, bool) {
    let iw = img.width() as i32;
    let ih = img.height() as i32;
    let pad = (h * 0.12).max(2.0).round() as i32;
    let x0 = (x.round() as i32 - pad).clamp(0, iw - 1);
    let y0 = (y.round() as i32 - pad).clamp(0, ih - 1);
    let x1 = ((x + w).round() as i32 + pad).clamp(x0 + 1, iw);
    let y1 = ((y + h).round() as i32 + pad).clamp(y0 + 1, ih);

    // Sample 2px border ring around expanded box for background color
    let mut ring_r = Vec::new();
    let mut ring_g = Vec::new();
    let mut ring_b = Vec::new();
    let mut sample_px = |px: i32, py: i32| {
        if px >= 0 && px < iw && py >= 0 && py < ih {
            let p = img.get_pixel(px as u32, py as u32);
            ring_r.push(p[0]);
            ring_g.push(p[1]);
            ring_b.push(p[2]);
        }
    };
    let step_x = ((x1 - x0) / 40).max(1);
    let step_y = ((y1 - y0) / 20).max(1);
    for px in (x0..x1).step_by(step_x as usize) {
        sample_px(px, (y0 - 1).max(0));
        sample_px(px, (y1).min(ih - 1));
    }
    for py in (y0..y1).step_by(step_y as usize) {
        sample_px((x0 - 1).max(0), py);
        sample_px((x1).min(iw - 1), py);
    }

    let bg = if ring_r.is_empty() {
        (255u8, 255u8, 255u8)
    } else {
        (median_u8(&mut ring_r), median_u8(&mut ring_g), median_u8(&mut ring_b))
    };

    // Check background uniformity
    let mut uniform_count = 0usize;
    let total_ring = ring_r.len().max(1);
    for i in 0..ring_r.len() {
        let dr = (ring_r[i] as i32 - bg.0 as i32).abs();
        let dg = (ring_g[i] as i32 - bg.1 as i32).abs();
        let db = (ring_b[i] as i32 - bg.2 as i32).abs();
        if dr + dg + db <= 45 {
            uniform_count += 1;
        }
    }
    let is_solid = (uniform_count as f32 / total_ring as f32) >= 0.80;

    // Sample interior pixels farthest from background -> foreground text color
    let mut scored: Vec<(i32, u8, u8, u8)> = Vec::new();
    let ix_step = ((x1 - x0) / 36).max(1);
    let iy_step = ((y1 - y0) / 18).max(1);
    for py in (y0..y1).step_by(iy_step as usize) {
        for px in (x0..x1).step_by(ix_step as usize) {
            let p = img.get_pixel(px as u32, py as u32);
            let dist = (p[0] as i32 - bg.0 as i32).abs()
                + (p[1] as i32 - bg.1 as i32).abs()
                + (p[2] as i32 - bg.2 as i32).abs();
            scored.push((dist, p[0], p[1], p[2]));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let top_n = (scored.len() / 5).max(1).min(scored.len());
    let mut fg = if top_n > 0 && scored[0].0 > 60 {
        let mut fr: Vec<u8> = scored[..top_n].iter().map(|s| s.1).collect();
        let mut fg_v: Vec<u8> = scored[..top_n].iter().map(|s| s.2).collect();
        let mut fb: Vec<u8> = scored[..top_n].iter().map(|s| s.3).collect();
        (median_u8(&mut fr), median_u8(&mut fg_v), median_u8(&mut fb))
    } else {
        contrast_fallback(bg)
    };

    // Ensure readable contrast against background
    if luminance(bg).abs_diff(luminance(fg)) < 75 {
        fg = contrast_fallback(bg);
    }

    (
        format!("#{:02X}{:02X}{:02X}", bg.0, bg.1, bg.2),
        format!("#{:02X}{:02X}{:02X}", fg.0, fg.1, fg.2),
        is_solid,
    )
}

fn median_u8(v: &mut [u8]) -> u8 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn luminance(c: (u8, u8, u8)) -> u8 {
    (0.299 * c.0 as f32 + 0.587 * c.1 as f32 + 0.114 * c.2 as f32).round() as u8
}

fn contrast_fallback(bg: (u8, u8, u8)) -> (u8, u8, u8) {
    if luminance(bg) < 135 {
        (248, 250, 252)
    } else {
        (17, 24, 39)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ocr_winrt_recognizes_real_english_text() {
        // Render real English text using Win32 GDI onto a 480x120 white bitmap and verify WinRT OCR reads it!
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::null_mut;
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Gdi::{
            CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC,
            DeleteObject, DrawTextW, FillRect, GetDC, GetDIBits, ReleaseDC, SelectObject,
            SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
            DT_LEFT, DT_VCENTER, DT_SINGLELINE, RGBQUAD, TRANSPARENT,
        };

        let w = 480i32;
        let h = 120i32;
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let screen_dc = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen_dc);
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let old_bmp = SelectObject(dc, bmp);

            let white = CreateSolidBrush(0x00FFFFFF);
            let mut rc = RECT { left: 0, top: 0, right: w, bottom: h };
            FillRect(dc, &rc, white);
            DeleteObject(white);

            let face: Vec<u16> = OsStr::new("Segoe UI").encode_wide().chain(Some(0)).collect();
            let font = CreateFontW(42, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 4, 0, face.as_ptr());
            let old_font = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00111111);

            let text: Vec<u16> = OsStr::new("Hello Cubby World").encode_wide().collect();
            rc.left = 24;
            DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB as u32,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 }],
            };
            GetDIBits(dc, bmp, 0, h as u32, bgra.as_mut_ptr() as _, &mut bmi, DIB_RGB_COLORS);

            SelectObject(dc, old_font);
            DeleteObject(font);
            SelectObject(dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen_dc);
        }

        for chunk in bgra.chunks_exact_mut(4) {
            chunk.swap(0, 2);
            chunk[3] = 255;
        }
        let img = RgbaImage::from_raw(w as u32, h as u32, bgra).unwrap();
        let res = recognize_rgba(&img, Some("en-US")).unwrap();
        println!("WinRT OCR output: {:?}, blocks: {:?}", res.full_text, res.blocks);
        assert!(res.full_text.to_lowercase().contains("hello"), "expected 'hello' in {:?}", res.full_text);
        assert!(res.full_text.to_lowercase().contains("cubby"), "expected 'cubby' in {:?}", res.full_text);
        assert!(!res.blocks.is_empty());
        assert_eq!(res.blocks[0].bg_color, "#FFFFFF");
    }

    #[test]
    fn test_clean_cjk_spacing() {
        assert_eq!(clean_ocr_line("你 好 世 界 Hello World"), "你好世界 Hello World");
    }
}
