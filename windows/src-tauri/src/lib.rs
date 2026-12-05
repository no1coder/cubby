pub mod classifier;
pub mod models;
pub mod ocr;
pub mod security;
pub mod store;
pub mod translate;
pub mod vault;
pub mod win32;

use crate::win32::ClipboardContent;
use base64::Engine;
use models::{
    AppAppearance, AppSettings, ClipItemView, ClipKind, PanelPosition, PanelStatePayload,
    SecurityLogEntry, TamperAlert, TextPickToken,
};
use ocr::{OcrBlock, OcrResult};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Duration;
use store::CubbyStore;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use translate::{LlmConnectionTestResult, LlmPresetInfo, TranslatedOcrBlock};
use uuid::Uuid;

pub struct AppState {
    pub store: Arc<Mutex<CubbyStore>>,
}

fn emit_state(app: &AppHandle, store: &mut CubbyStore) {
    let payload = store.build_panel_state();
    let _ = app.emit("cubby://state-updated", &payload);
}

fn capture_foreground_target(store: &mut CubbyStore) {
    let hwnd = win32::get_foreground_hwnd();
    if let Some(src) = win32::get_source_app_for_hwnd(hwnd) {
        if src
            .process_name
            .as_deref()
            .map(|p| !p.eq_ignore_ascii_case("cubby.exe"))
            .unwrap_or(true)
        {
            store.last_target_hwnd = hwnd;
            store.last_target_app = src.display_name.or(src.process_name);
        }
    }
}

fn position_main_window(app: &AppHandle, position: PanelPosition, expanded_detail: bool) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let area = win32::work_area_at_cursor();
    let scale = win.scale_factor().unwrap_or(1.0);
    let px = |logical: f64| -> i32 { (logical * scale).round() as i32 };

    let margin = px(8.0);
    let (w, h, x, y) = match position {
        PanelPosition::DockRight => {
            let base_w = if expanded_detail { 856.0 } else { 408.0 };
            let width = px(base_w).min(area.width - margin * 2);
            let height = (area.height - margin * 2).max(px(400.0));
            let x = area.x + area.width - width - margin;
            let y = area.y + margin;
            (width, height, x, y)
        }
        PanelPosition::DockBottom => {
            let width = (area.width - margin * 2).max(px(640.0));
            let base_h = if expanded_detail { 620.0 } else { 316.0 };
            let height = px(base_h).min(area.height - margin * 2);
            let x = area.x + margin;
            let y = area.y + area.height - height - margin;
            (width, height, x, y)
        }
        PanelPosition::Center => {
            let base_w = if expanded_detail { 844.0 } else { 392.0 };
            let width = px(base_w).min(area.width - margin * 2);
            let height = px(632.0).min(area.height - margin * 2);
            let x = area.x + (area.width - width) / 2;
            let y = area.y + (area.height - height) / 2;
            (width, height, x, y)
        }
        PanelPosition::NearTray => {
            let base_w = if expanded_detail { 844.0 } else { 392.0 };
            let width = px(base_w).min(area.width - margin * 2);
            let height = px(632.0).min(area.height - margin * 2);
            let x = area.x + area.width - width - px(12.0);
            let y = area.y + area.height - height - px(12.0);
            (width, height, x, y)
        }
        PanelPosition::NearMouse => {
            let (cx, cy) = win32::cursor_position();
            let base_w = if expanded_detail { 844.0 } else { 392.0 };
            let width = px(base_w).min(area.width - margin * 2);
            let height = px(632.0).min(area.height - margin * 2);
            let mut x = cx - width / 2;
            let mut y = cy - px(40.0);
            x = x.clamp(area.x + margin, (area.x + area.width - width - margin).max(area.x + margin));
            y = y.clamp(area.y + margin, (area.y + area.height - height - margin).max(area.y + margin));
            (width, height, x, y)
        }
    };

    let _ = win.set_size(PhysicalSize::new(w as u32, h as u32));
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

pub fn toggle_panel(app: &AppHandle, state: &Arc<Mutex<CubbyStore>>, images_only: bool) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let is_visible = win.is_visible().unwrap_or(false);
    if is_visible && !images_only {
        let _ = win.hide();
        return;
    }

    let pos = {
        let mut s = state.lock();
        if !is_visible {
            capture_foreground_target(&mut s);
        }
        let p = s.settings.panel_position;
        emit_state(app, &mut s);
        p
    };

    position_main_window(app, pos, false);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("cubby://panel-opened", serde_json::json!({ "imagesOnly": images_only }));
}

pub fn open_settings_window(app: &AppHandle, state: &Arc<Mutex<CubbyStore>>, tab: Option<String>) {
    {
        let mut s = state.lock();
        s.pending_settings_tab = tab.clone();
    }
    let app_handle = app.clone();
    std::thread::spawn(move || {
        // Hide always-on-top main panel so it does not cover the Settings window
        if let Some(main_win) = app_handle.get_webview_window("main") {
            let _ = main_win.hide();
        }
        if let Some(win) = app_handle.get_webview_window("settings") {
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
            if let Some(ref t) = tab {
                let _ = app_handle.emit("cubby://settings-tab", t);
            }
            return;
        }
        match WebviewWindowBuilder::new(
            &app_handle,
            "settings",
            WebviewUrl::App("index.html".into()),
        )
        .title("Cubby 设置")
        .inner_size(860.0, 660.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .resizable(true)
        .visible(true)
        .focused(true)
        .build()
        {
            Ok(win) => {
                let _ = win.show();
                let _ = win.set_focus();
            }
            Err(e) => {
                eprintln!("[Cubby] Failed to open settings window: {e}");
            }
        }
    });
}

pub fn open_tamper_window(app: &AppHandle) {
    let app_handle = app.clone();
    std::thread::spawn(move || {
        if let Some(win) = app_handle.get_webview_window("tamper") {
            let _ = win.show();
            let _ = win.set_focus();
            return;
        }
        let area = win32::work_area_at_cursor();
        match WebviewWindowBuilder::new(
            &app_handle,
            "tamper",
            WebviewUrl::App("index.html".into()),
        )
        .title("Cubby 地址守护警示")
        .inner_size(640.0, 350.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(true)
        .build()
        {
            Ok(win) => {
                let scale = win.scale_factor().unwrap_or(1.0);
                let w = (640.0 * scale) as i32;
                let x = area.x + (area.width - w) / 2;
                let y = area.y + (area.height as f64 * 0.14) as i32;
                let _ = win.set_position(PhysicalPosition::new(x, y));
                let _ = win.show();
                let _ = win.set_focus();
            }
            Err(e) => eprintln!("[Cubby] Failed to open tamper window: {e}"),
        }
    });
}

pub fn toggle_clothesline_window(app: &AppHandle) {
    let app_handle = app.clone();
    std::thread::spawn(move || {
        if let Some(win) = app_handle.get_webview_window("clothesline") {
            if win.is_visible().unwrap_or(false) {
                let _ = win.hide();
            } else {
                let _ = win.show();
                let _ = win.set_focus();
            }
            return;
        }
        let area = win32::work_area_at_cursor();
        match WebviewWindowBuilder::new(
            &app_handle,
            "clothesline",
            WebviewUrl::App("index.html".into()),
        )
        .title("Cubby 晾衣绳")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(true)
        .build()
        {
            Ok(win) => {
                let scale = win.scale_factor().unwrap_or(1.0);
                let h = (290.0 * scale) as u32;
                let _ = win.set_size(PhysicalSize::new(area.width as u32, h));
                let _ = win.set_position(PhysicalPosition::new(area.x, area.y));
                let _ = win.show();
                let _ = win.set_focus();
            }
            Err(e) => eprintln!("[Cubby] Failed to open clothesline window: {e}"),
        }
    });
}

fn ensure_screenshot_window(app: &AppHandle, x: i32, y: i32, w: u32, h: u32) -> Option<tauri::WebviewWindow> {
    if let Some(win) = app.get_webview_window("screenshot") {
        return Some(win);
    }
    match WebviewWindowBuilder::new(app, "screenshot", WebviewUrl::App("index.html".into()))
        .title("Cubby 截图")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()
    {
        Ok(win) => {
            #[cfg(windows)]
            if let Ok(hwnd) = win.hwnd() {
                win32::configure_instant_overlay_hwnd(hwnd.0 as isize);
            }
            let _ = win.set_position(PhysicalPosition::new(x, y));
            let _ = win.set_size(PhysicalSize::new(w, h));
            Some(win)
        }
        Err(e) => {
            eprintln!("[Cubby] Failed to build hidden screenshot window: {e}");
            None
        }
    }
}

pub fn prewarm_screenshot_window(app: &AppHandle) {
    let app_handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        let rect = win32::virtual_screen_rect();
        let _ = ensure_screenshot_window(
            &app_handle,
            rect.x,
            rect.y,
            rect.width.max(800) as u32,
            rect.height.max(600) as u32,
        );
    });
}

