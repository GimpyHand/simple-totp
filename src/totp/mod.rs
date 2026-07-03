use std::time::{SystemTime, UNIX_EPOCH};

use totp_rs::{Secret, TOTP};

use crate::error::{AppError, AppResult};
use crate::vault::{TotpFields, VaultEntry};

#[derive(Clone)]
pub struct TotpCode {
    pub code: String,
    pub remaining_seconds: u64,
    pub period: u64,
}

pub fn normalize_base32_secret(secret: &str) -> String {
    secret
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

pub fn generate_code(entry: &VaultEntry) -> AppResult<TotpCode> {
    generate_code_from_fields(
        &entry.secret,
        entry.algorithm,
        entry.digits,
        entry.period,
    )
}

pub fn generate_code_from_fields(
    secret: &str,
    algorithm: crate::vault::OtpAlgorithm,
    digits: u8,
    period: u64,
) -> AppResult<TotpCode> {
    let secret = Secret::Encoded(normalize_base32_secret(secret))
        .to_bytes()
        .map_err(|e| AppError::Crypto(e.to_string()))?;

    let totp = TOTP::new_unchecked(
        algorithm.as_totp_algorithm(),
        digits as usize,
        1,
        period,
        secret,
        None,
        String::new(),
    );

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| AppError::Crypto(e.to_string()))?
        .as_secs();

    let code = totp.generate(now);
    let remaining = period - (now % period);

    Ok(TotpCode {
        code,
        remaining_seconds: remaining,
        period,
    })
}

pub fn generate_code_from_totp_fields(fields: &TotpFields) -> AppResult<TotpCode> {
    generate_code_from_fields(
        &fields.secret,
        fields.algorithm,
        fields.digits,
        fields.period,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::{OtpAlgorithm, TotpFields, VaultEntry};

    // RFC 6238 Table 1 (SHA1, 8 digits, 30s period, ASCII secret)
    #[test]
    fn rfc6238_sha1_test_vector() {
        let secret = b"12345678901234567890".to_vec();
        let totp = TOTP::new_unchecked(
            OtpAlgorithm::SHA1.as_totp_algorithm(),
            8,
            1,
            30,
            secret,
            None,
            "test".to_string(),
        );

        assert_eq!(totp.generate(59), "94287082");
        assert_eq!(totp.generate(1111111109), "07081804");
        assert_eq!(totp.generate(1111111111), "14050471");
    }

    #[test]
    fn accepts_base32_with_spaces() {
        let entry = VaultEntry::new("test", "issuer", "JBSW Y3DP EHPK3PXP");
        let code = generate_code(&entry).expect("code");
        assert_eq!(code.code.len(), 6);
    }

    #[test]
    fn generates_from_totp_fields() {
        let fields = TotpFields {
            secret: "JBSWY3DPEHPK3PXP".to_string(),
            algorithm: OtpAlgorithm::SHA1,
            digits: 6,
            period: 30,
        };
        let code = generate_code_from_totp_fields(&fields).expect("code");
        assert_eq!(code.code.len(), 6);
    }
}
