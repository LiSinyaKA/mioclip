//! Delegates credential encryption at rest to [`mioclip_core::secret`].

pub use mioclip_core::secret::{protect_secret, unprotect_secret};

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
        assert!(enc.starts_with(mioclip_core::secret::DPAPI_PREFIX));
        assert_eq!(protect_secret(&enc), enc);
        assert_eq!(unprotect_secret(&enc), "s3cr3t-应用密码");
    }
}