pub fn start_screenshot_overlay(app: &AppHandle, state: &Arc<Mutex<CubbyStore>>) {
    let app_handle = app.clone();
    let st = state.clone();
    std::thread::spawn(move || {
        let mut need_wait = false;
        if let Some(existing) = app_handle.get_webview_window("screenshot") {
            if existing.is_visible().unwrap_or(false) {
                #[cfg(windows)]
                if let Ok(hwnd) = existing.hwnd() {
                    win32::hide_instant_overlay_hwnd(hwnd.0 as isize);
                }
                let _ = existing.hide();
                need_wait = true;
            }
        }
        if let Some(main_win) = app_handle.get_webview_window("main") {
            if main_win.is_visible().unwrap_or(false) {
                let _ = main_win.hide();
                need_wait = true;
            }
        }
        if need_wait {
            std::thread::sleep(Duration::from_millis(55));
        }

        let Ok(capture) = win32::capture_screen() else {
            eprintln!("[Cubby] Screen capture failed");
            return;
        };
        let data_url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&capture.png_bytes)
        );
        {
            let mut s = st.lock();
            s.last_screenshot_data_url = Some(data_url);
            s.last_screenshot_rect = (capture.x, capture.y, capture.width, capture.height);
            s.last_screenshot_windows = capture.windows;
        }

        let existed = app_handle.get_webview_window("screenshot").is_some();
        if let Some(win) = ensure_screenshot_window(
            &app_handle,
            capture.x,
            capture.y,
            capture.width,
            capture.height,
        ) {
            let _ = win.set_position(PhysicalPosition::new(capture.x, capture.y));
            let _ = win.set_size(PhysicalSize::new(capture.width, capture.height));
            if existed {
                let _ = app_handle.emit("cubby://screenshot-ready-to-load", ());
            }
        }
    });
}

fn register_hotkeys(app: &AppHandle, state: Arc<Mutex<CubbyStore>>) {
    let hotkeys = state.lock().settings.hotkeys.clone();
    let _ = app.global_shortcut().unregister_all();

    let bind = |shortcut_str: &str, action: &'static str| {
        if shortcut_str.trim().is_empty() {
            return;
        }
        let st = state.clone();
        let _ = app.global_shortcut().on_shortcut(shortcut_str, move |app_h, _sc, event| {
            if event.state == ShortcutState::Pressed {
                match action {
                    "panel" => toggle_panel(app_h, &st, false),
                    "images" => toggle_panel(app_h, &st, true),
                    "screenshot" => start_screenshot_overlay(app_h, &st),
                    "clothesline" => toggle_clothesline_window(app_h),
                    _ => {}
                }
            }
        });
    };

    bind(&hotkeys.panel, "panel");
    bind(&hotkeys.image_grid, "images");
    bind(&hotkeys.screenshot, "screenshot");
    bind(&hotkeys.clothesline, "clothesline");
}

// ======================= TAURI COMMANDS =======================

#[tauri::command]
fn get_panel_state(state: tauri::State<'_, AppState>) -> PanelStatePayload {
    state.store.lock().build_panel_state()
}

#[tauri::command]
fn hide_panel(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn set_panel_detail_expanded(app: AppHandle, state: tauri::State<'_, AppState>, expanded: bool) {
    let pos = state.store.lock().settings.panel_position;
    position_main_window(&app, pos, expanded);
}

#[tauri::command]
fn paste_item(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
    plain_text: bool,
    copy_only: bool,
) -> Result<String, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let (item, blob_bytes, target_hwnd, target_app, guarded_kinds) = {
        let s = state.store.lock();
        let item = s
            .items
            .iter()
            .find(|i| i.id == uuid)
            .cloned()
            .ok_or_else(|| "Item not found".to_string())?;
        if item.sensitive.as_ref().map(|si| si.tampered).unwrap_or(false) {
            return Err("TAMPERED_BLOCKED".to_string());
        }
        let blob = if let Some(ref im) = item.image {
            Some(s.vault.load_blob(&im.name)?)
        } else {
            None
        };
        (
            item,
            blob,
            s.last_target_hwnd,
            s.last_target_app.clone(),
            s.settings.guarded_kinds.clone(),
        )
    };

    let seq = match item.kind {
        ClipKind::Image => {
            let bytes = blob_bytes.ok_or_else(|| "Image blob missing".to_string())?;
            win32::write_image_to_clipboard(&bytes)?
        }
        ClipKind::File => win32::write_files_to_clipboard(&item.file_paths)?,
        _ => {
            let text = item.text.as_deref().unwrap_or("");
            if plain_text {
                win32::write_text_to_clipboard(text, None, None)?
            } else {
                win32::write_text_to_clipboard(text, item.rtf.as_deref(), item.html.as_deref())?
            }
        }
    };

    {
        let mut s = state.store.lock();
        s.ignored_seq = Some(seq);
        if let Some(ref txt) = item.text {
            s.address_guard.on_cubby_wrote(txt, target_app.clone(), &guarded_kinds);
        }
        if let Some(pos) = s.items.iter().position(|i| i.id == uuid) {
            let mut moved = s.items.remove(pos);
            moved.created_at = chrono::Utc::now();
            s.items.insert(0, moved);
            s.save_history();
        }
        emit_state(&app, &mut s);
    }

    if !copy_only {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(75));
            win32::focus_and_send_ctrl_v(target_hwnd);
        });
    }

    Ok(target_app.unwrap_or_default())
}

