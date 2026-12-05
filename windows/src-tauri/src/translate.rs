use crate::models::LlmConfig;
use crate::ocr::OcrBlock;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslatedOcrBlock {
    pub id: usize,
    pub original: String,
    pub translated: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub line_height: f32,
    pub bg_color: String,
    pub fg_color: String,
    pub is_solid_bg: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmPresetInfo {
    pub id: String,
    pub name_zh: String,
    pub name_en: String,
    pub default_base_url: String,
    pub suggested_model: String,
    pub is_local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmConnectionTestResult {
    pub translation: String,
    pub duration_ms: u64,
}

pub fn all_presets() -> Vec<LlmPresetInfo> {
    vec![
        LlmPresetInfo {
            id: "deepseek".into(),
            name_zh: "DeepSeek".into(),
            name_en: "DeepSeek".into(),
            default_base_url: "https://api.deepseek.com".into(),
            suggested_model: "deepseek-chat".into(),
            is_local: false,
        },
        LlmPresetInfo {
            id: "qwen".into(),
            name_zh: "通义千问（阿里云百炼）".into(),
            name_en: "Qwen (Alibaba Cloud)".into(),
            default_base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1".into(),
            suggested_model: "qwen-plus".into(),
            is_local: false,
        },
        LlmPresetInfo {
            id: "kimi".into(),
            name_zh: "Kimi（月之暗面）".into(),
            name_en: "Kimi".into(),
            default_base_url: "https://api.moonshot.cn/v1".into(),
            suggested_model: "moonshot-v1-8k".into(),
            is_local: false,
        },
        LlmPresetInfo {
            id: "glm".into(),
            name_zh: "智谱 GLM".into(),
            name_en: "Zhipu GLM".into(),
            default_base_url: "https://open.bigmodel.cn/api/paas/v4".into(),
            suggested_model: "glm-4-flash".into(),
            is_local: false,
        },
        LlmPresetInfo {
            id: "openai".into(),
            name_zh: "OpenAI".into(),
            name_en: "OpenAI".into(),
            default_base_url: "https://api.openai.com/v1".into(),
            suggested_model: "gpt-4o-mini".into(),
            is_local: false,
        },
        LlmPresetInfo {
            id: "openrouter".into(),
            name_zh: "OpenRouter".into(),
            name_en: "OpenRouter".into(),
            default_base_url: "https://openrouter.ai/api/v1".into(),
            suggested_model: "openai/gpt-4o-mini".into(),
            is_local: false,
        },
        LlmPresetInfo {
            id: "ollama".into(),
            name_zh: "Ollama（本机）".into(),
            name_en: "Ollama (Local)".into(),
            default_base_url: "http://localhost:11434/v1".into(),
            suggested_model: "qwen2.5:7b".into(),
            is_local: true,
        },
        LlmPresetInfo {
            id: "custom".into(),
            name_zh: "自定义".into(),
            name_en: "Custom".into(),
            default_base_url: "".into(),
            suggested_model: "".into(),
            is_local: false,
        },
    ]
}

fn is_local_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://localhost")
        || lower.starts_with("http://127.0.0.1")
        || lower.starts_with("http://[::1]")
}

fn normalize_base_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("请先填写 API Base URL".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("https://") && !is_local_url(trimmed) {
        return Err("远程服务必须使用 HTTPS（仅 localhost / 127.0.0.1 允许 HTTP）".to_string());
    }
    let base = trimmed
        .strip_suffix("/chat/completions")
        .or_else(|| trimmed.strip_suffix("/models"))
        .unwrap_or(trimmed)
        .trim_end_matches('/');
    Ok(base.to_string())
}

fn chat_endpoint(url: &str) -> Result<String, String> {
    let base = normalize_base_url(url)?;
    Ok(format!("{base}/chat/completions"))
}

fn models_endpoint(url: &str) -> Result<String, String> {
    let base = normalize_base_url(url)?;
    Ok(format!("{base}/models"))
}

fn parse_model_ids(json: &serde_json::Value) -> Result<Vec<String>, String> {
    let mut set = BTreeSet::new();

    if let Some(arr) = json.get("data").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                let cleaned = id.trim();
                if !cleaned.is_empty() && cleaned.len() <= 200 && !cleaned.chars().any(|c| c.is_control()) {
                    set.insert(cleaned.to_string());
                }
            }
        }
    } else if let Some(arr) = json.get("models").and_then(|v| v.as_array()) {
        for item in arr {
            let name = item
                .get("id")
                .or_else(|| item.get("name"))
                .and_then(|v| v.as_str());
            if let Some(id) = name {
                let cleaned = id.trim();
                if !cleaned.is_empty() && cleaned.len() <= 200 && !cleaned.chars().any(|c| c.is_control()) {
                    set.insert(cleaned.to_string());
                }
            }
        }
    } else {
        return Err("服务端返回格式不包含模型列表（缺少 data 或 models 字段）".to_string());
    }

    Ok(set.into_iter().take(1000).collect())
}

