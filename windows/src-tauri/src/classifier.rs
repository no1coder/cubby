use crate::models::{ClipKind, ColorInfo, TextPickToken};
use once_cell::sync::Lazy;
use regex::Regex;
use sha2::{Digest, Sha256};

pub fn hash_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let out = hasher.finalize();
    out.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn hash_text(text: &str) -> String {
    hash_bytes(text.as_bytes())
}

pub fn classify_text(text: &str) -> (ClipKind, Option<ColorInfo>, Option<String>, Option<String>) {
    let trimmed = text.trim();
    if let Some(color) = parse_color(trimmed) {
        return (ClipKind::Color, Some(color), None, None);
    }
    if let Some(domain) = parse_link_domain(trimmed) {
        return (ClipKind::Link, None, None, Some(domain));
    }
    if let Some(lang) = detect_code_language(trimmed) {
        return (ClipKind::Code, None, Some(lang), None);
    }
    (ClipKind::Text, None, None, None)
}

pub fn parse_link_domain(s: &str) -> Option<String> {
    if s.is_empty() || s.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    let lower = s.to_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return None;
    };
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port.split('@').last()?.split(':').next()?;
    if host.is_empty() || (!host.contains('.') && host != "localhost") {
        return None;
    }
    Some(host.trim_start_matches("www.").to_string())
}

pub fn parse_color(s: &str) -> Option<ColorInfo> {
    if s.len() > 64 {
        return None;
    }
    if let Some(hex_body) = s.strip_prefix('#') {
        let chars: Vec<char> = hex_body.chars().collect();
        if !chars.iter().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let (r, g, b, a) = match chars.len() {
            3 => {
                let r = u8::from_str_radix(&format!("{0}{0}", chars[0]), 16).ok()?;
                let g = u8::from_str_radix(&format!("{0}{0}", chars[1]), 16).ok()?;
                let b = u8::from_str_radix(&format!("{0}{0}", chars[2]), 16).ok()?;
                (r, g, b, 1.0)
            }
            4 => {
                let r = u8::from_str_radix(&format!("{0}{0}", chars[0]), 16).ok()?;
                let g = u8::from_str_radix(&format!("{0}{0}", chars[1]), 16).ok()?;
                let b = u8::from_str_radix(&format!("{0}{0}", chars[2]), 16).ok()?;
                let a = u8::from_str_radix(&format!("{0}{0}", chars[3]), 16).ok()? as f32 / 255.0;
                (r, g, b, a)
            }
            6 => {
                let r = u8::from_str_radix(&hex_body[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex_body[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex_body[4..6], 16).ok()?;
                (r, g, b, 1.0)
            }
            8 => {
                let r = u8::from_str_radix(&hex_body[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex_body[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex_body[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex_body[6..8], 16).ok()? as f32 / 255.0;
                (r, g, b, a)
            }
            _ => return None,
        };
        return Some(build_color_info(r, g, b, a));
    }

    static RGB_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})(?:\s*,\s*([0-9.]+%?))?\s*\)$").unwrap()
    });
    if let Some(caps) = RGB_RE.captures(s) {
        let r: u16 = caps[1].parse().ok()?;
        let g: u16 = caps[2].parse().ok()?;
        let b: u16 = caps[3].parse().ok()?;
        if r > 255 || g > 255 || b > 255 {
            return None;
        }
        let a = if let Some(m) = caps.get(4) {
            let raw = m.as_str();
            if let Some(pct) = raw.strip_suffix('%') {
                (pct.parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0)
            } else {
                raw.parse::<f32>().ok()?.clamp(0.0, 1.0)
            }
        } else {
            1.0
        };
        return Some(build_color_info(r as u8, g as u8, b as u8, a));
    }

    None
}

fn build_color_info(r: u8, g: u8, b: u8, a: f32) -> ColorInfo {
    let hex = if a < 0.999 {
        format!("#{:02X}{:02X}{:02X}{:02X}", r, g, b, (a * 255.0).round() as u8)
    } else {
        format!("#{:02X}{:02X}{:02X}", r, g, b)
    };
    let rgb_string = if a < 0.999 {
        format!("rgba({}, {}, {}, {:.2})", r, g, b, a)
    } else {
        format!("rgb({}, {}, {})", r, g, b)
    };
    let luminance = 0.299 * (r as f32) + 0.587 * (g as f32) + 0.114 * (b as f32);
    ColorInfo {
        hex,
        r,
        g,
        b,
        a,
        rgb_string,
        is_dark: luminance < 150.0,
    }
}