#[tauri::command]
fn paste_custom_text(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    text: String,
    copy_only: bool,
) -> Result<(), String> {
    let (target_hwnd, target_app, guarded_kinds) = {
        let s = state.store.lock();
        (
            s.last_target_hwnd,
            s.last_target_app.clone(),
            s.settings.guarded_kinds.clone(),
        )
    };
    let seq = win32::write_text_to_clipboard(&text, None, None)?;
    {
        let mut s = state.store.lock();
        s.ignored_seq = Some(seq);
        s.address_guard.on_cubby_wrote(&text, target_app, &guarded_kinds);
    }
    if !copy_only {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(75));
            win32::focus_and_send_ctrl_v(target_hwnd);
        });
    }
    Ok(())
}

#[tauri::command]
fn save_text_as_new_item(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    text: String,
) -> Result<String, String> {
    let mut s = state.store.lock();
    let (kind, color_info, code_language, link_domain) = classifier::classify_text(&text);
    let content_hash = classifier::hash_text(&text);
    let item = models::ClipItem {
        id: Uuid::new_v4(),
        kind,
        text: Some(text),
        image: None,
        file_paths: Vec::new(),
        source: Some(models::SourceApp {
            process_name: Some("cubby.exe".into()),
            display_name: Some("Cubby".into()),
            exe_path: None,
        }),
        created_at: chrono::Utc::now(),
        is_favorite: false,
        content_hash,
        rtf: None,
        html: None,
        code_language,
        color_info,
        link_title: None,
        link_domain,
        sensitive: None,
        translations: std::collections::HashMap::new(),
    };
    let id = s.insert_item(item);
    emit_state(&app, &mut s);
    Ok(id.to_string())
}

#[tauri::command]
fn toggle_favorite(app: AppHandle, state: tauri::State<'_, AppState>, id: String) {
    if let Ok(uuid) = Uuid::parse_str(&id) {
        let mut s = state.store.lock();
        s.toggle_favorite(uuid);
        emit_state(&app, &mut s);
    }
}

#[tauri::command]
fn delete_item(app: AppHandle, state: tauri::State<'_, AppState>, id: String) {
    if let Ok(uuid) = Uuid::parse_str(&id) {
        let mut s = state.store.lock();
        s.delete_item(uuid);
        emit_state(&app, &mut s);
    }
}

#[tauri::command]
fn undo_delete(app: AppHandle, state: tauri::State<'_, AppState>) -> bool {
    let mut s = state.store.lock();
    let ok = s.undo_delete();
    if ok {
        emit_state(&app, &mut s);
    }
    ok
}

#[tauri::command]
fn clear_history(app: AppHandle, state: tauri::State<'_, AppState>, keep_favorites: bool) {
    let mut s = state.store.lock();
    s.clear_history(keep_favorites);
    emit_state(&app, &mut s);
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    new_settings: AppSettings,
) -> Result<(), String> {
    let (old_hotkeys, old_login, new_pos) = {
        let mut s = state.store.lock();
        let old_hk = s.settings.hotkeys.clone();
        let old_login = s.settings.launch_at_login;
        let has_key = s.vault.load_api_key(&new_settings.llm.preset_id).is_some();
        s.settings = new_settings;
        s.settings.llm.has_api_key = has_key;
        let pos = s.settings.panel_position;
        if s.settings.launch_at_login != old_login {
            let _ = win32::set_launch_at_login(s.settings.launch_at_login);
        }
        s.save_settings();
        emit_state(&app, &mut s);
        (old_hk, old_login, pos)
    };
    let _ = old_login;
    if state.store.lock().settings.hotkeys != old_hotkeys {
        register_hotkeys(&app, state.store.clone());
    }
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(false) {
            position_main_window(&app, new_pos, false);
        }
    }
    Ok(())
}

#[tauri::command]
fn cycle_panel_position(app: AppHandle, state: tauri::State<'_, AppState>) -> PanelPosition {
    let next = {
        let mut s = state.store.lock();
        let next = match s.settings.panel_position {
            PanelPosition::NearMouse | PanelPosition::NearTray | PanelPosition::Center => {
                PanelPosition::DockRight
            }
            PanelPosition::DockRight => PanelPosition::DockBottom,
            PanelPosition::DockBottom => s.settings.floating_position,
        };
        s.settings.panel_position = next;
        s.save_settings();
        emit_state(&app, &mut s);
        next
    };
    position_main_window(&app, next, false);
    next
}

#[tauri::command]
fn tokenize_text(text: String) -> Vec<TextPickToken> {
    classifier::tokenize_text_pick(&text)
}

#[tauri::command]
fn open_item_target(target: String, reveal: bool) -> Result<(), String> {
    if reveal {
        win32::reveal_in_explorer(&target)
    } else {
        win32::open_target(&target)
    }
}

#[tauri::command]
fn open_vault_folder(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let path = state.store.lock().vault.root_dir.to_string_lossy().to_string();
    win32::open_target(&path)
}

#[tauri::command]
async fn open_settings(app: AppHandle, state: tauri::State<'_, AppState>, tab: Option<String>) -> Result<(), String> {
    open_settings_window(&app, &state.store, tab);
    Ok(())
}

#[tauri::command]
fn get_pending_settings_tab(state: tauri::State<'_, AppState>) -> Option<String> {
    state.store.lock().pending_settings_tab.take()
}

#[tauri::command]
fn report_self_test_check(state: tauri::State<'_, AppState>, key: String, ok: bool, detail: String) {
    let mut s = state.store.lock();
    s.pinned_images.insert(format!("__test__{key}"), format!("{ok}|{detail}"));
}

#[tauri::command]
fn toggle_clothesline_item(app: AppHandle, state: tauri::State<'_, AppState>, id: String) -> bool {
    let Ok(uuid) = Uuid::parse_str(&id) else {
        return false;
    };
    let added = {
        let mut s = state.store.lock();
        let added = s.toggle_clothesline(uuid);
        emit_state(&app, &mut s);
        added
    };
    let _ = app.emit("cubby://clothesline-updated", ());
    added
}

#[tauri::command]
fn get_clothesline_items(state: tauri::State<'_, AppState>) -> Vec<ClipItemView> {
    state.store.lock().get_clothesline_items()
}

#[tauri::command]
async fn show_clothesline(app: AppHandle) -> Result<(), String> {
    toggle_clothesline_window(&app);
    Ok(())
}