/// Port of CubbyCore LLMServiceProbe.models:
/// Calls `GET {baseURL}/models` with Bearer API key, validates, deduplicates & sorts model IDs.
pub async fn fetch_models(
    base_url: &str,
    preset_id: &str,
    api_key: Option<String>,
) -> Result<Vec<String>, String> {
    let endpoint = models_endpoint(base_url)?;
    let is_local = preset_id == "ollama" || is_local_url(base_url);
    let key = api_key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());

    if !is_local && key.is_none() {
        return Err("请先输入并保存 API Key".to_string());
    }

    let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(20));
    if is_local_url(base_url) {
        builder = builder.no_proxy();
    }
    let client = builder.build().map_err(|e| e.to_string())?;

    let mut req = client
        .get(&endpoint)
        .header("Accept", "application/json");

    if let Some(k) = key {
        req = req.bearer_auth(k);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("无法连接到服务商（{endpoint}）：{e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(format!("API Key 无效或无权限（HTTP {status}）"));
        }
        if status.as_u16() == 404 {
            return Err(format!(
                "接口 {endpoint} 返回 404（请检查 Base URL 是否包含 /v1，或手动输入模型名）"
            ));
        }
        return Err(format!(
            "拉取模型失败（HTTP {status}）：{}",
            body.chars().take(200).collect::<String>()
        ));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析模型列表 JSON 失败：{e}"))?;

    let models = parse_model_ids(&json)?;
    if models.is_empty() {
        return Err("连接成功，但接口返回的可用模型列表为空".to_string());
    }
    Ok(models)
}

pub async fn translate_text(
    text: &str,
    target_lang: &str,
    config: &LlmConfig,
    api_key: Option<String>,
) -> Result<String, String> {
    let endpoint = chat_endpoint(&config.base_url)?;
    let model = config.model.trim();
    if model.is_empty() {
        return Err("请先在「设置 › AI 翻译」中选择或输入模型名称".to_string());
    }
    let is_local = config.preset_id == "ollama" || is_local_url(&config.base_url);
    if !is_local && api_key.as_deref().unwrap_or("").trim().is_empty() {
        return Err("请先在「设置 › AI 翻译」中配置 API Key".to_string());
    }

    let lang_name = match target_lang {
        "zh-Hans" => "Simplified Chinese",
        "zh-Hant" => "Traditional Chinese",
        "en" => "English",
        "ja" => "Japanese",
        "ko" => "Korean",
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        other => other,
    };

    let system_prompt = format!(
        "You are a precise translator. Translate the user's clipboard text naturally into {lang_name}. \
         Preserve paragraph breaks, markdown structure, code blocks, inline code, URLs, and technical identifiers. \
         Output ONLY the translated text with no extra commentary."
    );

    let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(30));
    if is_local_url(&config.base_url) {
        builder = builder.no_proxy();
    }
    let client = builder.build().map_err(|e| e.to_string())?;

    let mut req = client.post(&endpoint).json(&serde_json::json!({
        "model": model,
        "temperature": 0.2,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": text }
        ]
    }));

    if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
        req = req.bearer_auth(key.trim());
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("网络请求失败：{e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!(
            "LLM 接口报错（HTTP {status}）：{}",
            body.chars().take(240).collect::<String>()
        ));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应 JSON 失败：{e}"))?;

    json["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "服务端响应格式异常（缺少 choices[0].message.content）".to_string())
}

