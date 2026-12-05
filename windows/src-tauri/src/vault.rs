use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
use std::fs;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"CBY1";

pub struct Vault {
    pub root_dir: PathBuf,
    pub blobs_dir: PathBuf,
    key: [u8; 32],
}

impl Vault {
    pub fn open() -> Result<Self, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(custom) = std::env::var("CUBBY_DATA_DIR") {
            if !custom.trim().is_empty() {
                candidates.push(PathBuf::from(custom));
            }
        }
        if let Some(base) = dirs::data_dir().or_else(dirs::home_dir) {
            candidates.push(base.join("Cubby"));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("CubbyData"));
            }
        }

        let mut last_err = "No writable Vault directory found".to_string();
        for base in candidates {
            let root_dir = base.join("Vault");
            let blobs_dir = root_dir.join("Blobs");
            match fs::create_dir_all(&blobs_dir) {
                Ok(()) => {
                    let key = load_or_create_master_key(&root_dir)?;
                    return Ok(Self {
                        root_dir,
                        blobs_dir,
                        key,
                    });
                }
                Err(e) => {
                    last_err = format!("Failed to create Vault dir {}: {e}", blobs_dir.display());
                }
            }
        }
        Err(last_err)
    }

    pub fn encrypt_bytes(&self, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| e.to_string())?;
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| format!("Vault encrypt failed: {e}"))?;

        let mut out = Vec::with_capacity(4 + 12 + ciphertext.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    pub fn decrypt_bytes(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        if data.len() < 16 || &data[..4] != MAGIC {
            return Err("Invalid encrypted Cubby file header".to_string());
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| e.to_string())?;
        let nonce = Nonce::from_slice(&data[4..16]);
        cipher
            .decrypt(nonce, &data[16..])
            .map_err(|e| format!("Vault decrypt failed: {e}"))
    }

    pub fn write_encrypted_file(&self, path: &Path, plaintext: &[u8]) -> Result<(), String> {
        let encrypted = self.encrypt_bytes(plaintext)?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, encrypted).map_err(|e| format!("Write tmp failed: {e}"))?;
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&tmp, path).map_err(|e| format!("Atomic rename failed: {e}"))?;
        Ok(())
    }

    pub fn read_encrypted_file(&self, path: &Path) -> Result<Vec<u8>, String> {
        let data = fs::read(path).map_err(|e| format!("Read file failed: {e}"))?;
        self.decrypt_bytes(&data)
    }

    pub fn save_blob(&self, name: &str, plaintext: &[u8]) -> Result<(), String> {
        let path = self.blobs_dir.join(format!("{name}.enc"));
        self.write_encrypted_file(&path, plaintext)
    }

    pub fn load_blob(&self, name: &str) -> Result<Vec<u8>, String> {
        let path = self.blobs_dir.join(format!("{name}.enc"));
        self.read_encrypted_file(&path)
    }

    pub fn delete_blob(&self, name: &str) {
        let path = self.blobs_dir.join(format!("{name}.enc"));
        let _ = fs::remove_file(path);
    }

    pub fn history_path(&self) -> PathBuf {
        self.root_dir.join("history.cubby")
    }

    pub fn security_log_path(&self) -> PathBuf {
        self.root_dir.join("security-log.cubby")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.root_dir.parent().unwrap_or(&self.root_dir).join("settings.json")
    }

    pub fn save_api_key(&self, preset_id: &str, api_key: &str) -> Result<(), String> {
        let path = self.root_dir.join(format!("key_{preset_id}.dpapi"));
        if api_key.trim().is_empty() {
            let _ = fs::remove_file(path);
            return Ok(());
        }
        let protected = dpapi_protect(api_key.as_bytes())?;
        fs::write(path, protected).map_err(|e| format!("Failed saving protected API key: {e}"))
    }

    pub fn load_api_key(&self, preset_id: &str) -> Option<String> {
        let path = self.root_dir.join(format!("key_{preset_id}.dpapi"));
        let data = fs::read(path).ok()?;
        let plain = dpapi_unprotect(&data).ok()?;
        String::from_utf8(plain).ok().filter(|s| !s.trim().is_empty())
    }
}

fn load_or_create_master_key(root_dir: &Path) -> Result<[u8; 32], String> {
    let key_path = root_dir.join("vault.key");
    if key_path.exists() {
        let protected = fs::read(&key_path).map_err(|e| format!("Failed reading vault.key: {e}"))?;
        let raw = dpapi_unprotect(&protected)?;
        if raw.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&raw);
            return Ok(key);
        }
    }

    let mut key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    let protected = dpapi_protect(&key)?;
    fs::write(&key_path, protected).map_err(|e| format!("Failed writing vault.key: {e}"))?;
    Ok(key)
}

#[cfg(windows)]
pub fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            null(),
            null(),
            null_mut(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Windows DPAPI CryptProtectData failed".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let result = slice.to_vec();
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(result)
}

#[cfg(windows)]
pub fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            null_mut(),
            null(),
            null_mut(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Windows DPAPI CryptUnprotectData failed".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let result = slice.to_vec();
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(result)
}

#[cfg(not(windows))]
pub fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, String> {
    Ok(data.to_vec())
}

#[cfg(not(windows))]
pub fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    Ok(data.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aes_gcm_roundtrip() {
        let vault = Vault {
            root_dir: PathBuf::from("."),
            blobs_dir: PathBuf::from("."),
            key: [42u8; 32],
        };
        let plain = b"Cubby encrypted clipboard payload";
        let enc = vault.encrypt_bytes(plain).unwrap();
        assert_ne!(&enc[16..], plain);
        let dec = vault.decrypt_bytes(&enc).unwrap();
        assert_eq!(dec, plain);
    }

    #[test]
    fn test_dpapi_roundtrip() {
        let secret = b"cubby-win-dpapi-test-key-32bytes";
        let enc = dpapi_protect(secret).unwrap();
        assert_ne!(enc.as_slice(), secret);
        let dec = dpapi_unprotect(&enc).unwrap();
        assert_eq!(dec.as_slice(), secret);
    }
}
