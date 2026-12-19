//! Credential encryption at rest using Windows DPAPI (`CryptProtectData`).
//!
//! WebDAV passwords and S3 secret keys are stored as `dpapi:<base64>` on disk,
//! bound to the current Windows user profile. Strings without the prefix are
//! returned transparently as plaintext.

#[cfg(target_os = "windows")]
use base64::Engine as _;

const DPAPI_PREFIX: &str = "dpapi:";

/// Encrypt a plaintext secret using Windows DPAPI when running on Windows.
/// Empty strings or already-protected values are returned unchanged.
pub fn protect_secret(plain: &str) -> String {
    if plain.is_empty() || plain.starts_with(DPAPI_PREFIX) {
        return plain.to_string();
    }
    #[cfg(target_os = "windows")]
    {
        match win_dpapi::protect(plain.as_bytes()) {
            Ok(cipher) => {
                let encoded = base64::engine::general_purpose::STANDARD.encode(cipher);
                format!("{DPAPI_PREFIX}{encoded}")
            }
            Err(e) => {
                tracing::warn!("DPAPI protection failed, keeping plaintext: {e}");
                plain.to_string()
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        plain.to_string()
    }
}

/// Decrypt a `dpapi:` secret. Plaintext strings without the prefix are passed through.
pub fn unprotect_secret(stored: &str) -> String {
    if stored.is_empty() {
        return String::new();
    }
    if let Some(_encoded) = stored.strip_prefix(DPAPI_PREFIX) {
        #[cfg(target_os = "windows")]
        {
            let cipher = match base64::engine::general_purpose::STANDARD.decode(_encoded.trim()) {
                Ok(bytes) => bytes,
                Err(e) => {
                    tracing::warn!("invalid base64 in DPAPI secret: {e}");
                    return String::new();
                }
            };
            match win_dpapi::unprotect(&cipher) {
                Ok(plain) => match String::from_utf8(plain) {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::warn!("decrypted secret is not valid UTF-8: {e}");
                        String::new()
                    }
                },
                Err(e) => {
                    tracing::warn!("DPAPI decryption failed: {e}");
                    String::new()
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            stored.to_string()
        }
    } else {
        stored.to_string()
    }
}

#[cfg(target_os = "windows")]
mod win_dpapi {
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut std::ffi::c_void,
            p_prompt_struct: *mut std::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut std::ffi::c_void,
            p_prompt_struct: *mut std::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn LocalFree(h_mem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        let in_blob = DataBlob {
            cb_data: data.len() as u32,
            pb_data: data.as_ptr() as *mut u8,
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        // SAFETY: Both DataBlob pointers are valid for the synchronous call; output buffer is freed via LocalFree.
        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err("CryptProtectData failed".into());
        }
        // SAFETY: out_blob.pb_data points to cb_data valid bytes allocated by crypt32.
        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data as *mut _);
            vec
        };
        Ok(result)
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        let in_blob = DataBlob {
            cb_data: data.len() as u32,
            pb_data: data.as_ptr() as *mut u8,
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        // SAFETY: Both DataBlob pointers are valid for the synchronous call; output buffer is freed via LocalFree.
        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err("CryptUnprotectData failed".into());
        }
        // SAFETY: out_blob.pb_data points to cb_data valid bytes allocated by crypt32.
        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data as *mut _);
            vec
        };
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_plaintext_passthrough() {
        assert_eq!(protect_secret(""), "");
        assert_eq!(unprotect_secret(""), "");
        assert_eq!(unprotect_secret("legacy-plain"), "legacy-plain");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_round_trip_and_idempotence() {
        let enc = protect_secret("s3cr3t-应用密码");
        assert!(enc.starts_with(DPAPI_PREFIX));
        assert_eq!(protect_secret(&enc), enc);
        assert_eq!(unprotect_secret(&enc), "s3cr3t-应用密码");
    }
}