pub async fn test_connection(
    config: &LlmConfig,
    api_key: Option<String>,
) -> Result<LlmConnectionTestResult, String> {
    let started = Instant::now();
    let translation = translate_text("Hello", &config.target_language, config, api_key).await?;
    Ok(LlmConnectionTestResult {
        translation,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

fn should_translate_block(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Must contain at least one letter or CJK char (skip pure numbers/timestamps/symbols)
    if !trimmed.chars().any(|c| c.is_alphabetic()) {
        return false;
    }
    // Skip standalone URLs or emails
    let lower = trimmed.to_ascii_lowercase();
    if (lower.starts_with("http://") || lower.starts_with("https://")) && !trimmed.contains(' ') {
        return false;
    }
    true
}

/// Translates multiple OCR text blocks in a single fast LLM request.
/// Only sends non-secret recognized text; never uploads image pixels.
pub async fn translate_ocr_blocks(
    blocks: &[OcrBlock],
    target_lang: &str,
    config: &LlmConfig,
    api_key: Option<String>,
) -> Result<Vec<TranslatedOcrBlock>, String> {
    let endpoint = chat_endpoint(&config.base_url)?;
    let model = config.model.trim();
    if model.is_empty() {
        return Err("请先在「设置 › AI 翻译」中选择或输入模型名称".to_string());
    }
    let is_local = config.preset_id == "ollama" || is_local_url(&config.base_url);
    if !is_local && api_key.as_deref().unwrap_or("").trim().is_empty() {
        return Err("请先在「设置 › AI 翻译」中配置 API Key".to_string());
    }

    let candidates: Vec<&OcrBlock> = blocks
        .iter()
        .filter(|b| !b.skipped_secret && should_translate_block(&b.text))
        .collect();

    if candidates.is_empty() {
        return Err("未在选区中发现可翻译的文字".to_string());
    }

    let lang_name = match target_lang {
        "zh-Hans" => "Simplified Chinese (简体中文)",
        "zh-Hant" => "Traditional Chinese (繁體中文)",
        "en" => "English",
        "ja" => "Japanese",
        "ko" => "Korean",
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        other => other,
    };

    let input_items: Vec<serde_json::Value> = candidates
        .iter()
        .map(|b| serde_json::json!({ "id": b.id, "text": b.text }))
        .collect();
    let user_payload = serde_json::to_string(&input_items).unwrap_or_default();

    let system_prompt = format!(
        "You are an expert UI & screenshot translator. Translate each OCR text item in the input JSON array into {lang_name}. \
         Keep translations concise so they fit cleanly in the original UI layout. \
         If an item is already in {lang_name}, keep it unchanged. \
         Return ONLY a valid JSON object in this exact format with no markdown code fences: \
         {{\"translations\":[{{\"id\":0,\"translated\":\"...\"}}]}}"
    );

    let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(45));
    if is_local_url(&config.base_url) {
        builder = builder.no_proxy();
    }
    let client = builder.build().map_err(|e| e.to_string())?;

    let mut req = client.post(&endpoint).json(&serde_json::json!({
        "model": model,
        "temperature": 0.15,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_payload }
        ]
    }));

    if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
        req = req.bearer_auth(key.trim());
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("网络请求失败：{e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(format!("API Key 无效或无权限（HTTP {status}）"));
        }
        return Err(format!(
            "LLM 翻译接口报错（HTTP {status}）：{}",
            body.chars().take(200).collect::<String>()
        ));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应 JSON 失败：{e}"))?;

    let content = json["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| "服务端响应格式异常".to_string())?;

    let map = parse_batch_translations(content)?;

    let mut result = Vec::with_capacity(candidates.len());
    for b in candidates {
        let translated = map
            .get(&b.id)
            .cloned()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| b.text.clone());
        result.push(TranslatedOcrBlock {
            id: b.id,
            original: b.text.clone(),
            translated,
            x: b.x,
            y: b.y,
            width: b.width,
            height: b.height,
            line_height: b.line_height,
            bg_color: b.bg_color.clone(),
            fg_color: b.fg_color.clone(),
            is_solid_bg: b.is_solid_bg,
        });
    }
    Ok(result)
}

