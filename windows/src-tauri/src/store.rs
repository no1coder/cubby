use crate::classifier::{classify_text, contains_secret, hash_bytes, hash_text};
use crate::models::{
    AppSettings, ClipItem, ClipItemView, ClipKind, ImageRef, PanelStatePayload, SecurityLogEntry,
    SensitiveInfo, SourceApp, TamperAlert,
};
use crate::security::{abbreviate_sensitive, AddressGuardState, GuardOutcome};
use crate::vault::Vault;
use crate::win32::{self, ClipboardContent};
use base64::Engine;
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use uuid::Uuid;

pub struct CubbyStore {
    pub vault: Vault,
    pub items: Vec<ClipItem>,
    pub settings: AppSettings,
    pub security_log: Vec<SecurityLogEntry>,
    pub address_guard: AddressGuardState,
    pub active_tamper: Option<TamperAlert>,
    pub last_deleted: Option<(usize, ClipItem)>,
    pub last_target_hwnd: isize,
    pub last_target_app: Option<String>,
    pub ignored_seq: Option<u32>,
    pub last_screenshot_data_url: Option<String>,
    pub last_screenshot_rect: (i32, i32, u32, u32),
    pub last_screenshot_windows: Vec<win32::DetectedWindow>,
    pub pinned_images: HashMap<String, String>,
    pub pending_settings_tab: Option<String>,
    image_cache: HashMap<String, String>,
}

impl CubbyStore {
    pub fn open() -> Result<Self, String> {
        let vault = Vault::open()?;
        let mut settings = load_settings(&vault);
        settings.launch_at_login = win32::is_launch_at_login_enabled();
        settings.llm.has_api_key = vault.load_api_key(&settings.llm.preset_id).is_some();

        let items = load_history(&vault);
        let security_log = load_security_log(&vault);

        Ok(Self {
            vault,
            items,
            settings,
            security_log,
            address_guard: AddressGuardState::default(),
            active_tamper: None,
            last_deleted: None,
            last_target_hwnd: 0,
            last_target_app: None,
            ignored_seq: None,
            last_screenshot_data_url: None,
            last_screenshot_rect: (0, 0, 0, 0),
            last_screenshot_windows: Vec::new(),
            pinned_images: HashMap::new(),
            pending_settings_tab: None,
            image_cache: HashMap::new(),
        })
    }

    pub fn save_history(&self) {
        if let Ok(json) = serde_json::to_vec(&self.items) {
            let _ = self.vault.write_encrypted_file(&self.vault.history_path(), &json);
        }
    }

    pub fn save_security_log(&self) {
        if let Ok(json) = serde_json::to_vec(&self.security_log) {
            let _ = self.vault.write_encrypted_file(&self.vault.security_log_path(), &json);
        }
    }