pub fn detect_code_language(text: &str) -> Option<String> {
    if text.len() < 12 || text.len() > 200_000 {
        return None;
    }
    // JSON check
    if (text.starts_with('{') && text.ends_with('}')) || (text.starts_with('[') && text.ends_with(']')) {
        if serde_json::from_str::<serde_json::Value>(text).is_ok() && (text.contains(':') || text.contains('\n')) {
            return Some("JSON".to_string());
        }
    }

    let lines: Vec<&str> = text.lines().collect();
    let multi_line = lines.len() >= 2;

    // HTML
    if (text.contains("<!DOCTYPE html") || text.contains("<html") || text.contains("<div") || text.contains("<span"))
        && text.contains("</")
    {
        return Some("HTML".to_string());
    }

    // SQL
    let upper = text.to_uppercase();
    if (upper.starts_with("SELECT ") || upper.starts_with("INSERT INTO ") || upper.starts_with("UPDATE ") || upper.starts_with("CREATE TABLE "))
        && (upper.contains(" FROM ") || upper.contains(" VALUES ") || upper.contains(" SET ") || upper.contains(" WHERE "))
    {
        return Some("SQL".to_string());
    }

    // Rust
    if (text.contains("fn ") && text.contains("->"))
        || text.contains("pub fn ")
        || text.contains("pub struct ")
        || text.contains("impl ")
        || text.contains("use std::")
        || text.contains("let mut ")
    {
        return Some("Rust".to_string());
    }

    // Swift
    if text.contains("import SwiftUI")
        || text.contains("import AppKit")
        || text.contains("import Foundation")
        || (text.contains("func ") && (text.contains("->") || text.contains("guard let ")))
        || text.contains("@State ")
    {
        return Some("Swift".to_string());
    }

    // Go
    if text.contains("package main")
        || (text.contains("func ") && text.contains(":="))
        || text.contains("fmt.Println")
    {
        return Some("Go".to_string());
    }

    // Python
    if (text.contains("def ") && text.contains("):"))
        || (text.contains("import ") && (text.contains("from ") || text.contains("def ")))
        || text.contains("if __name__ == ")
        || text.contains("async def ")
    {
        return Some("Python".to_string());
    }

    // TypeScript / JavaScript
    if text.contains("interface ") && text.contains('{') && text.contains(':') {
        return Some("TypeScript".to_string());
    }
    if text.contains("const ") && (text.contains("=>") || text.contains("require(") || text.contains(" = {"))
        || text.contains("export function ")
        || text.contains("export default ")
        || text.contains("console.log(")
        || (text.contains("function ") && text.contains('{'))
    {
        if text.contains(": string") || text.contains(": number") || text.contains(": boolean") {
            return Some("TypeScript".to_string());
        }
        return Some("JavaScript".to_string());
    }

    // CSS
    if multi_line
        && text.contains('{')
        && text.contains('}')
        && (text.contains("display:")
            || text.contains("background:")
            || text.contains("border-radius:")
            || text.contains("font-size:")
            || text.contains("padding:"))
    {
        return Some("CSS".to_string());
    }

    // Shell / PowerShell
    if text.starts_with("#!/bin/")
        || text.starts_with("$ ")
        || (multi_line && (text.contains("sudo ") || text.contains("export ") || text.contains(" | grep ") || text.contains("curl -")))
        || text.starts_with("git ")
        || text.starts_with("docker ")
        || text.starts_with("npm ")
        || text.starts_with("cargo ")
        || text.starts_with("brew ")
    {
        if text.len() < 400 {
            return Some("Shell".to_string());
        }
    }

    // Generic code heuristics for multiline snippets with braces & semicolons
    if multi_line {
        let mut score = 0;
        if text.contains('{') && text.contains('}') {
            score += 2;
        }
        if text.contains("();") || text.contains(");") {
            score += 2;
        }
        if text.contains("return ") || text.contains("class ") || text.contains("public ") {
            score += 1;
        }
        if text.contains("==") || text.contains("!=") || text.contains("=>") {
            score += 1;
        }
        if score >= 4 {
            return Some("Code".to_string());
        }
    }

    None
}