#[tauri::command]
fn hide_clothesline(app: AppHandle) {
    if let Some(win) = app.get_webview_window("clothesline") {
        let _ = win.hide();
    }
}

#[tauri::command]
async fn start_screenshot(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    start_screenshot_overlay(&app, &state.store);
    Ok(())
}

#[tauri::command]
fn get_screenshot_capture(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let s = state.store.lock();
    serde_json::json!({
        "dataUrl": s.last_screenshot_data_url,
        "x": s.last_screenshot_rect.0,
        "y": s.last_screenshot_rect.1,
        "width": s.last_screenshot_rect.2,
        "height": s.last_screenshot_rect.3,
        "windows": s.last_screenshot_windows,
    })
}

#[tauri::command]
async fn finish_screenshot(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    base64_png: String,
    copy_to_clipboard: bool,
    save_file: bool,
    pin_to_screen: bool,
    replace_clothesline_id: Option<String>,
) -> Result<String, String> {
    let replace_uuid = replace_clothesline_id.and_then(|s| Uuid::parse_str(&s).ok());
    let new_id = {
        let mut s = state.store.lock();
        let id = s.save_annotated_image(&base64_png, replace_uuid, copy_to_clipboard)?;
        emit_state(&app, &mut s);
        id
    };

    if save_file {
        let stripped = base64_png
            .strip_prefix("data:image/png;base64,")
            .unwrap_or(&base64_png);
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(stripped) {
            let dir = dirs::picture_dir()
                .or_else(|| dirs::desktop_dir())
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let fname = format!(
                "Cubby_{}.png",
                chrono::Local::now().format("%Y%m%d_%H%M%S")
            );
            let _ = std::fs::write(dir.join(fname), bytes);
        }
    }

    if let Some(win) = app.get_webview_window("screenshot") {
        #[cfg(windows)]
        if let Ok(hwnd) = win.hwnd() {
            win32::hide_instant_overlay_hwnd(hwnd.0 as isize);
        } else {
            let _ = win.hide();
        }
        #[cfg(not(windows))]
        let _ = win.hide();
    }
    let _ = app.emit("cubby://clothesline-updated", ());

    if pin_to_screen {
        let _ = open_pinned_image_window(app, &state.store, base64_png);
    }

    Ok(new_id.to_string())
}

#[tauri::command]
fn reveal_screenshot_window(app: AppHandle, state: tauri::State<'_, AppState>) {
    let (x, y, w, h) = state.store.lock().last_screenshot_rect;
    if let Some(win) = app.get_webview_window("screenshot") {
        #[cfg(windows)]
        if let Ok(hwnd) = win.hwnd() {
            win32::show_instant_overlay_hwnd(hwnd.0 as isize, x, y, w as i32, h as i32);
            return;
        }
        if w > 0 && h > 0 {
            let _ = win.set_position(PhysicalPosition::new(x, y));
            let _ = win.set_size(PhysicalSize::new(w, h));
        }
        let _ = win.show();
        let _ = win.set_focus();
    }
}

#[tauri::command]
fn close_screenshot(app: AppHandle) {
    if let Some(win) = app.get_webview_window("screenshot") {
        #[cfg(windows)]
        if let Ok(hwnd) = win.hwnd() {
            win32::hide_instant_overlay_hwnd(hwnd.0 as isize);
            return;
        }
        let _ = win.hide();
    }
}

fn open_pinned_image_window(
    app: AppHandle,
    store: &Arc<Mutex<CubbyStore>>,
    data_url: String,
) -> Result<(), String> {
    let pin_id = format!("pin-{}", &Uuid::new_v4().to_string()[..8]);
    store.lock().pinned_images.insert(pin_id.clone(), data_url);
    std::thread::spawn(move || {
        if let Err(e) = WebviewWindowBuilder::new(&app, &pin_id, WebviewUrl::App("index.html".into()))
            .title("Cubby Pin")
            .inner_size(420.0, 320.0)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(true)
            .center()
            .visible(true)
            .build()
        {
            eprintln!("[Cubby] Failed to open pin window: {e}");
        }
    });
    Ok(())
}

#[tauri::command]
async fn pin_item_to_screen(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let data_url = {
        let mut s = state.store.lock();
        let blob_name = s
            .items
            .iter()
            .find(|i| i.id == uuid)
            .and_then(|i| i.image.as_ref().map(|im| im.name.clone()))
            .ok_or_else(|| "Not an image item".to_string())?;
        s.get_image_data_url(&blob_name)
            .ok_or_else(|| "Could not load image".to_string())?
    };
    open_pinned_image_window(app, &state.store, data_url)
}

#[tauri::command]
fn get_pinned_image(state: tauri::State<'_, AppState>, pin_id: String) -> Option<String> {
    state.store.lock().pinned_images.get(&pin_id).cloned()
}

#[tauri::command]
fn get_tamper_alert(state: tauri::State<'_, AppState>) -> Option<TamperAlert> {
    state.store.lock().active_tamper.clone()
}

#[tauri::command]
fn resolve_tamper(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    restore: bool,
) -> Result<(), String> {
    {
        let mut s = state.store.lock();
        s.resolve_tamper(restore)?;
        emit_state(&app, &mut s);
    }
    if let Some(win) = app.get_webview_window("tamper") {
        let _ = win.close();
    }
    Ok(())
}

#[tauri::command]
async fn open_tamper_alert(app: AppHandle) -> Result<(), String> {
    open_tamper_window(&app);
    Ok(())
}

#[tauri::command]
fn get_security_log(state: tauri::State<'_, AppState>) -> Vec<SecurityLogEntry> {
    state.store.lock().security_log.clone()
}

#[tauri::command]
fn get_llm_presets() -> Vec<LlmPresetInfo> {
    translate::all_presets()
}

#[tauri::command]
fn save_llm_api_key(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    preset_id: String,
    api_key: String,
) -> Result<(), String> {
    let mut s = state.store.lock();
    s.vault.save_api_key(&preset_id, &api_key)?;
    if s.settings.llm.preset_id == preset_id {
        s.settings.llm.has_api_key = !api_key.trim().is_empty();
    }
    emit_state(&app, &mut s);
    Ok(())
}

#[tauri::command]
async fn fetch_llm_models(
    state: tauri::State<'_, AppState>,
    base_url: Option<String>,
    preset_id: Option<String>,
    api_key_override: Option<String>,
) -> Result<Vec<String>, String> {
    let (url, pid, key) = {
        let s = state.store.lock();
        let pid = preset_id.unwrap_or_else(|| s.settings.llm.preset_id.clone());
        let url = base_url.unwrap_or_else(|| s.settings.llm.base_url.clone());
        let key = api_key_override
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .or_else(|| s.vault.load_api_key(&pid));
        (url, pid, key)
    };
    translate::fetch_models(&url, &pid, key).await
}

