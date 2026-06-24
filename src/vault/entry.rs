use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum OtpAlgorithm {
    #[default]
    SHA1,
    SHA256,
    SHA512,
}

impl OtpAlgorithm {
    pub fn as_totp_algorithm(self) -> totp_rs::Algorithm {
        match self {
            OtpAlgorithm::SHA1 => totp_rs::Algorithm::SHA1,
            OtpAlgorithm::SHA256 => totp_rs::Algorithm::SHA256,
            OtpAlgorithm::SHA512 => totp_rs::Algorithm::SHA512,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct VaultEntry {
    #[zeroize(skip)]
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub issuer: String,
    pub secret: String,
    #[serde(default)]
    #[zeroize(skip)]
    pub algorithm: OtpAlgorithm,
    #[serde(default = "default_digits")]
    pub digits: u8,
    #[serde(default = "default_period")]
    pub period: u64,
}

fn default_digits() -> u8 {
    6
}

fn default_period() -> u64 {
    30
}

impl VaultEntry {
    pub fn new(name: impl Into<String>, issuer: impl Into<String>, secret: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            issuer: issuer.into(),
            secret: secret.into(),
            algorithm: OtpAlgorithm::SHA1,
            digits: 6,
            period: 30,
        }
    }

    pub fn primary_label(&self) -> &str {
        if !self.issuer.is_empty() {
            &self.issuer
        } else {
            &self.name
        }
    }

    pub fn secondary_label(&self) -> Option<&str> {
        if !self.issuer.is_empty() && !self.name.is_empty() {
            Some(&self.name)
        } else {
            None
        }
    }

    pub fn display_name(&self) -> String {
        match self.secondary_label() {
            Some(secondary) => format!("{} ({})", self.primary_label(), secondary),
            None => self.primary_label().to_string(),
        }
    }

    pub fn match_key(&self) -> (String, String) {
        (self.issuer.to_lowercase(), self.name.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_puts_issuer_first() {
        let entry = VaultEntry::new("alex@example.com", "Cadorath", "SECRET");
        assert_eq!(entry.primary_label(), "Cadorath");
        assert_eq!(entry.secondary_label(), Some("alex@example.com"));
        assert_eq!(entry.display_name(), "Cadorath (alex@example.com)");
    }

    #[test]
    fn display_name_name_only_when_no_issuer() {
        let entry = VaultEntry::new("GitHub", "", "SECRET");
        assert_eq!(entry.display_name(), "GitHub");
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct Vault {
    pub version: u32,
    pub entries: Vec<VaultEntry>,
}

impl Vault {
    pub fn new() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
        }
    }

    pub fn find_by_query(&self, query: &str) -> Option<&VaultEntry> {
        let q = query.to_lowercase();
        self.entries
            .iter()
            .find(|e| {
                e.name.to_lowercase() == q
                    || e.issuer.to_lowercase() == q
                    || e.display_name().to_lowercase() == q
                    || e.display_name().to_lowercase().contains(&q)
            })
    }

    pub fn remove_by_id(&mut self, id: uuid::Uuid) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() < before
    }

    pub fn merge_entries(&mut self, new_entries: Vec<VaultEntry>) -> usize {
        let mut added = 0;
        for entry in new_entries {
            let key = entry.match_key();
            if self
                .entries
                .iter()
                .any(|e| e.match_key() == key)
            {
                continue;
            }
            self.entries.push(entry);
            added += 1;
        }
        self.entries.sort_by(|a, b| {
            a.primary_label()
                .to_lowercase()
                .cmp(&b.primary_label().to_lowercase())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        added
    }
}