/// Port of CubbyCore SecretDetector: detects PEM keys, AWS keys, GitHub tokens,
/// OpenAI/Anthropic keys, Stripe keys, Slack tokens, Google API keys, JWTs.
pub fn contains_secret(text: &str) -> bool {
    let sample: &str = match text.char_indices().nth(50_000) {
        Some((idx, _)) => &text[..idx],
        None => text,
    };

    static PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
        vec![
            // PEM private key
            Regex::new(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----").unwrap(),
            // AWS Access Key
            Regex::new(r"(?:^|[^A-Za-z0-9_])(?:AKIA|ASIA)[0-9A-Z]{16}(?:$|[^A-Za-z0-9_])").unwrap(),
            // GitHub Token
            Regex::new(r"(?:^|[^A-Za-z0-9_])gh[pousr]_[A-Za-z0-9]{36,}(?:$|[^A-Za-z0-9_])").unwrap(),
            // GitHub fine-grained PAT
            Regex::new(r"(?:^|[^A-Za-z0-9_])github_pat_[A-Za-z0-9_]{50,}(?:$|[^A-Za-z0-9_])").unwrap(),
            // OpenAI / Anthropic key (checked with digit check below)
            Regex::new(r"(?:^|[^A-Za-z0-9_])sk-(?:ant-|proj-)?[A-Za-z0-9_\-]{20,}").unwrap(),
            // Stripe
            Regex::new(r"(?:^|[^A-Za-z0-9_])(?:sk|rk)_(?:live|test)_[0-9A-Za-z]{16,}(?:$|[^A-Za-z0-9_])").unwrap(),
            // Slack
            Regex::new(r"(?:^|[^A-Za-z0-9_])xox[abprs]-[A-Za-z0-9\-]{10,}").unwrap(),
            // Google API Key
            Regex::new(r"(?:^|[^A-Za-z0-9_])AIza[0-9A-Za-z_\-]{35}(?:$|[^A-Za-z0-9_])").unwrap(),
            // JWT
            Regex::new(r"(?:^|[^A-Za-z0-9_])eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}").unwrap(),
        ]
    });

    for (i, re) in PATTERNS.iter().enumerate() {
        if let Some(m) = re.find(sample) {
            if i == 4 {
                // OpenAI / Anthropic: must contain at least one digit (exclude sk-learn-foo)
                if m.as_str().chars().any(|c| c.is_ascii_digit()) {
                    return true;
                }
            } else {
                return true;
            }
        }
    }
    false
}

