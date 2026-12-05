use crate::models::SourceApp;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ColorType, ImageBuffer, ImageEncoder, ImageFormat, Rgba};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone)]
pub enum ClipboardContent {
    Text {
        text: String,
        rtf: Option<String>,
        html: Option<String>,
        link_title: Option<String>,
    },
    Image {
        png_bytes: Vec<u8>,
        width: u32,
        height: u32,
    },
    Files(Vec<String>),
}

#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedWindow {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct ScreenCaptureResult {
    pub png_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub windows: Vec<DetectedWindow>,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{copy_nonoverlapping, null_mut};
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
        DWMWA_TRANSITIONS_FORCEDISABLED,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, GetMonitorInfoW, MonitorFromPoint, ReleaseDC, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST, RGBQUAD,
        SRCCOPY,
    };
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
        IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows_sys::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL,
        VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
        VK_RWIN, VK_SHIFT, VK_V,
    };
    use windows_sys::Win32::UI::Shell::DragQueryFileW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongPtrW,
        GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
        IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        GWL_EXSTYLE, GWL_STYLE, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, WS_CAPTION,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
        WS_THICKFRAME,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn clipboard_sequence_number() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn get_foreground_hwnd() -> isize {
        unsafe { GetForegroundWindow() as isize }
    }

    pub fn get_source_app_for_hwnd(hwnd: isize) -> Option<SourceApp> {
        if hwnd == 0 {
            return None;
        }
        unsafe {
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd as HWND, &mut pid);
            if pid == 0 {
                return None;
            }
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if proc.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(proc);
            if ok == 0 || len == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let exe_name = Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string());
            let display_name = exe_name.as_deref().map(friendly_app_name);
            Some(SourceApp {
                process_name: exe_name,
                display_name,
                exe_path: Some(path),
            })
        }
    }

    fn friendly_app_name(exe: &str) -> String {
        let lower = exe.to_ascii_lowercase();
        match lower.as_str() {
            "chrome.exe" => "Chrome".into(),
            "msedge.exe" => "Edge".into(),
            "firefox.exe" => "Firefox".into(),
            "code.exe" => "VS Code".into(),
            "cursor.exe" => "Cursor".into(),
            "windowsterminal.exe" => "Terminal".into(),
            "powershell.exe" | "pwsh.exe" => "PowerShell".into(),
            "cmd.exe" => "Command Prompt".into(),
            "explorer.exe" => "File Explorer".into(),
            "notepad.exe" => "Notepad".into(),
            "wechat.exe" | "weixin.exe" => "WeChat".into(),
            "qq.exe" => "QQ".into(),
            "dingtalk.exe" => "DingTalk".into(),
            "feishu.exe" | "lark.exe" => "Feishu".into(),
            "slack.exe" => "Slack".into(),
            "discord.exe" => "Discord".into(),
            "telegram.exe" => "Telegram".into(),
            "winword.exe" => "Word".into(),
            "excel.exe" => "Excel".into(),
            "powerpnt.exe" => "PowerPoint".into(),
            "obsidian.exe" => "Obsidian".into(),
            "notion.exe" => "Notion".into(),
            "figma.exe" => "Figma".into(),
            _ => {
                let stem = exe.strip_suffix(".exe").or_else(|| exe.strip_suffix(".EXE")).unwrap_or(exe);
                let mut chars = stem.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => stem.to_string(),
                }
            }
        }
    }

    fn reg_format(name: &str) -> u32 {
        let w = to_wide(name);
        unsafe { RegisterClipboardFormatW(w.as_ptr()) }
    }

    /// Check if password manager marked clipboard as concealed / excluded from history
    fn is_clipboard_private() -> bool {
        unsafe {
            let excl = reg_format("ExcludeClipboardContentFromMonitorProcessing");
            if excl != 0 && IsClipboardFormatAvailable(excl) != 0 {
                return true;
            }
            let ignore = reg_format("Clipboard Viewer Ignore");
            if ignore != 0 && IsClipboardFormatAvailable(ignore) != 0 {
                return true;
            }
            let can_hist = reg_format("CanIncludeInClipboardHistory");
            if can_hist != 0 && IsClipboardFormatAvailable(can_hist) != 0 {
                let h = GetClipboardData(can_hist);
                if !h.is_null() {
                    let ptr = GlobalLock(h) as *const u32;
                    if !ptr.is_null() {
                        let val = *ptr;
                        GlobalUnlock(h);
                        if val == 0 {
                            return true;
                        }
                    }
                }
            }
            false
        }
    }

    fn read_clipboard_bytes(format: u32) -> Option<Vec<u8>> {
        unsafe {
            if IsClipboardFormatAvailable(format) == 0 {
                return None;
            }
            let handle = GetClipboardData(format);
            if handle.is_null() {
                return None;
            }
            let size = GlobalSize(handle);
            if size == 0 {
                return None;
            }
            let ptr = GlobalLock(handle) as *const u8;
            if ptr.is_null() {
                return None;
            }
            let slice = std::slice::from_raw_parts(ptr, size);
            let data = slice.to_vec();
            GlobalUnlock(handle);
            Some(data)
        }
    }

    pub fn read_clipboard() -> Option<ClipboardContent> {
        unsafe {
            // Try opening clipboard with brief retries in case another app holds it
            let mut opened = false;
            for _ in 0..5 {
                if OpenClipboard(null_mut()) != 0 {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
            if !opened {
                return None;
            }

            let result = (|| -> Option<ClipboardContent> {
                if is_clipboard_private() {
                    return None;
                }

                // 1. Files (CF_HDROP)
                if IsClipboardFormatAvailable(CF_HDROP as u32) != 0 {
                    let handle = GetClipboardData(CF_HDROP as u32);
                    if !handle.is_null() {
                        let count = DragQueryFileW(handle as _, 0xFFFFFFFF, null_mut(), 0);
                        if count > 0 {
                            let mut paths = Vec::with_capacity(count as usize);
                            for i in 0..count {
                                let len = DragQueryFileW(handle as _, i, null_mut(), 0);
                                if len > 0 {
                                    let mut buf = vec![0u16; (len + 1) as usize];
                                    DragQueryFileW(handle as _, i, buf.as_mut_ptr(), len + 1);
                                    paths.push(String::from_utf16_lossy(&buf[..len as usize]));
                                }
                            }
                            if !paths.is_empty() {
                                return Some(ClipboardContent::Files(paths));
                            }
                        }
                    }
                }

                // 2. PNG format directly on clipboard
                let png_fmt = reg_format("PNG");
                if png_fmt != 0 && IsClipboardFormatAvailable(png_fmt) != 0 {
                    if let Some(bytes) = read_clipboard_bytes(png_fmt) {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            return Some(ClipboardContent::Image {
                                width: img.width(),
                                height: img.height(),
                                png_bytes: bytes,
                            });
                        }
                    }
                }

                // 3. CF_DIB image
                if IsClipboardFormatAvailable(CF_DIB as u32) != 0 {
                    if let Some(dib) = read_clipboard_bytes(CF_DIB as u32) {
                        if let Some((png_bytes, width, height)) = dib_to_png(&dib) {
                            return Some(ClipboardContent::Image {
                                png_bytes,
                                width,
                                height,
                            });
                        }
                    }
                }

                // 4. Unicode text (+ optional RTF / HTML)
                if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) != 0 {
                    if let Some(raw) = read_clipboard_bytes(CF_UNICODETEXT as u32) {
                        let u16s: Vec<u16> = raw
                            .chunks_exact(2)
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .take_while(|&v| v != 0)
                            .collect();
                        let text = String::from_utf16_lossy(&u16s);
                        if !text.is_empty() {
                            let rtf_fmt = reg_format("Rich Text Format");
                            let html_fmt = reg_format("HTML Format");
                            let rtf = read_clipboard_bytes(rtf_fmt).map(|b| {
                                let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
                                String::from_utf8_lossy(&b[..end]).to_string()
                            });
                            let html = read_clipboard_bytes(html_fmt).map(|b| {
                                let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
                                String::from_utf8_lossy(&b[..end]).to_string()
                            });
                            let link_title = html.as_deref().and_then(extract_html_link_title);
                            return Some(ClipboardContent::Text {
                                text,
                                rtf,
                                html,
                                link_title,
                            });
                        }
                    }
                }

                None
            })();

            CloseClipboard();
            result
        }
    }

    fn extract_html_link_title(html: &str) -> Option<String> {
        let lower = html.to_lowercase();
        let a_start = lower.find("<a ")?;
        let gt = lower[a_start..].find('>')? + a_start + 1;
        let a_end = lower[gt..].find("</a>")? + gt;
        let inner = html[gt..a_end].trim();
        if inner.is_empty() || inner.starts_with("http://") || inner.starts_with("https://") || inner.contains('<') {
            return None;
        }
        Some(inner.to_string())
    }

    fn dib_to_png(dib: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
        if dib.len() < 40 {
            return None;
        }
        let header_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]) as usize;
        let width = i32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]);
        let height = i32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]);
        let bit_count = u16::from_le_bytes([dib[14], dib[15]]);
        let compression = u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]);

        if width <= 0 || height == 0 || width > 16000 || height.abs() > 16000 {
            return None;
        }
        let w = width as u32;
        let h = height.unsigned_abs();
        let top_down = height < 0;

        // Build standard BMP file buffer in memory and decode via `image` crate for maximum compatibility,
        // or decode 24/32-bit RGB directly.
        if (bit_count == 32 || bit_count == 24) && (compression == 0 || compression == 3) {
            let color_mask_bytes = if compression == 3 && header_size == 40 { 12 } else { 0 };
            let pixel_offset = header_size + color_mask_bytes;
            let bytes_per_pixel = (bit_count / 8) as usize;
            let stride = ((w as usize * bytes_per_pixel) + 3) & !3;
            if dib.len() < pixel_offset + stride * (h as usize) {
                return None;
            }
            let mut img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::new(w, h);
            let mut has_nonzero_alpha = false;
            if bit_count == 32 {
                for row in 0..h as usize {
                    let row_start = pixel_offset + row * stride;
                    for col in 0..w as usize {
                        if dib[row_start + col * 4 + 3] != 0 {
                            has_nonzero_alpha = true;
                            break;
                        }
                    }
                    if has_nonzero_alpha {
                        break;
                    }
                }
            }
            for y in 0..h {
                let src_row = if top_down { y } else { h - 1 - y } as usize;
                let row_start = pixel_offset + src_row * stride;
                for x in 0..w {
                    let p = row_start + (x as usize) * bytes_per_pixel;
                    let b = dib[p];
                    let g = dib[p + 1];
                    let r = dib[p + 2];
                    let a = if bit_count == 32 && has_nonzero_alpha {
                        dib[p + 3]
                    } else {
                        255
                    };
                    img.put_pixel(x, y, Rgba([r, g, b, a]));
                }
            }
            let mut out = Cursor::new(Vec::new());
            img.write_to(&mut out, ImageFormat::Png).ok()?;
            return Some((out.into_inner(), w, h));
        }

        // Fallback: wrap DIB with 14-byte BMP file header
        let file_size = (14 + dib.len()) as u32;
        let offset = (14 + header_size) as u32;
        let mut bmp = Vec::with_capacity(file_size as usize);
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&file_size.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&offset.to_le_bytes());
        bmp.extend_from_slice(dib);

        let dyn_img = image::load_from_memory_with_format(&bmp, ImageFormat::Bmp).ok()?;
        let mut out = Cursor::new(Vec::new());
        dyn_img.write_to(&mut out, ImageFormat::Png).ok()?;
        Some((out.into_inner(), dyn_img.width(), dyn_img.height()))
    }

    fn set_clipboard_global(format: u32, bytes: &[u8]) -> bool {
        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if hmem.is_null() {
                return false;
            }
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                return false;
            }
            copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            GlobalUnlock(hmem);
            !SetClipboardData(format, hmem).is_null()
        }
    }

    pub fn write_text_to_clipboard(
        text: &str,
        rtf: Option<&str>,
        html: Option<&str>,
    ) -> Result<u32, String> {
        unsafe {
            let mut opened = false;
            for _ in 0..8 {
                if OpenClipboard(null_mut()) != 0 {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
            if !opened {
                return Err("Could not open Windows clipboard".to_string());
            }
            EmptyClipboard();

            let wide = to_wide(text);
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            set_clipboard_global(CF_UNICODETEXT as u32, bytes);

            if let Some(r) = rtf {
                let mut rb = r.as_bytes().to_vec();
                rb.push(0);
                set_clipboard_global(reg_format("Rich Text Format"), &rb);
            }
            if let Some(h) = html {
                let mut hb = h.as_bytes().to_vec();
                hb.push(0);
                set_clipboard_global(reg_format("HTML Format"), &hb);
            }

            CloseClipboard();
            Ok(GetClipboardSequenceNumber())
        }
    }

    pub fn write_image_to_clipboard(png_bytes: &[u8]) -> Result<u32, String> {
        let img = image::load_from_memory(png_bytes).map_err(|e| format!("Decode PNG failed: {e}"))?;
        let rgba = img.to_rgba8();
        let w = rgba.width();
        let h = rgba.height();

        // Build 32-bit bottom-up CF_DIB
        let mut dib = Vec::with_capacity(40 + (w * h * 4) as usize);
        dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
        dib.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
        dib.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight (positive = bottom-up)
        dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
        dib.extend_from_slice(&(w * h * 4).to_le_bytes()); // biSizeImage
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());

        for y in (0..h).rev() {
            for x in 0..w {
                let px = rgba.get_pixel(x, y);
                dib.push(px[2]); // B
                dib.push(px[1]); // G
                dib.push(px[0]); // R
                dib.push(px[3]); // A
            }
        }

        unsafe {
            let mut opened = false;
            for _ in 0..8 {
                if OpenClipboard(null_mut()) != 0 {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
            if !opened {
                return Err("Could not open Windows clipboard".to_string());
            }
            EmptyClipboard();
            set_clipboard_global(CF_DIB as u32, &dib);
            set_clipboard_global(reg_format("PNG"), png_bytes);
            CloseClipboard();
            Ok(GetClipboardSequenceNumber())
        }
    }

    pub fn write_files_to_clipboard(paths: &[String]) -> Result<u32, String> {
        // DROPFILES struct (20 bytes) + double-null-terminated UTF-16 file list
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(&20u32.to_le_bytes()); // pFiles offset
        buf.extend_from_slice(&0i32.to_le_bytes()); // pt.x
        buf.extend_from_slice(&0i32.to_le_bytes()); // pt.y
        buf.extend_from_slice(&0u32.to_le_bytes()); // fNC
        buf.extend_from_slice(&1u32.to_le_bytes()); // fWide = TRUE
        for p in paths {
            for u in OsStr::new(p).encode_wide() {
                buf.extend_from_slice(&u.to_le_bytes());
            }
            buf.extend_from_slice(&0u16.to_le_bytes());
        }
        buf.extend_from_slice(&0u16.to_le_bytes());

        unsafe {
            let mut opened = false;
            for _ in 0..8 {
                if OpenClipboard(null_mut()) != 0 {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
            if !opened {
                return Err("Could not open Windows clipboard".to_string());
            }
            EmptyClipboard();
            set_clipboard_global(CF_HDROP as u32, &buf);
            CloseClipboard();
            Ok(GetClipboardSequenceNumber())
        }
    }

    pub fn focus_and_send_ctrl_v(target_hwnd: isize) {
        unsafe {
            if target_hwnd != 0 && IsWindow(target_hwnd as HWND) != 0 {
                ShowWindow(target_hwnd as HWND, SW_RESTORE);
                SetForegroundWindow(target_hwnd as HWND);
                std::thread::sleep(std::time::Duration::from_millis(65));
            }

            let make_key = |vk: u16, up: bool| -> INPUT {
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: vk,
                            wScan: 0,
                            dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }
            };

            // Release any held modifiers first so Shift/Alt/Ctrl don't interfere
            let mut inputs = vec![
                make_key(VK_SHIFT, true),
                make_key(VK_LSHIFT, true),
                make_key(VK_RSHIFT, true),
                make_key(VK_MENU, true),
                make_key(VK_LMENU, true),
                make_key(VK_RMENU, true),
                make_key(VK_LWIN, true),
                make_key(VK_RWIN, true),
                make_key(VK_LCONTROL, true),
                make_key(VK_RCONTROL, true),
                make_key(VK_CONTROL, false),
                make_key(VK_V, false),
                make_key(VK_V, true),
                make_key(VK_CONTROL, true),
            ];
            SendInput(
                inputs.len() as u32,
                inputs.as_mut_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }

    pub fn cursor_position() -> (i32, i32) {
        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt) != 0 {
                (pt.x, pt.y)
            } else {
                (400, 300)
            }
        }
    }

    pub fn work_area_at_cursor() -> MonitorRect {
        unsafe {
            let (cx, cy) = cursor_position();
            let pt = POINT { x: cx, y: cy };
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                rcMonitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                rcWork: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                dwFlags: 0,
            };
            if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
                MonitorRect {
                    x: mi.rcWork.left,
                    y: mi.rcWork.top,
                    width: mi.rcWork.right - mi.rcWork.left,
                    height: mi.rcWork.bottom - mi.rcWork.top,
                }
            } else {
                MonitorRect {
                    x: 0,
                    y: 0,
                    width: GetSystemMetrics(SM_CXSCREEN),
                    height: GetSystemMetrics(SM_CYSCREEN),
                }
            }
        }
    }

    pub fn virtual_screen_rect() -> MonitorRect {
        unsafe {
            MonitorRect {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        }
    }

    /// Permanently disables Windows DWM zoom-in/fade-out animations on the screenshot overlay HWND
    /// and configures it as a crisp WS_POPUP | WS_EX_TOOLWINDOW (identical to Snipaste).
    pub fn configure_instant_overlay_hwnd(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let h = hwnd as HWND;
            let disable: u32 = 1;
            let _ = DwmSetWindowAttribute(
                h,
                DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                &disable as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            let new_style = (style
                & !(WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU))
                | WS_POPUP;
            SetWindowLongPtrW(h, GWL_STYLE, new_style as isize);

            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let new_ex = (ex & !WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW;
            SetWindowLongPtrW(h, GWL_EXSTYLE, new_ex as isize);

            SetWindowPos(
                h,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    /// Instantaneously reveals the overlay HWND at exact virtual screen coordinates with ZERO DWM animation.
    pub fn show_instant_overlay_hwnd(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let hw = hwnd as HWND;
            let disable: u32 = 1;
            let _ = DwmSetWindowAttribute(
                hw,
                DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                &disable as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            SetWindowPos(hw, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW);
            SetForegroundWindow(hw);
        }
    }

    pub fn hide_instant_overlay_hwnd(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            ShowWindow(hwnd as HWND, SW_HIDE);
        }
    }

    /// Enumerates visible desktop windows in top-to-bottom Z-order for Snipaste-style hover detection.
    pub fn enumerate_visible_windows(origin_x: i32, origin_y: i32) -> Vec<DetectedWindow> {
        struct Ctx {
            my_pid: u32,
            origin_x: i32,
            origin_y: i32,
            list: Vec<DetectedWindow>,
        }
        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam as *mut Ctx);
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return 1;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == ctx.my_pid {
                return 1;
            }
            let mut cloaked: u32 = 0;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                &mut cloaked as *mut u32 as *mut _,
                std::mem::size_of::<u32>() as u32,
            ) == 0
                && cloaked != 0
            {
                return 1;
            }

            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let got = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                &mut rc as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            );
            if got != 0 {
                if GetWindowRect(hwnd, &mut rc) == 0 {
                    return 1;
                }
            }
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            if w < 28 || h < 28 {
                return 1;
            }

            let mut title_buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
            let title = if len > 0 {
                String::from_utf16_lossy(&title_buf[..len as usize])
            } else {
                String::new()
            };
            // Skip invisible shell helper windows without titles unless they are taskbar/desktop
            if title == "Program Manager" || title == "Windows Input Experience" {
                return 1;
            }

            ctx.list.push(DetectedWindow {
                x: rc.left - ctx.origin_x,
                y: rc.top - ctx.origin_y,
                width: w,
                height: h,
                title,
            });
            1
        }

        let mut ctx = Ctx {
            my_pid: std::process::id(),
            origin_x,
            origin_y,
            list: Vec::new(),
        };
        unsafe {
            EnumWindows(Some(enum_cb), &mut ctx as *mut Ctx as LPARAM);
        }
        ctx.list
    }

    pub fn capture_screen() -> Result<ScreenCaptureResult, String> {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if w <= 0 || h <= 0 {
                return Err("Invalid virtual screen dimensions".to_string());
            }

            let windows = enumerate_visible_windows(x, y);

            let screen_dc = GetDC(null_mut());
            if screen_dc.is_null() {
                return Err("GetDC failed".to_string());
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let old = SelectObject(mem_dc, bmp);

            BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB as u32,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [RGBQUAD {
                    rgbBlue: 0,
                    rgbGreen: 0,
                    rgbRed: 0,
                    rgbReserved: 0,
                }],
            };

            let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                bgra.as_mut_ptr() as _,
                &mut bmi,
                DIB_RGB_COLORS,
            );

            SelectObject(mem_dc, old);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);

            // Convert BGRA -> RGBA
            for chunk in bgra.chunks_exact_mut(4) {
                chunk.swap(0, 2);
                chunk[3] = 255;
            }
            // Fast lossless PNG (CompressionType::Fast + FilterType::NoFilter) is ~10x faster than default
            let mut png_out = Vec::with_capacity((w as usize) * (h as usize));
            let encoder = PngEncoder::new_with_quality(
                &mut png_out,
                CompressionType::Fast,
                FilterType::NoFilter,
            );
            encoder
                .write_image(&bgra, w as u32, h as u32, ColorType::Rgba8.into())
                .map_err(|e| format!("PNG encode failed: {e}"))?;

            Ok(ScreenCaptureResult {
                png_bytes: png_out,
                width: w as u32,
                height: h as u32,
                x,
                y,
                windows,
            })
        }
    }

    pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
        let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let name = to_wide("Cubby");
        unsafe {
            let mut hkey = null_mut();
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_WRITE,
                &mut hkey,
            );
            if status != 0 {
                return Err(format!("RegOpenKeyExW failed: {status}"));
            }
            if enabled {
                let exe = std::env::current_exe()
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .to_string();
                let quoted = format!("\"{exe}\"");
                let wide_val = to_wide(&quoted);
                let res = RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    wide_val.as_ptr() as *const u8,
                    (wide_val.len() * 2) as u32,
                );
                RegCloseKey(hkey);
                if res != 0 {
                    return Err(format!("RegSetValueExW failed: {res}"));
                }
            } else {
                let _ = RegDeleteValueW(hkey, name.as_ptr());
                RegCloseKey(hkey);
            }
        }
        Ok(())
    }

    pub fn is_launch_at_login_enabled() -> bool {
        let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let name = to_wide("Cubby");
        unsafe {
            let mut hkey = null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return false;
            }
            let mut data_len = 0u32;
            let exists = RegQueryValueExW(
                hkey,
                name.as_ptr(),
                null_mut(),
                null_mut(),
                null_mut(),
                &mut data_len,
            ) == 0;
            RegCloseKey(hkey);
            exists
        }
    }

    pub fn open_target(target: &str) -> Result<(), String> {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,\"{path}\""))
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(windows)]
pub use imp::*;
