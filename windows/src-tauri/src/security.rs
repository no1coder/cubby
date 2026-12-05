use crate::models::{SensitiveKind, TamperAlert};
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use sha3::Keccak256;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensitiveValue {
    pub kind: SensitiveKind,
    pub value: String,
}

impl SensitiveValue {
    pub fn is_same(&self, other: &Self) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match self.kind {
            SensitiveKind::Ethereum => self.value.eq_ignore_ascii_case(&other.value),
            _ => self.value == other.value,
        }
    }
}

/// Port of CubbyCore SensitiveTextClassifier:
/// Recognizes Ethereum (EIP-55 Keccak-256), Bitcoin (Bech32 + Base58Check),
/// Litecoin (Bech32 + Base58Check), TRON (Base58Check 0x41), Solana (32-byte Base58),
/// and Bank Cards (Luhn checksum).
pub fn classify_sensitive(text: &str, allowed_kinds: &[SensitiveKind]) -> Option<SensitiveValue> {
    if allowed_kinds.is_empty() {
        return None;
    }
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > 90 {
        return None;
    }
    let detected = recognize(trimmed)?;
    if allowed_kinds.contains(&detected.kind) {
        Some(detected)
    } else {
        None
    }
}

fn recognize(text: &str) -> Option<SensitiveValue> {
    if let Some(kind) = check_ethereum(text)
        .or_else(|| check_bech32(text))
        .or_else(|| check_base58_check(text))
        .or_else(|| check_solana(text))
    {
        return Some(SensitiveValue {
            kind,
            value: text.to_string(),
        });
    }
    if let Some(digits) = check_bank_card(text) {
        return Some(SensitiveValue {
            kind: SensitiveKind::BankCard,
            value: digits,
        });
    }
    None
}

fn check_ethereum(text: &str) -> Option<SensitiveKind> {
    let body = text.strip_prefix("0x")?;
    if body.len() != 40 || !body.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let all_lower = body.bytes().all(|b| !b.is_ascii_uppercase());
    let all_upper = body.bytes().all(|b| !b.is_ascii_lowercase());
    if all_lower || all_upper {
        return Some(SensitiveKind::Ethereum);
    }
    if passes_eip55(body) {
        Some(SensitiveKind::Ethereum)
    } else {
        None
    }
}

fn passes_eip55(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    let mut hasher = Keccak256::new();
    hasher.update(lower.as_bytes());
    let digest = hasher.finalize();

    for (idx, b) in body.bytes().enumerate() {
        if b.is_ascii_alphabetic() {
            let byte = digest[idx / 2];
            let nibble = if idx % 2 == 0 { byte >> 4 } else { byte & 0x0F };
            let is_upper = b.is_ascii_uppercase();
            if is_upper != (nibble >= 8) {
                return false;
            }
        }
    }
    true
}

fn check_bech32(text: &str) -> Option<SensitiveKind> {
    if is_valid_segwit("bc", text) {
        return Some(SensitiveKind::Bitcoin);
    }
    if is_valid_segwit("ltc", text) {
        return Some(SensitiveKind::Litecoin);
    }
    None
}

fn is_valid_segwit(expected_hrp: &str, text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let upper = text.to_ascii_uppercase();
    if text != lower && text != upper {
        return false; // mixed case forbidden by BIP-173
    }
    let sep = match lower.rfind('1') {
        Some(pos) if pos >= 1 && pos + 7 <= lower.len() => pos,
        _ => return false,
    };
    let hrp = &lower[..sep];
    if hrp != expected_hrp {
        return false;
    }
    const CHARSET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let mut data: Vec<u8> = Vec::with_capacity(lower.len() - sep - 1);
    for ch in lower[sep + 1..].chars() {
        match CHARSET.find(ch) {
            Some(v) => data.push(v as u8),
            None => return false,
        }
    }
    if data.len() < 7 {
        return false;
    }
    let polymod = bech32_polymod(hrp, &data);
    let version = data[0];
    // BIP-173 (v0 -> const 1) or BIP-350 (v1..16 -> const 0x2bc830a3)
    if version == 0 && polymod != 1 {
        return false;
    }
    if version >= 1 && version <= 16 && polymod != 0x2bc830a3 {
        return false;
    }
    if version > 16 {
        return false;
    }
    // Check witness program length (2..=40 bytes)
    let prog_5bit = &data[1..data.len() - 6];
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    let mut prog_len = 0usize;
    for &val in prog_5bit {
        acc = (acc << 5) | (val as u32);
        bits += 5;
        while bits >= 8 {
            bits -= 8;
            prog_len += 1;
        }
    }
    if bits >= 5 || ((acc << (8 - bits)) & 0xFF) != 0 {
        return false;
    }
    if version == 0 {
        prog_len == 20 || prog_len == 32
    } else {
        (2..=40).contains(&prog_len)
    }
}