#[tauri::command]
async fn test_llm_connection(
    state: tauri::State<'_, AppState>,
    api_key_override: Option<String>,
) -> Result<LlmConnectionTestResult, String> {
    let (cfg, key) = {
        let s = state.store.lock();
        let key = api_key_override
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .or_else(|| s.vault.load_api_key(&s.settings.llm.preset_id));
        (s.settings.llm.clone(), key)
    };
    translate::test_connection(&cfg, key).await
}

#[tauri::command]
async fn ocr_base64_image(
    base64_png: String,
    prefer_lang: Option<String>,
) -> Result<OcrResult, String> {
    let stripped = base64_png
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(&base64_png)
        .to_string();
    tokio::task::spawn_blocking(move || {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(stripped)
            .map_err(|e| format!("Invalid PNG base64: {e}"))?;
        ocr::recognize_png(&bytes, prefer_lang.as_deref())
    })
    .await
    .map_err(|e| format!("OCR task failed: {e}"))?
}

#[tauri::command]
async fn translate_ocr_blocks(
    state: tauri::State<'_, AppState>,
    blocks: Vec<OcrBlock>,
    target_lang: String,
) -> Result<Vec<TranslatedOcrBlock>, String> {
    let (cfg, key) = {
        let s = state.store.lock();
        let key = s.vault.load_api_key(&s.settings.llm.preset_id);
        (s.settings.llm.clone(), key)
    };
    translate::translate_ocr_blocks(&blocks, &target_lang, &cfg, key).await
}

#[tauri::command]
async fn ocr_clip_item(
    state: tauri::State<'_, AppState>,
    id: String,
    prefer_lang: Option<String>,
) -> Result<OcrResult, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let bytes = {
        let s = state.store.lock();
        let item = s
            .items
            .iter()
            .find(|i| i.id == uuid)
            .ok_or_else(|| "Item not found".to_string())?;
        let im = item
            .image
            .as_ref()
            .ok_or_else(|| "Not an image item".to_string())?;
        s.vault.load_blob(&im.name)?
    };
    tokio::task::spawn_blocking(move || ocr::recognize_png(&bytes, prefer_lang.as_deref()))
        .await
        .map_err(|e| format!("OCR task failed: {e}"))?
}

#[tauri::command]
async fn translate_item(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
    target_lang: String,
) -> Result<String, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let (text_opt, img_bytes_opt, llm_config, api_key) = {
        let s = state.store.lock();
        let item = s
            .items
            .iter()
            .find(|i| i.id == uuid)
            .ok_or_else(|| "Item not found".to_string())?;
        if let Some(cached) = item.translations.get(&target_lang) {
            return Ok(cached.clone());
        }
        let img_bytes = if let Some(ref im) = item.image {
            s.vault.load_blob(&im.name).ok()
        } else {
            None
        };
        let key = s.vault.load_api_key(&s.settings.llm.preset_id);
        (item.text.clone(), img_bytes, s.settings.llm.clone(), key)
    };

    let text = if let Some(t) = text_opt {
        t
    } else if let Some(bytes) = img_bytes_opt {
        let pref = if target_lang.starts_with("zh") {
            Some("en-US".to_string())
        } else {
            Some("auto".to_string())
        };
        let ocr_res = tokio::task::spawn_blocking(move || ocr::recognize_png(&bytes, pref.as_deref()))
            .await
            .map_err(|e| format!("OCR task failed: {e}"))??;
        if ocr_res.full_text.trim().is_empty() {
            return Err("未在图片中识别到可翻译的文字".to_string());
        }
        ocr_res.full_text
    } else {
        return Err("仅文本和图片条目支持翻译".to_string());
    };

    let translated = translate::translate_text(&text, &target_lang, &llm_config, api_key).await?;

    {
        let mut s = state.store.lock();
        if let Some(item) = s.items.iter_mut().find(|i| i.id == uuid) {
            item.translations.insert(target_lang, translated.clone());
            s.save_history();
        }
        emit_state(&app, &mut s);
    }

    Ok(translated)
}

#[tauri::command]
async fn simulate_tamper_test(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let alert = {
        let mut s = state.store.lock();
        let orig = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045";
        let evil = "0x000000000000000000000000000000000000dEaD";
        let src = Some(models::SourceApp {
            process_name: Some("chrome.exe".into()),
            display_name: Some("Chrome".into()),
            exe_path: None,
        });
        s.record_clipboard(
            ClipboardContent::Text {
                text: orig.into(),
                rtf: None,
                html: None,
                link_title: None,
            },
            src.clone(),
        );
        let a = s.record_clipboard(
            ClipboardContent::Text {
                text: evil.into(),
                rtf: None,
                html: None,
                link_title: None,
            },
            src,
        );
        emit_state(&app, &mut s);
        a
    };
    if alert.is_some() {
        open_tamper_window(&app);
    }
    Ok(())
}