fn parse_batch_translations(raw: &str) -> Result<HashMap<usize, String>, String> {
    let trimmed = raw.trim();
    // Strip optional ```json ... ``` fences
    let cleaned = if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            &trimmed[start..=end]
        } else {
            trimmed
        }
    } else if let Some(start) = trimmed.find('[') {
        if let Some(end) = trimmed.rfind(']') {
            &trimmed[start..=end]
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let val: serde_json::Value = serde_json::from_str(cleaned)
        .map_err(|e| format!("无法解析模型返回的翻译 JSON：{e}"))?;

    let arr = val
        .get("translations")
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array())
        .ok_or_else(|| "模型返回的 JSON 缺少 translations 数组".to_string())?;

    let mut out = HashMap::new();
    for item in arr {
        if let (Some(id), Some(tr)) = (
            item.get("id").and_then(|v| v.as_u64()),
            item.get("translated")
                .or_else(|| item.get("text"))
                .and_then(|v| v.as_str()),
        ) {
            out.insert(id as usize, tr.trim().to_string());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_models_endpoint_normalization() {
        assert_eq!(
            models_endpoint("https://api.deepseek.com").unwrap(),
            "https://api.deepseek.com/models"
        );
        assert_eq!(
            models_endpoint("https://api.openai.com/v1/").unwrap(),
            "https://api.openai.com/v1/models"
        );
        assert_eq!(
            models_endpoint("https://api.openai.com/v1/chat/completions").unwrap(),
            "https://api.openai.com/v1/models"
        );
        assert_eq!(
            models_endpoint("http://localhost:11434/v1").unwrap(),
            "http://localhost:11434/v1/models"
        );
        assert!(models_endpoint("http://example.com/v1").is_err());
    }

    #[test]
    fn test_parse_model_ids_openai_and_dedup() {
        let json = serde_json::json!({
            "object": "list",
            "data": [
                { "id": "gpt-4o" },
                { "id": "deepseek-chat" },
                { "id": "gpt-4o" },
                { "id": "  " }
            ]
        });
        let ids = parse_model_ids(&json).unwrap();
        assert_eq!(ids, vec!["deepseek-chat", "gpt-4o"]);
    }

    #[test]
    fn test_parse_batch_translations_json() {
        let raw = "```json\n{\"translations\":[{\"id\":0,\"translated\":\"你好世界\"},{\"id\":1,\"translated\":\"保存设置\"}]}\n```";
        let map = parse_batch_translations(raw).unwrap();
        assert_eq!(map.get(&0).map(String::as_str), Some("你好世界"));
        assert_eq!(map.get(&1).map(String::as_str), Some("保存设置"));
    }

    #[tokio::test]
    async fn test_fetch_models_live_http_loopback() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let n = socket.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.contains("GET /v1/models HTTP/1.1"));
            assert!(req.contains("authorization: Bearer sk-test-12345") || req.contains("Authorization: Bearer sk-test-12345"));

            let body = r#"{"object":"list","data":[{"id":"qwen-turbo"},{"id":"deepseek-chat"},{"id":"gpt-4o-mini"}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket.write_all(resp.as_bytes()).await.unwrap();
        });

        let url = format!("http://{}/v1", addr);
        let models = fetch_models(&url, "custom", Some("sk-test-12345".into()))
            .await
            .unwrap();
        server.await.unwrap();

        assert_eq!(models, vec!["deepseek-chat", "gpt-4o-mini", "qwen-turbo"]);
    }
}