fn bech32_polymod(hrp: &str, data: &[u8]) -> u32 {
    const GEN: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    let mut chk: u32 = 1;
    let step = |chk: &mut u32, v: u8| {
        let top = *chk >> 25;
        *chk = ((*chk & 0x1ffffff) << 5) ^ (v as u32);
        for (i, &g) in GEN.iter().enumerate() {
            if (top >> i) & 1 != 0 {
                *chk ^= g;
            }
        }
    };
    for b in hrp.bytes() {
        step(&mut chk, b >> 5);
    }
    step(&mut chk, 0);
    for b in hrp.bytes() {
        step(&mut chk, b & 31);
    }
    for &v in data {
        step(&mut chk, v);
    }
    chk
}

fn check_base58_check(text: &str) -> Option<SensitiveKind> {
    let decoded = bs58::decode(text).into_vec().ok()?;
    if decoded.len() != 25 {
        return None;
    }
    let payload = &decoded[..21];
    let checksum = &decoded[21..25];
    let h1 = Sha256::digest(payload);
    let h2 = Sha256::digest(&h1);
    if &h2[..4] != checksum {
        return None;
    }
    match payload[0] {
        0x00 | 0x05 => Some(SensitiveKind::Bitcoin),
        0x30 | 0x32 => Some(SensitiveKind::Litecoin),
        0x41 => Some(SensitiveKind::Tron),
        _ => None,
    }
}

fn check_solana(text: &str) -> Option<SensitiveKind> {
    if !(32..=44).contains(&text.len()) {
        return None;
    }
    let decoded = bs58::decode(text).into_vec().ok()?;
    if decoded.len() == 32 {
        Some(SensitiveKind::Solana)
    } else {
        None
    }
}

fn check_bank_card(text: &str) -> Option<String> {
    if !text.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '-') {
        return None;
    }
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    if !(13..=19).contains(&digits.len()) {
        return None;
    }
    // Luhn checksum
    let mut sum = 0u32;
    let mut double = false;
    for b in digits.bytes().rev() {
        let mut d = (b - b'0') as u32;
        if double {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
        double = !double;
    }
    if sum % 10 != 0 {
        return None;
    }
    // Check common card IIN prefixes (Visa 4, MC 51-55/2221-2720, Amex 34/37, UnionPay 62, Discover 6011/65, JCB 35)
    let valid_prefix = digits.starts_with('4')
        || digits.starts_with("62")
        || digits.starts_with("34")
        || digits.starts_with("37")
        || digits.starts_with("35")
        || digits.starts_with("65")
        || digits.starts_with("6011")
        || (digits.len() >= 2 && {
            let p2: u32 = digits[..2].parse().unwrap_or(0);
            (51..=55).contains(&p2)
        })
        || (digits.len() >= 4 && {
            let p4: u32 = digits[..4].parse().unwrap_or(0);
            (2221..=2720).contains(&p4)
        });
    if valid_prefix {
        Some(digits)
    } else {
        None
    }
}

pub fn abbreviate_sensitive(value: &str) -> String {
    if value.len() <= 16 {
        return value.to_string();
    }
    format!("{}…{}", &value[..8], &value[value.len() - 6..])
}

/// Stateful Address Guard matching CubbyCore AddressGuard
#[derive(Debug, Clone)]
pub struct GuardedCopy {
    pub value: SensitiveValue,
    pub original_text: String,
    pub date: DateTime<Utc>,
    pub frontmost_app: Option<String>,
}

#[derive(Debug, Default)]
pub struct AddressGuardState {
    pub guarded: Option<GuardedCopy>,
}

pub enum GuardOutcome {
    None,
    Guarding(GuardedCopy),
    Tampered(TamperAlert),
}

