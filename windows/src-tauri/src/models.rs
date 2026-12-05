use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    Text,
    Link,
    Code,
    Color,
    Image,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceApp {
    pub process_name: Option<String>,
    pub display_name: Option<String>,
    pub exe_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageRef {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorInfo {
    pub hex: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
    pub rgb_string: String,
    pub is_dark: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SensitiveKind {
    Ethereum,
    Bitcoin,
    Tron,
    Solana,
    Litecoin,
    BankCard,
}

impl SensitiveKind {
    pub fn all() -> Vec<SensitiveKind> {
        vec![
            SensitiveKind::Ethereum,
            SensitiveKind::Bitcoin,
            SensitiveKind::Tron,
            SensitiveKind::Solana,
            SensitiveKind::Litecoin,
            SensitiveKind::BankCard,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SensitiveInfo {
    pub kind: SensitiveKind,
    pub normalized: String,
    pub tampered: bool,
    pub original_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: Uuid,
    pub kind: ClipKind,
    pub text: Option<String>,
    pub image: Option<ImageRef>,
    pub file_paths: Vec<String>,
    pub source: Option<SourceApp>,
    pub created_at: DateTime<Utc>,
    pub is_favorite: bool,
    pub content_hash: String,
    pub rtf: Option<String>,
    pub html: Option<String>,
    pub code_language: Option<String>,
    pub color_info: Option<ColorInfo>,
    pub link_title: Option<String>,
    pub link_domain: Option<String>,
    pub sensitive: Option<SensitiveInfo>,
    #[serde(default)]
    pub translations: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItemView {
    #[serde(flatten)]
    pub item: ClipItem,
    pub files_exist: Vec<bool>,
    pub is_on_clothesline: bool,
    pub is_currently_guarded: bool,
    pub image_data_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelPosition {
    NearMouse,
    NearTray,
    Center,
    DockRight,
    DockBottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppAppearance {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppLanguage {
    ZhHans,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeySettings {
    pub panel: String,
    pub image_grid: String,
    pub screenshot: String,
    pub clothesline: String,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            panel: "Ctrl+Shift+V".to_string(),
            image_grid: "Ctrl+Alt+V".to_string(),
            screenshot: "Alt+Shift+2".to_string(),
            clothesline: "Ctrl+Alt+T".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmConfig {
    pub preset_id: String,
    pub base_url: String,
    pub model: String,
    pub target_language: String,
    #[serde(default)]
    pub has_api_key: bool,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            preset_id: "deepseek".to_string(),
            base_url: "https://api.deepseek.com".to_string(),
            model: "deepseek-chat".to_string(),
            target_language: "zh-Hans".to_string(),
            has_api_key: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub appearance: AppAppearance,
    pub language: AppLanguage,
    pub panel_position: PanelPosition,
    pub floating_position: PanelPosition,
    pub max_history_count: usize,
    pub default_paste_plain: bool,
    pub ignore_secrets: bool,
    pub ignored_apps: Vec<String>,
    pub launch_at_login: bool,
    pub check_updates: bool,
    pub recording_paused: bool,
    pub address_guard_enabled: bool,
    pub guarded_kinds: Vec<SensitiveKind>,
    pub verify_before_paste: bool,
    pub clothesline_enabled: bool,
    pub clothesline_ids: Vec<Uuid>,
    pub hotkeys: HotkeySettings,
    pub llm: LlmConfig,
    pub has_completed_onboarding: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            appearance: AppAppearance::System,
            language: AppLanguage::ZhHans,
            panel_position: PanelPosition::NearMouse,
            floating_position: PanelPosition::NearMouse,
            max_history_count: 500,
            default_paste_plain: false,
            ignore_secrets: true,
            ignored_apps: vec![
                "1password.exe".to_string(),
                "keepass.exe".to_string(),
                "keepassxc.exe".to_string(),
                "bitwarden.exe".to_string(),
                "enpass.exe".to_string(),
            ],
            launch_at_login: false,
            check_updates: true,
            recording_paused: false,
            address_guard_enabled: true,
            guarded_kinds: SensitiveKind::all(),
            verify_before_paste: true,
            clothesline_enabled: true,
            clothesline_ids: Vec::new(),
            hotkeys: HotkeySettings::default(),
            llm: LlmConfig::default(),
            has_completed_onboarding: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TamperAlert {
    pub id: Uuid,
    pub kind: SensitiveKind,
    pub original_value: String,
    pub original_text: String,
    pub replacement_value: String,
    pub replacement_text: String,
    pub source_app: Option<String>,
    pub detected_at: DateTime<Utc>,
    pub elapsed_ms: i64,
    pub tampered_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityLogEntry {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub kind: SensitiveKind,
    pub original_preview: String,
    pub replacement_preview: String,
    pub resolution: String,
    pub source_app: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelStatePayload {
    pub items: Vec<ClipItemView>,
    pub total_count: usize,
    pub settings: AppSettings,
    pub target_app_name: Option<String>,
    pub active_tamper: Option<TamperAlert>,
    pub can_undo_delete: bool,
    pub vault_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextPickToken {
    pub index: usize,
    pub text: String,
    pub kind: String, // "word" | "entity" | "punctuation"
    pub line_breaks_before: usize,
    pub start: usize,
    pub end: usize,
}