/// Port of Cubby TextPick tokenizer:
/// Protects URLs, emails, and phone numbers as single entity tokens;
/// tokenizes ASCII words, numbers, CJK segments, and merges repeated punctuation.
pub fn tokenize_text_pick(text: &str) -> Vec<TextPickToken> {
    let limited: &str = match text.char_indices().nth(20_000) {
        Some((idx, _)) => &text[..idx],
        None => text,
    };

    static ENTITY_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"https?://[^\s\r\n]+|[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}|(?:\+?\d{1,3}[\-\s]?)?\(?\d{3,4}\)?[\-\s]?\d{3,4}[\-\s]?\d{4}").unwrap()
    });

    let mut entity_spans: Vec<(usize, usize)> = Vec::new();
    for m in ENTITY_RE.find_iter(limited) {
        if !m.as_str().contains('\n') && !m.as_str().contains('\r') {
            if entity_spans.last().map_or(true, |last| last.1 <= m.start()) {
                entity_spans.push((m.start(), m.end()));
            }
        }
    }

    let mut tokens: Vec<TextPickToken> = Vec::new();
    let mut pos = 0usize;
    let mut ent_idx = 0usize;
    let mut newlines = 0usize;

    while pos < limited.len() {
        if let Some(&(es, ee)) = entity_spans.get(ent_idx) {
            if pos == es {
                tokens.push(TextPickToken {
                    index: tokens.len(),
                    text: limited[es..ee].to_string(),
                    kind: "entity".to_string(),
                    line_breaks_before: newlines,
                    start: es,
                    end: ee,
                });
                newlines = 0;
                pos = ee;
                ent_idx += 1;
                continue;
            }
        }

        let next_entity_start = entity_spans.get(ent_idx).map(|s| s.0).unwrap_or(limited.len());
        let ch = limited[pos..].chars().next().unwrap();
        let ch_len = ch.len_utf8();

        if ch == '\n' {
            newlines += 1;
            pos += ch_len;
            continue;
        }
        if ch.is_whitespace() || ch.is_control() {
            pos += ch_len;
            continue;
        }

        // ASCII word or number (including underscores/hyphens inside identifiers)
        if ch.is_ascii_alphanumeric() {
            let start = pos;
            pos += ch_len;
            while pos < next_entity_start {
                let c = limited[pos..].chars().next().unwrap();
                if c.is_ascii_alphanumeric() || c == '_' {
                    pos += c.len_utf8();
                } else {
                    break;
                }
            }
            tokens.push(TextPickToken {
                index: tokens.len(),
                text: limited[start..pos].to_string(),
                kind: "word".to_string(),
                line_breaks_before: newlines,
                start,
                end: pos,
            });
            newlines = 0;
            continue;
        }

        // CJK characters: group into 1-2 char word chunks (or single CJK char for precise picking)
        if is_cjk(ch) {
            let start = pos;
            pos += ch_len;
            // Group pairs of CJK chars only? Actually single-char or 2-char: single CJK chars let users pick exact substrings cleanly!
            // Let's keep single CJK characters so users can pick any exact Chinese/Japanese phrase smoothly.
            tokens.push(TextPickToken {
                index: tokens.len(),
                text: limited[start..pos].to_string(),
                kind: "word".to_string(),
                line_breaks_before: newlines,
                start,
                end: pos,
            });
            newlines = 0;
            continue;
        }

        // Other alphabetic Unicode (e.g. accented Latin, Cyrillic)
        if ch.is_alphabetic() {
            let start = pos;
            pos += ch_len;
            while pos < next_entity_start {
                let c = limited[pos..].chars().next().unwrap();
                if c.is_alphabetic() && !is_cjk(c) {
                    pos += c.len_utf8();
                } else {
                    break;
                }
            }
            tokens.push(TextPickToken {
                index: tokens.len(),
                text: limited[start..pos].to_string(),
                kind: "word".to_string(),
                line_breaks_before: newlines,
                start,
                end: pos,
            });
            newlines = 0;
            continue;
        }

        // Punctuation: merge consecutive identical punctuation characters
        let start = pos;
        pos += ch_len;
        while pos < next_entity_start {
            let c = limited[pos..].chars().next().unwrap();
            if c == ch {
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        tokens.push(TextPickToken {
            index: tokens.len(),
            text: limited[start..pos].to_string(),
            kind: "punctuation".to_string(),
            line_breaks_before: newlines,
            start,
            end: pos,
        });
        newlines = 0;
    }

    tokens
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0xF900..=0xFAFF
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_classification() {
        let (kind, color, _, _) = classify_text("#FF5733");
        assert_eq!(kind, ClipKind::Color);
        let c = color.unwrap();
        assert_eq!(c.hex, "#FF5733");
        assert_eq!((c.r, c.g, c.b), (255, 87, 51));
    }

    #[test]
    fn test_link_classification() {
        let (kind, _, _, domain) = classify_text("https://github.com/no1coder/cubby");
        assert_eq!(kind, ClipKind::Link);
        assert_eq!(domain.as_deref(), Some("github.com"));
    }

    #[test]
    fn test_secret_detection() {
        assert!(contains_secret("AKIAIOSFODNN7EXAMPLE"));
        assert!(contains_secret("ghp_1234567890abcdefghijklmnopqrstuvwxyz12"));
        assert!(contains_secret("-----BEGIN RSA PRIVATE KEY-----"));
        assert!(!contains_secret("sk-learn-pipeline-example-normal-text"));
        assert!(contains_secret("sk-proj-abc1234567890defghijklmnop"));
    }
}