impl AddressGuardState {
    /// Window in seconds (2.5s without global keystroke hook to catch automated clipper malware while avoiding false positives)
    const TAMPER_WINDOW_MS: i64 = 2500;

    pub fn on_clipboard_changed(
        &mut self,
        text: Option<&str>,
        frontmost_app: Option<String>,
        allowed_kinds: &[SensitiveKind],
        enabled: bool,
    ) -> GuardOutcome {
        if !enabled {
            self.guarded = None;
            return GuardOutcome::None;
        }
        let now = Utc::now();
        let value = text.and_then(|t| classify_sensitive(t, allowed_kinds));
        let Some(val) = value else {
            self.guarded = None;
            return GuardOutcome::None;
        };
        let raw_text = text.unwrap_or(&val.value).to_string();

        if let Some(ref g) = self.guarded {
            let elapsed_ms = (now - g.date).num_milliseconds();
            if val.kind == g.value.kind
                && !val.is_same(&g.value)
                && elapsed_ms >= 0
                && elapsed_ms <= Self::TAMPER_WINDOW_MS
                && frontmost_app == g.frontmost_app
            {
                let alert = TamperAlert {
                    id: Uuid::new_v4(),
                    kind: val.kind,
                    original_value: g.value.value.clone(),
                    original_text: g.original_text.clone(),
                    replacement_value: val.value.clone(),
                    replacement_text: raw_text,
                    source_app: frontmost_app,
                    detected_at: now,
                    elapsed_ms,
                    tampered_item_id: None,
                };
                return GuardOutcome::Tampered(alert);
            }
            if val.is_same(&g.value) {
                self.guarded = Some(GuardedCopy {
                    value: g.value.clone(),
                    original_text: raw_text,
                    date: now,
                    frontmost_app: g.frontmost_app.clone(),
                });
                return GuardOutcome::None;
            }
        }

        let copy = GuardedCopy {
            value: val,
            original_text: raw_text,
            date: now,
            frontmost_app,
        };
        self.guarded = Some(copy.clone());
        GuardOutcome::Guarding(copy)
    }

    pub fn on_cubby_wrote(&mut self, text: &str, frontmost_app: Option<String>, allowed_kinds: &[SensitiveKind]) {
        if let Some(val) = classify_sensitive(text, allowed_kinds) {
            self.guarded = Some(GuardedCopy {
                value: val,
                original_text: text.to_string(),
                date: Utc::now(),
                frontmost_app,
            });
        } else {
            self.guarded = None;
        }
    }

    pub fn accept_replacement(&mut self, alert: &TamperAlert) {
        self.guarded = Some(GuardedCopy {
            value: SensitiveValue {
                kind: alert.kind,
                value: alert.replacement_value.clone(),
            },
            original_text: alert.replacement_text.clone(),
            date: Utc::now(),
            frontmost_app: alert.source_app.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eth_eip55() {
        let all = SensitiveKind::all();
        // Valid EIP-55 checksummed Vitalik address
        let v = classify_sensitive("0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045", &all);
        assert_eq!(v.map(|x| x.kind), Some(SensitiveKind::Ethereum));
        // Invalid mixed-case checksum
        let bad = classify_sensitive("0xd8da6BF26964aF9D7eEd9e03E53415D37aA96045", &all);
        assert!(bad.is_none());
    }

    #[test]
    fn test_btc_bech32_and_legacy() {
        let all = SensitiveKind::all();
        let segwit = classify_sensitive("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4", &all);
        assert_eq!(segwit.map(|x| x.kind), Some(SensitiveKind::Bitcoin));
        let legacy = classify_sensitive("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", &all);
        assert_eq!(legacy.map(|x| x.kind), Some(SensitiveKind::Bitcoin));
    }

    #[test]
    fn test_tamper_detection() {
        let all = SensitiveKind::all();
        let mut guard = AddressGuardState::default();
        let r1 = guard.on_clipboard_changed(
            Some("0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"),
            Some("chrome.exe".to_string()),
            &all,
            true,
        );
        assert!(matches!(r1, GuardOutcome::Guarding(_)));

        // Malware silently swaps address within 2.5s in same app
        let r2 = guard.on_clipboard_changed(
            Some("0x000000000000000000000000000000000000dead"),
            Some("chrome.exe".to_string()),
            &all,
            true,
        );
        assert!(matches!(r2, GuardOutcome::Tampered(_)));
    }
}