    pub fn save_settings(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.settings) {
            let _ = fs::write(self.vault.settings_path(), json);
        }
    }

    pub fn is_app_ignored(&self, source: &Option<SourceApp>) -> bool {
        let Some(src) = source else { return false };
        let Some(ref proc_name) = src.process_name else {
            return false;
        };
        let lower = proc_name.to_ascii_lowercase();
        if lower == "cubby.exe" {
            return true;
        }
        self.settings
            .ignored_apps
            .iter()
            .any(|app| app.trim().eq_ignore_ascii_case(&lower))
    }

    /// Record clipboard content captured from Windows clipboard monitor.
    /// Returns Some(TamperAlert) if Address Guard detected clipboard hijacking!
    pub fn record_clipboard(
        &mut self,
        content: ClipboardContent,
        source: Option<SourceApp>,
    ) -> Option<TamperAlert> {
        if self.settings.recording_paused {
            return None;
        }
        if self.is_app_ignored(&source) {
            return None;
        }

        let frontmost_proc = source.as_ref().and_then(|s| s.process_name.clone());
        let frontmost_display = source
            .as_ref()
            .and_then(|s| s.display_name.clone().or_else(|| s.process_name.clone()));

        match content {
            ClipboardContent::Text {
                text,
                rtf,
                html,
                link_title,
            } => {
                if text.trim().is_empty() {
                    return None;
                }
                if self.settings.ignore_secrets && contains_secret(&text) {
                    return None;
                }

                // Address Guard check
                let guard_outcome = self.address_guard.on_clipboard_changed(
                    Some(&text),
                    frontmost_proc.clone(),
                    &self.settings.guarded_kinds,
                    self.settings.address_guard_enabled,
                );

                let (sensitive_info, tamper_alert) = match guard_outcome {
                    GuardOutcome::None => (None, None),
                    GuardOutcome::Guarding(copy) => (
                        Some(SensitiveInfo {
                            kind: copy.value.kind,
                            normalized: copy.value.value,
                            tampered: false,
                            original_value: None,
                        }),
                        None,
                    ),
                    GuardOutcome::Tampered(mut alert) => {
                        alert.source_app = frontmost_display.clone();
                        let sinfo = SensitiveInfo {
                            kind: alert.kind,
                            normalized: alert.replacement_value.clone(),
                            tampered: true,
                            original_value: Some(alert.original_value.clone()),
                        };
                        (Some(sinfo), Some(alert))
                    }
                };

                let (kind, color_info, code_language, link_domain) = if sensitive_info.is_some() {
                    (ClipKind::Text, None, None, None)
                } else {
                    classify_text(&text)
                };

                let content_hash = hash_text(&text);
                let item = ClipItem {
                    id: Uuid::new_v4(),
                    kind,
                    text: Some(text),
                    image: None,
                    file_paths: Vec::new(),
                    source,
                    created_at: Utc::now(),
                    is_favorite: false,
                    content_hash,
                    rtf,
                    html,
                    code_language,
                    color_info,
                    link_title: if kind == ClipKind::Link { link_title } else { None },
                    link_domain,
                    sensitive: sensitive_info,
                    translations: HashMap::new(),
                };
                let item_id = self.insert_item(item);

                if let Some(mut alert) = tamper_alert {
                    alert.tampered_item_id = Some(item_id);
                    self.active_tamper = Some(alert.clone());
                    self.security_log.insert(
                        0,
                        SecurityLogEntry {
                            id: alert.id,
                            timestamp: alert.detected_at,
                            kind: alert.kind,
                            original_preview: abbreviate_sensitive(&alert.original_value),
                            replacement_preview: abbreviate_sensitive(&alert.replacement_value),
                            resolution: "pending".to_string(),
                            source_app: alert.source_app.clone(),
                        },
                    );
                    if self.security_log.len() > 100 {
                        self.security_log.truncate(100);
                    }
                    self.save_security_log();
                    return Some(alert);
                }
                None
            }
            ClipboardContent::Image {
                png_bytes,
                width,
                height,
            } => {
                // Non-text clears current address guard
                self.address_guard.on_clipboard_changed(
                    None,
                    frontmost_proc,
                    &self.settings.guarded_kinds,
                    self.settings.address_guard_enabled,
                );
                let content_hash = hash_bytes(&png_bytes);
                let blob_name = format!("img_{}", &content_hash[..24]);
                if self.vault.save_blob(&blob_name, &png_bytes).is_err() {
                    return None;
                }
                let data_url = format!(
                    "data:image/png;base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(&png_bytes)
                );
                self.image_cache.insert(blob_name.clone(), data_url);

                let item = ClipItem {
                    id: Uuid::new_v4(),
                    kind: ClipKind::Image,
                    text: None,
                    image: Some(ImageRef {
                        name: blob_name,
                        width,
                        height,
                    }),
                    file_paths: Vec::new(),
                    source,
                    created_at: Utc::now(),
                    is_favorite: false,
                    content_hash,
                    rtf: None,
                    html: None,
                    code_language: None,
                    color_info: None,
                    link_title: None,
                    link_domain: None,
                    sensitive: None,
                    translations: HashMap::new(),
                };
                self.insert_item(item);
                None
            }
            ClipboardContent::Files(paths) => {
                self.address_guard.on_clipboard_changed(
                    None,
                    frontmost_proc,
                    &self.settings.guarded_kinds,
                    self.settings.address_guard_enabled,
                );
                if paths.is_empty() {
                    return None;
                }
                let joined = paths.join("\n");
                let content_hash = hash_text(&format!("files:{joined}"));
                let item = ClipItem {
                    id: Uuid::new_v4(),
                    kind: ClipKind::File,
                    text: None,
                    image: None,
                    file_paths: paths,
                    source,
                    created_at: Utc::now(),
                    is_favorite: false,
                    content_hash,
                    rtf: None,
                    html: None,
                    code_language: None,
                    color_info: None,
                    link_title: None,
                    link_domain: None,
                    sensitive: None,
                    translations: HashMap::new(),
                };
                self.insert_item(item);
                None
            }
        }
    }

    pub fn insert_item(&mut self, mut item: ClipItem) -> Uuid {
        // Deduplicate unless tampered
        let is_tampered = item.sensitive.as_ref().map(|s| s.tampered).unwrap_or(false);
        if !is_tampered {
            if let Some(pos) = self
                .items
                .iter()
                .position(|existing| existing.content_hash == item.content_hash)
            {
                let old = self.items.remove(pos);
                item.id = old.id;
                item.is_favorite = old.is_favorite;
                if item.source.is_none() {
                    item.source = old.source;
                }
                if item.link_title.is_none() {
                    item.link_title = old.link_title;
                }
                if item.translations.is_empty() {
                    item.translations = old.translations;
                }
            }
        }
        let id = item.id;
        self.items.insert(0, item);
        self.trim_history();
        self.save_history();
        id
    }

    fn trim_history(&mut self) {
        let max_count = self.settings.max_history_count.clamp(50, 2000);
        let protected: HashSet<Uuid> = self.settings.clothesline_ids.iter().copied().collect();
        let mut non_protected_count = 0usize;
        let mut removed_blobs: Vec<String> = Vec::new();
        let mut keep = Vec::with_capacity(self.items.len());

        for item in self.items.drain(..) {
            if item.is_favorite || protected.contains(&item.id) {
                keep.push(item);
            } else {
                non_protected_count += 1;
                if non_protected_count <= max_count {
                    keep.push(item);
                } else if let Some(ref img) = item.image {
                    removed_blobs.push(img.name.clone());
                }
            }
        }
        self.items = keep;

        let active_blobs: HashSet<String> = self
            .items
            .iter()
            .filter_map(|i| i.image.as_ref().map(|im| im.name.clone()))
            .collect();
        for blob in removed_blobs {
            if !active_blobs.contains(&blob) {
                self.vault.delete_blob(&blob);
                self.image_cache.remove(&blob);
            }
        }
    }

    pub fn get_image_data_url(&mut self, blob_name: &str) -> Option<String> {
        if let Some(cached) = self.image_cache.get(blob_name) {
            return Some(cached.clone());
        }
        let bytes = self.vault.load_blob(blob_name).ok()?;
        let data_url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        );
        self.image_cache.insert(blob_name.to_string(), data_url.clone());
        Some(data_url)
    }

    pub fn build_panel_state(&mut self) -> PanelStatePayload {
        let clothesline_set: HashSet<Uuid> = self.settings.clothesline_ids.iter().copied().collect();
        let guarded_val = self
            .address_guard
            .guarded
            .as_ref()
            .map(|g| (g.value.kind, g.value.value.clone()));

        let mut views = Vec::with_capacity(self.items.len());
        let cloned_items = self.items.clone();
        for item in cloned_items {
            let files_exist = if item.kind == ClipKind::File {
                item.file_paths
                    .iter()
                    .map(|p| Path::new(p).exists())
                    .collect()
            } else {
                Vec::new()
            };
            let is_on_clothesline = clothesline_set.contains(&item.id);
            let is_currently_guarded = match (&item.sensitive, &guarded_val) {
                (Some(s), Some((gk, gv))) if !s.tampered => {
                    s.kind == *gk && s.normalized.eq_ignore_ascii_case(gv)
                }
                _ => false,
            };
            let image_data_url = item
                .image
                .as_ref()
                .and_then(|im| self.get_image_data_url(&im.name));

            views.push(ClipItemView {
                item,
                files_exist,
                is_on_clothesline,
                is_currently_guarded,
                image_data_url,
            });
        }

        PanelStatePayload {
            total_count: views.len(),
            items: views,
            settings: self.settings.clone(),
            target_app_name: self.last_target_app.clone(),
            active_tamper: self.active_tamper.clone(),
            can_undo_delete: self.last_deleted.is_some(),
            vault_path: self.vault.root_dir.to_string_lossy().to_string(),
        }
    }

    pub fn toggle_favorite(&mut self, id: Uuid) {
        if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
            item.is_favorite = !item.is_favorite;
            self.save_history();
        }
    }

    pub fn delete_item(&mut self, id: Uuid) {
        if let Some(pos) = self.items.iter().position(|i| i.id == id) {
            let removed = self.items.remove(pos);
            self.settings.clothesline_ids.retain(|cid| *cid != id);
            self.last_deleted = Some((pos, removed));
            self.save_history();
            self.save_settings();
        }
    }

    pub fn undo_delete(&mut self) -> bool {
        if let Some((pos, item)) = self.last_deleted.take() {
            let idx = pos.min(self.items.len());
            self.items.insert(idx, item);
            self.save_history();
            return true;
        }
        false
    }

    pub fn clear_history(&mut self, keep_favorites: bool) {
        let protected: HashSet<Uuid> = self.settings.clothesline_ids.iter().copied().collect();
        let mut kept = Vec::new();
        for item in self.items.drain(..) {
            if (keep_favorites && item.is_favorite) || protected.contains(&item.id) {
                kept.push(item);
            } else if let Some(ref im) = item.image {
                self.vault.delete_blob(&im.name);
                self.image_cache.remove(&im.name);
            }
        }
        self.items = kept;
        self.last_deleted = None;
        self.save_history();
    }

    pub fn toggle_clothesline(&mut self, id: Uuid) -> bool {
        if let Some(pos) = self.settings.clothesline_ids.iter().position(|cid| *cid == id) {
            self.settings.clothesline_ids.remove(pos);
            self.save_settings();
            return false;
        }
        // Only images can be hung on clothesline
        if self
            .items
            .iter()
            .any(|i| i.id == id && i.kind == ClipKind::Image)
        {
            self.settings.clothesline_ids.push(id);
            while self.settings.clothesline_ids.len() > 12 {
                self.settings.clothesline_ids.remove(0);
            }
            self.save_settings();
            return true;
        }
        false
    }

    pub fn get_clothesline_items(&mut self) -> Vec<ClipItemView> {
        let ids = self.settings.clothesline_ids.clone();
        let mut out = Vec::new();
        for id in ids {
            if let Some(item) = self.items.iter().find(|i| i.id == id).cloned() {
                let image_data_url = item
                    .image
                    .as_ref()
                    .and_then(|im| self.get_image_data_url(&im.name));
                out.push(ClipItemView {
                    item,
                    files_exist: Vec::new(),
                    is_on_clothesline: true,
                    is_currently_guarded: false,
                    image_data_url,
                });
            }
        }
        out
    }

    pub fn resolve_tamper(&mut self, restore: bool) -> Result<(), String> {
        let Some(alert) = self.active_tamper.take() else {
            return Ok(());
        };
        if restore {
            let seq = win32::write_text_to_clipboard(&alert.original_text, None, None)?;
            self.ignored_seq = Some(seq);
            self.address_guard.on_cubby_wrote(
                &alert.original_text,
                alert.source_app.clone(),
                &self.settings.guarded_kinds,
            );
            if let Some(entry) = self.security_log.iter_mut().find(|e| e.id == alert.id) {
                entry.resolution = "restored".to_string();
            }
        } else {
            // User confirmed "It was me": unmark tampered item
            if let Some(tid) = alert.tampered_item_id {
                if let Some(item) = self.items.iter_mut().find(|i| i.id == tid) {
                    if let Some(ref mut s) = item.sensitive {
                        s.tampered = false;
                        s.original_value = None;
                    }
                }
                self.save_history();
            }
            self.address_guard.accept_replacement(&alert);
            if let Some(entry) = self.security_log.iter_mut().find(|e| e.id == alert.id) {
                entry.resolution = "accepted".to_string();
            }
        }
        self.save_security_log();
        Ok(())
    }

    pub fn save_annotated_image(
        &mut self,
        base64_png: &str,
        replace_clothesline_id: Option<Uuid>,
        copy_to_clipboard: bool,
    ) -> Result<Uuid, String> {
        let stripped = base64_png
            .strip_prefix("data:image/png;base64,")
            .unwrap_or(base64_png);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(stripped)
            .map_err(|e| format!("Invalid PNG base64: {e}"))?;
        let img = image::load_from_memory(&bytes).map_err(|e| format!("Invalid PNG: {e}"))?;
        let width = img.width();
        let height = img.height();

        let content_hash = hash_bytes(&bytes);
        let blob_name = format!("img_{}", &content_hash[..24]);
        self.vault.save_blob(&blob_name, &bytes)?;
        let data_url = format!("data:image/png;base64,{stripped}");
        self.image_cache.insert(blob_name.clone(), data_url);

        let item = ClipItem {
            id: Uuid::new_v4(),
            kind: ClipKind::Image,
            text: None,
            image: Some(ImageRef {
                name: blob_name,
                width,
                height,
            }),
            file_paths: Vec::new(),
            source: Some(SourceApp {
                process_name: Some("cubby.exe".into()),
                display_name: Some("Cubby Screenshot".into()),
                exe_path: None,
            }),
            created_at: Utc::now(),
            is_favorite: false,
            content_hash,
            rtf: None,
            html: None,
            code_language: None,
            color_info: None,
            link_title: None,
            link_domain: None,
            sensitive: None,
            translations: HashMap::new(),
        };
        let new_id = self.insert_item(item);

        if let Some(old_id) = replace_clothesline_id {
            if let Some(pos) = self
                .settings
                .clothesline_ids
                .iter()
                .position(|cid| *cid == old_id)
            {
                self.settings.clothesline_ids[pos] = new_id;
                self.save_settings();
            }
        }

        if copy_to_clipboard {
            let seq = win32::write_image_to_clipboard(&bytes)?;
            self.ignored_seq = Some(seq);
        }

        Ok(new_id)
    }
}

fn load_settings(vault: &Vault) -> AppSettings {
    fs::read_to_string(vault.settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn load_history(vault: &Vault) -> Vec<ClipItem> {
    vault
        .read_encrypted_file(&vault.history_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn load_security_log(vault: &Vault) -> Vec<SecurityLogEntry> {
    vault
        .read_encrypted_file(&vault.security_log_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