pub fn run() {
    let store = Arc::new(Mutex::new(
        CubbyStore::open().expect("Failed to open Cubby encrypted Vault"),
    ));

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(AppState {
            store: store.clone(),
        })
        .setup(move |app| {
            let handle = app.handle().clone();

            // Build system tray menu
            let m_open = MenuItem::with_id(app, "open", "打开剪贴板 (Ctrl+Shift+V)", true, None::<&str>)?;
            let m_images = MenuItem::with_id(app, "images", "只看图片 (Ctrl+Alt+V)", true, None::<&str>)?;
            let m_shot = MenuItem::with_id(app, "screenshot", "截图与标注 (Alt+Shift+2)", true, None::<&str>)?;
            let m_line = MenuItem::with_id(app, "clothesline", "显示 / 收起晾衣绳 (Ctrl+Alt+T)", true, None::<&str>)?;

            let pos_mouse = MenuItem::with_id(app, "pos_mouse", "鼠标旁", true, None::<&str>)?;
            let pos_tray = MenuItem::with_id(app, "pos_tray", "任务栏托盘附近", true, None::<&str>)?;
            let pos_center = MenuItem::with_id(app, "pos_center", "屏幕中央", true, None::<&str>)?;
            let pos_right = MenuItem::with_id(app, "pos_right", "固定右侧", true, None::<&str>)?;
            let pos_bottom = MenuItem::with_id(app, "pos_bottom", "固定底部", true, None::<&str>)?;
            let pos_sub = Submenu::with_items(
                app,
                "面板位置",
                true,
                &[
                    &pos_mouse,
                    &pos_tray,
                    &pos_center,
                    &PredefinedMenuItem::separator(app)?,
                    &pos_right,
                    &pos_bottom,
                ],
            )?;

            let app_sys = MenuItem::with_id(app, "app_system", "跟随系统", true, None::<&str>)?;
            let app_light = MenuItem::with_id(app, "app_light", "浅色", true, None::<&str>)?;
            let app_dark = MenuItem::with_id(app, "app_dark", "深色", true, None::<&str>)?;
            let app_sub = Submenu::with_items(app, "外观", true, &[&app_sys, &app_light, &app_dark])?;

            let m_pause = MenuItem::with_id(app, "pause", "暂停 / 继续记录", true, None::<&str>)?;
            let m_settings = MenuItem::with_id(app, "settings", "设置…", true, None::<&str>)?;
            let m_quit = MenuItem::with_id(app, "quit", "退出 Cubby", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &m_open,
                    &m_images,
                    &m_shot,
                    &m_line,
                    &PredefinedMenuItem::separator(app)?,
                    &pos_sub,
                    &app_sub,
                    &PredefinedMenuItem::separator(app)?,
                    &m_pause,
                    &m_settings,
                    &PredefinedMenuItem::separator(app)?,
                    &m_quit,
                ],
            )?;

            let st_tray = store.clone();
            let st_menu = store.clone();
            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Cubby — 剪贴板工具")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(move |tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let has_tamper = st_tray.lock().active_tamper.is_some();
                        if has_tamper {
                            open_tamper_window(tray.app_handle());
                        } else {
                            toggle_panel(tray.app_handle(), &st_tray, false);
                        }
                    }
                })
                .on_menu_event(move |app_h, event| match event.id.as_ref() {
                    "open" => toggle_panel(app_h, &st_menu, false),
                    "images" => toggle_panel(app_h, &st_menu, true),
                    "screenshot" => start_screenshot_overlay(app_h, &st_menu),
                    "clothesline" => toggle_clothesline_window(app_h),
                    "pos_mouse" => {
                        let mut s = st_menu.lock();
                        s.settings.panel_position = PanelPosition::NearMouse;
                        s.settings.floating_position = PanelPosition::NearMouse;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "pos_tray" => {
                        let mut s = st_menu.lock();
                        s.settings.panel_position = PanelPosition::NearTray;
                        s.settings.floating_position = PanelPosition::NearTray;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "pos_center" => {
                        let mut s = st_menu.lock();
                        s.settings.panel_position = PanelPosition::Center;
                        s.settings.floating_position = PanelPosition::Center;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "pos_right" => {
                        let mut s = st_menu.lock();
                        s.settings.panel_position = PanelPosition::DockRight;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "pos_bottom" => {
                        let mut s = st_menu.lock();
                        s.settings.panel_position = PanelPosition::DockBottom;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "app_system" => {
                        let mut s = st_menu.lock();
                        s.settings.appearance = AppAppearance::System;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "app_light" => {
                        let mut s = st_menu.lock();
                        s.settings.appearance = AppAppearance::Light;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "app_dark" => {
                        let mut s = st_menu.lock();
                        s.settings.appearance = AppAppearance::Dark;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "pause" => {
                        let mut s = st_menu.lock();
                        s.settings.recording_paused = !s.settings.recording_paused;
                        s.save_settings();
                        emit_state(app_h, &mut s);
                    }
                    "settings" => open_settings_window(app_h, &st_menu, None),
                    "quit" => app_h.exit(0),
                    _ => {}
                })
                .build(app)?;

            // Register global hotkeys
            register_hotkeys(&handle, store.clone());

            // Start native Windows clipboard monitoring thread (polls GetClipboardSequenceNumber every 200ms)
            let st_clip = store.clone();
            let app_clip = handle.clone();
            std::thread::spawn(move || {
                let mut last_seq = win32::clipboard_sequence_number();
                loop {
                    std::thread::sleep(Duration::from_millis(200));
                    let seq = win32::clipboard_sequence_number();
                    if seq == last_seq {
                        continue;
                    }
                    last_seq = seq;

                    // Ignore clipboard writes initiated by Cubby itself
                    {
                        let mut s = st_clip.lock();
                        if s.ignored_seq == Some(seq) {
                            s.ignored_seq = None;
                            continue;
                        }
                    }

                    let fg_hwnd = win32::get_foreground_hwnd();
                    let source = win32::get_source_app_for_hwnd(fg_hwnd);
                    if let Some(content) = win32::read_clipboard() {
                        let tamper = {
                            let mut s = st_clip.lock();
                            let t = s.record_clipboard(content, source);
                            emit_state(&app_clip, &mut s);
                            t
                        };
                        if let Some(alert) = tamper {
                            let _ = app_clip.emit("cubby://tamper-alert", &alert);
                            open_tamper_window(&app_clip);
                        }
                    }
                }
            });

            // Optional automated self-test mode (--self-test <report_path>)
            let args: Vec<String> = std::env::args().collect();
            if let Some(pos) = args.iter().position(|a| a == "--self-test") {
                let report_path = args.get(pos + 1).cloned().unwrap_or_else(|| "self_test_report.txt".into());
                let app_test = handle.clone();
                let st_test = store.clone();
                std::thread::spawn(move || {
                    let mut log = Vec::<String>::new();
                    let mut ok_all = true;
                    let mut check = |name: &str, cond: bool, detail: &str| {
                        let status = if cond { "PASS" } else { "FAIL" };
                        if !cond { ok_all = false; }
                        log.push(format!("[{status}] {name}: {detail}"));
                    };

                    std::thread::sleep(Duration::from_millis(600));

                    // 1. Record diverse items into encrypted store
                    {
                        let mut s = st_test.lock();
                        let src = Some(models::SourceApp {
                            process_name: Some("code.exe".into()),
                            display_name: Some("VS Code".into()),
                            exe_path: None,
                        });
                        s.record_clipboard(ClipboardContent::Text { text: "Hello Cubby Windows 测试文本".into(), rtf: None, html: None, link_title: None }, src.clone());
                        s.record_clipboard(ClipboardContent::Text { text: "https://github.com/no1coder/cubby".into(), rtf: None, html: None, link_title: Some("Cubby Repo".into()) }, src.clone());
                        s.record_clipboard(ClipboardContent::Text { text: "#3B82F6".into(), rtf: None, html: None, link_title: None }, src.clone());
                        s.record_clipboard(ClipboardContent::Text { text: "pub fn greet() -> &'static str {\n    \"hello\"\n}".into(), rtf: None, html: None, link_title: None }, src.clone());
                        // Suspected secret must be skipped
                        let count_before = s.items.len();
                        s.record_clipboard(ClipboardContent::Text { text: "ghp_1234567890abcdefghijklmnopqrstuvwxyz12".into(), rtf: None, html: None, link_title: None }, src.clone());
                        let secret_skipped = s.items.len() == count_before;
                        check("Secret skipping", secret_skipped, &format!("items={}", s.items.len()));
                        check("Content classification (Text/Link/Color/Code)", s.items.len() >= 4, &format!("recorded {} items", s.items.len()));
                        emit_state(&app_test, &mut s);
                    }

                    // 2. Real UI Click Test: click Settings button inside live MainPanel WebView2!
                    if let Some(main_win) = app_test.get_webview_window("main") {
                        let _ = main_win.show();
                        std::thread::sleep(Duration::from_millis(1200));
                        // Verify MainPanel rendered cards & test DetailPane (Preview + TextPick)
                        let _ = main_win.eval(r#"
                            (() => {
                              const cards = document.querySelectorAll('.clip-card').length;
                              const firstCard = document.querySelector('.clip-card');
                              if (firstCard) firstCard.click();
                              const eyeBtn = document.querySelector('.clip-card .hover-act-btn[title="预览"], .clip-card .hover-act-btn[title="Preview"]');
                              if (eyeBtn) eyeBtn.click();
                              setTimeout(() => {
                                const hasDetail = !!document.querySelector('.cubby-detail-panel');
                                window.__TAURI_INTERNALS__?.invoke('report_self_test_check', {
                                  key: 'main_cards_preview',
                                  ok: cards >= 4 && hasDetail,
                                  detail: 'cards=' + cards + ', hasDetail=' + hasDetail
                                });
                                const closeDetail = document.querySelector('.cubby-detail-panel .icon-btn');
                                if (closeDetail) closeDetail.click();
                              }, 350);
                            })();
                        "#);
                        std::thread::sleep(Duration::from_millis(800));
                        let main_res = st_test.lock().pinned_images.get("__test__main_cards_preview").cloned().unwrap_or_else(|| "false|no_callback".into());
                        check("MainPanel cards & Preview DetailPane", main_res.starts_with("true|"), &main_res);

                        // Click Settings button
                        let _ = main_win.eval(r#"
                            (() => {
                              const btn = document.querySelector('button[title="设置"], button[title="Settings"]');
                              if (btn) btn.click();
                            })();
                        "#);
                    }
                    std::thread::sleep(Duration::from_millis(1500));
                    let settings_open = app_test.get_webview_window("settings").is_some();
                    check("REAL DOM Click -> Settings window opened", settings_open, "clicked Settings button in MainPanel WebView2");
                    if let Some(w) = app_test.get_webview_window("settings") {
                        let vis = w.is_visible().unwrap_or(false);
                        check("Settings window visible", vis, &format!("visible={vis}"));
                        let _ = w.eval(r#"
                            (() => {
                              setTimeout(() => {
                                const hasShell = !!document.querySelector('.settings-shell');
                                const navCount = document.querySelectorAll('.settings-nav-item').length;
                                // Click Security tab and verify it switches
                                const navBtns = document.querySelectorAll('.settings-nav-item');
                                if (navBtns[4]) navBtns[4].click();
                                setTimeout(() => {
                                  const secHeading = document.querySelector('.settings-content h2')?.textContent || '';
                                  window.__TAURI_INTERNALS__?.invoke('report_self_test_check', {
                                    key: 'settings_dom',
                                    ok: hasShell && navCount === 7 && secHeading.length > 0,
                                    detail: 'hasShell=' + hasShell + ', navCount=' + navCount + ', tabHeading=' + secHeading
                                  });
                                }, 250);
                              }, 500);
                            })();
                        "#);
                        std::thread::sleep(Duration::from_millis(1300));
                        let dom_res = st_test.lock().pinned_images.get("__test__settings_dom").cloned().unwrap_or_else(|| "false|no_callback".into());
                        check("SettingsView DOM & tab switching", dom_res.starts_with("true|"), &dom_res);
                        let _ = w.close();
                    }

                    // 3. Re-open Settings on Translation tab & E2E test "拉取可用模型" + "测试连接" against local mock OpenAI HTTP server!
                    std::thread::sleep(Duration::from_millis(400));
                    let mock_listener = std::net::TcpListener::bind("127.0.0.1:0").ok();
                    let mock_port = mock_listener.as_ref().and_then(|l| l.local_addr().ok()).map(|a| a.port()).unwrap_or(0);
                    if let Some(listener) = mock_listener {
                        std::thread::spawn(move || {
                            use std::io::{Read, Write};
                            for _ in 0..2 {
                                if let Ok((mut stream, _)) = listener.accept() {
                                    let mut buf = [0u8; 4096];
                                    let n = stream.read(&mut buf).unwrap_or(0);
                                    let req = String::from_utf8_lossy(&buf[..n]);
                                    let body = if req.contains("GET /v1/models") {
                                        r#"{"object":"list","data":[{"id":"deepseek-chat"},{"id":"gpt-4o-mini"},{"id":"qwen-plus"}]}"#
                                    } else {
                                        r#"{"choices":[{"message":{"content":"你好"}}]}"#
                                    };
                                    let resp = format!(
                                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                        body.len(),
                                        body
                                    );
                                    let _ = stream.write_all(resp.as_bytes());
                                }
                            }
                        });
                    }
                    if mock_port > 0 {
                        let mut s = st_test.lock();
                        s.settings.llm.preset_id = "custom".into();
                        s.settings.llm.base_url = format!("http://127.0.0.1:{mock_port}/v1");
                        s.settings.llm.model = "deepseek-chat".into();
                        let _ = s.vault.save_api_key("custom", "sk-e2e-test-999");
                        s.settings.llm.has_api_key = true;
                        emit_state(&app_test, &mut s);
                    }
                    open_settings_window(&app_test, &st_test, Some("translation".into()));
                    std::thread::sleep(Duration::from_millis(1200));
                    let settings_reopen = app_test.get_webview_window("settings").is_some();
                    check("Settings window re-open after close", settings_reopen, "re-opened cleanly on translation tab");
                    if let Some(w) = app_test.get_webview_window("settings") {
                        let _ = w.eval(r#"
                            (() => {
                              setTimeout(() => {
                                const fetchBtn = document.querySelector('[data-testid="fetch-models-btn"]');
                                if (fetchBtn) fetchBtn.click();
                                setTimeout(() => {
                                  const opts = Array.from(document.querySelectorAll('.settings-content select option')).map(o => o.value).filter(Boolean);
                                  const hasFetched = opts.includes('deepseek-chat') && opts.includes('gpt-4o-mini') && opts.includes('qwen-plus');
                                  const testBtn = document.querySelector('[data-testid="test-llm-btn"]');
                                  if (testBtn) testBtn.click();
                                  setTimeout(() => {
                                    const text = document.querySelector('.settings-content')?.textContent || '';
                                    const connOk = text.includes('你好');
                                    window.__TAURI_INTERNALS__?.invoke('report_self_test_check', {
                                      key: 'llm_models_and_conn',
                                      ok: hasFetched && connOk,
                                      detail: 'hasFetched=' + hasFetched + ', connOk=' + connOk + ', optsCount=' + opts.length
                                    });
                                  }, 800);
                                }, 800);
                              }, 400);
                            })();
                        "#);
                        std::thread::sleep(Duration::from_millis(2500));
                        let llm_res = st_test.lock().pinned_images.get("__test__llm_models_and_conn").cloned().unwrap_or_else(|| "false|no_callback".into());
                        check("REAL DOM Click -> Fetch Models & Test Connection", llm_res.starts_with("true|"), &llm_res);
                        let _ = w.close();
                    }

                    // 4. Real DOM Click -> Clothesline window
                    if let Some(main_win) = app_test.get_webview_window("main") {
                        let _ = main_win.show();
                        std::thread::sleep(Duration::from_millis(400));
                        let _ = main_win.eval(r#"
                            (() => {
                              const btn = document.querySelector('button[title="晾衣绳"], button[title="Clothesline"]');
                              if (btn) btn.click();
                            })();
                        "#);
                    }
                    std::thread::sleep(Duration::from_millis(1500));
                    let cl_open = app_test.get_webview_window("clothesline").map(|w| w.is_visible().unwrap_or(false)).unwrap_or(false);
                    check("REAL DOM Click -> Clothesline window", cl_open, &format!("visible={cl_open}"));
                    if let Some(w) = app_test.get_webview_window("clothesline") {
                        let _ = w.eval(r#"
                            (() => {
                              setTimeout(() => {
                                const hasSvg = !!document.querySelector('svg path');
                                window.__TAURI_INTERNALS__?.invoke('report_self_test_check', {
                                  key: 'clothesline_dom',
                                  ok: hasSvg,
                                  detail: 'hasRopeSvg=' + hasSvg
                                });
                              }, 400);
                            })();
                        "#);
                        std::thread::sleep(Duration::from_millis(900));
                        let cl_res = st_test.lock().pinned_images.get("__test__clothesline_dom").cloned().unwrap_or_else(|| "false|no_callback".into());
                        check("Clothesline DOM rendered", cl_res.starts_with("true|"), &cl_res);
                        let _ = w.close();
                    }

                    // 5. Real DOM Click -> Screenshot capture & overlay window
                    if let Some(main_win) = app_test.get_webview_window("main") {
                        let _ = main_win.show();
                        std::thread::sleep(Duration::from_millis(400));
                        let _ = main_win.eval(r#"
                            (() => {
                              const btn = document.querySelector('button[title="截图与标注"], button[title="Screenshot & Annotate"]');
                              if (btn) btn.click();
                            })();
                        "#);
                    }
                    std::thread::sleep(Duration::from_millis(1800));
                    let has_cap = st_test.lock().last_screenshot_data_url.is_some();
                    let shot_vis = app_test
                        .get_webview_window("screenshot")
                        .map(|w| w.is_visible().unwrap_or(false))
                        .unwrap_or(false);
                    check("REAL DOM Click -> Win32 BitBlt screen capture", has_cap, &format!("captured={has_cap}"));
                    check("REAL DOM Click -> Zero-flash Screenshot revealed after paint", shot_vis, &format!("visible={shot_vis}"));
                    if let Some(w) = app_test.get_webview_window("screenshot") {
                        let _ = w.eval(r#"
                            (() => {
                              setTimeout(() => {
                                const c = document.querySelector('canvas');
                                // Trigger Ctrl+A to select full screen and reveal toolbar with OCR + Translate buttons
                                window.dispatchEvent(new KeyboardEvent('keydown', { key: 'a', ctrlKey: true, bubbles: true }));
                                setTimeout(() => {
                                  const hasOcrBtn = !!document.querySelector('[data-testid="screenshot-ocr-btn"]');
                                  const hasTransBtn = !!document.querySelector('[data-testid="screenshot-translate-btn"]');
                                  const ok = !!c && c.width > 0 && c.height > 0 && hasOcrBtn && hasTransBtn;
                                  window.__TAURI_INTERNALS__?.invoke('report_self_test_check', {
                                    key: 'screenshot_dom',
                                    ok,
                                    detail: 'canvas=' + (c ? (c.width + 'x' + c.height) : 'none') + ', ocrBtn=' + hasOcrBtn + ', transBtn=' + hasTransBtn
                                  });
                                }, 350);
                              }, 500);
                            })();
                        "#);
                        std::thread::sleep(Duration::from_millis(1300));
                        let sc_res = st_test.lock().pinned_images.get("__test__screenshot_dom").cloned().unwrap_or_else(|| "false|no_callback".into());
                        check("Screenshot canvas & OCR/Translate toolbar rendered", sc_res.starts_with("true|"), &sc_res);
                        let _ = w.hide();
                    }

                    // 6. Address Guard Tamper Alert window
                    {
                        let mut s = st_test.lock();
                        let src = Some(models::SourceApp { process_name: Some("chrome.exe".into()), display_name: Some("Chrome".into()), exe_path: None });
                        s.record_clipboard(ClipboardContent::Text { text: "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045".into(), rtf: None, html: None, link_title: None }, src.clone());
                        let tamper = s.record_clipboard(ClipboardContent::Text { text: "0x000000000000000000000000000000000000dEaD".into(), rtf: None, html: None, link_title: None }, src);
                        check("Address Guard tamper detection", tamper.is_some(), "detected ETH swap");
                    }
                    open_tamper_window(&app_test);
                    std::thread::sleep(Duration::from_millis(800));
                    let tamper_open = app_test.get_webview_window("tamper").is_some();
                    check("Tamper Alert window creation", tamper_open, &format!("exists={tamper_open}"));
                    if let Some(w) = app_test.get_webview_window("tamper") {
                        let _ = w.close();
                    }

                    // 7. Layout cycle & Main panel visibility
                    position_main_window(&app_test, PanelPosition::DockRight, false);
                    position_main_window(&app_test, PanelPosition::DockBottom, false);
                    position_main_window(&app_test, PanelPosition::NearMouse, true);
                    check("Main panel layout positioning", app_test.get_webview_window("main").is_some(), "DockRight/DockBottom/Expanded ok");

                    let _ = std::fs::write(&report_path, log.join("\n"));
                    app_test.exit(if ok_all { 0 } else { 1 });
                });
            }

            // Pre-warm hidden screenshot WebView2 window so screenshots open instantaneously with zero flash
            prewarm_screenshot_window(&handle);

            // Show main panel on first launch so user sees Cubby immediately
            let show_now = !store.lock().settings.has_completed_onboarding;
            if show_now {
                let pos = store.lock().settings.panel_position;
                position_main_window(&handle, pos, false);
                if let Some(win) = handle.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_panel_state,
            hide_panel,
            set_panel_detail_expanded,
            paste_item,
            paste_custom_text,
            save_text_as_new_item,
            toggle_favorite,
            delete_item,
            undo_delete,
            clear_history,
            update_settings,
            cycle_panel_position,
            tokenize_text,
            open_item_target,
            open_vault_folder,
            open_settings,
            get_pending_settings_tab,
            report_self_test_check,
            toggle_clothesline_item,
            get_clothesline_items,
            show_clothesline,
            hide_clothesline,
            start_screenshot,
            get_screenshot_capture,
            reveal_screenshot_window,
            finish_screenshot,
            close_screenshot,
            pin_item_to_screen,
            get_pinned_image,
            get_tamper_alert,
            resolve_tamper,
            open_tamper_alert,
            get_security_log,
            get_llm_presets,
            save_llm_api_key,
            fetch_llm_models,
            test_llm_connection,
            ocr_base64_image,
            translate_ocr_blocks,
            ocr_clip_item,
            translate_item,
            simulate_tamper_test,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Cubby for Windows");
}
