use serde::{Deserialize, Deserializer, Serialize};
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

fn default_digits() -> u8 {
    6
}

fn default_period() -> u64 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct TotpFields {
    pub secret: String,
    #[serde(default)]
    #[zeroize(skip)]
    pub algorithm: OtpAlgorithm,
    #[serde(default = "default_digits")]
    pub digits: u8,
    #[serde(default = "default_period")]
    pub period: u64,
}

impl TotpFields {
    pub fn to_vault_entry(&self, name: &str, issuer: &str) -> VaultEntry {
        VaultEntry {
            id: Uuid::new_v4(),
            name: name.to_string(),
            issuer: issuer.to_string(),
            secret: self.secret.clone(),
            algorithm: self.algorithm,
            digits: self.digits,
            period: self.period,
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

#[derive(Debug, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct LoginEntry {
    #[zeroize(skip)]
    pub id: Uuid,
    pub name: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub totp: Option<TotpFields>,
}

impl LoginEntry {
    pub fn new(
        name: impl Into<String>,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            username: username.into(),
            password: password.into(),
            url: String::new(),
            notes: String::new(),
            totp: None,
        }
    }

    pub fn display_name(&self) -> &str {
        &self.name
    }

    pub fn match_key(&self) -> (String, String) {
        (self.name.to_lowercase(), self.username.to_lowercase())
    }

    pub fn totp_vault_entry(&self) -> Option<VaultEntry> {
        self.totp
            .as_ref()
            .map(|t| t.to_vault_entry(&self.name, ""))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VaultItem {
    Login(LoginEntry),
    Totp(VaultEntry),
}

impl VaultItem {
    pub fn id(&self) -> Uuid {
        match self {
            VaultItem::Login(e) => e.id,
            VaultItem::Totp(e) => e.id,
        }
    }

    fn match_key(&self) -> ItemMatchKey {
        match self {
            VaultItem::Login(e) => ItemMatchKey::Login(e.match_key()),
            VaultItem::Totp(e) => ItemMatchKey::Totp(e.match_key()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ItemMatchKey {
    Login((String, String)),
    Totp((String, String)),
}

#[derive(Debug, Clone, Serialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct Vault {
    pub version: u32,
    pub items: Vec<VaultItem>,
}

#[derive(Deserialize)]
struct VaultRaw {
    version: u32,
    #[serde(default)]
    items: Vec<VaultItem>,
    #[serde(default)]
    entries: Vec<VaultEntry>,
}

impl<'de> Deserialize<'de> for Vault {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = VaultRaw::deserialize(deserializer)?;
        let mut vault = if !raw.entries.is_empty() && raw.items.is_empty() {
            Vault {
                version: raw.version,
                items: raw
                    .entries
                    .into_iter()
                    .map(VaultItem::Totp)
                    .collect(),
            }
        } else {
            Vault {
                version: raw.version,
                items: raw.items,
            }
        };
        vault.normalize();
        Ok(vault)
    }
}

impl Vault {
    pub fn new() -> Self {
        Self {
            version: 2,
            items: Vec::new(),
        }
    }

    pub fn normalize(&mut self) {
        if self.version < 2 {
            self.version = 2;
        }
        self.sort_items();
    }

    pub fn login_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i, VaultItem::Login(_)))
            .count()
    }

    pub fn totp_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i, VaultItem::Totp(_)))
            .count()
    }

    pub fn total_count(&self) -> usize {
        self.items.len()
    }

    pub fn logins(&self) -> impl Iterator<Item = &LoginEntry> {
        self.items.iter().filter_map(|i| match i {
            VaultItem::Login(e) => Some(e),
            VaultItem::Totp(_) => None,
        })
    }

    pub fn totp_entries(&self) -> impl Iterator<Item = &VaultEntry> {
        self.items.iter().filter_map(|i| match i {
            VaultItem::Totp(e) => Some(e),
            VaultItem::Login(_) => None,
        })
    }

    pub fn find_totp_by_query(&self, query: &str) -> Option<&VaultEntry> {
        let q = query.to_lowercase();
        self.totp_entries().find(|e| {
            e.name.to_lowercase() == q
                || e.issuer.to_lowercase() == q
                || e.display_name().to_lowercase() == q
                || e.display_name().to_lowercase().contains(&q)
        })
    }

    pub fn find_login_by_query(&self, query: &str) -> Option<&LoginEntry> {
        let q = query.to_lowercase();
        self.logins().find(|e| {
            e.name.to_lowercase() == q
                || e.username.to_lowercase() == q
                || e.url.to_lowercase() == q
                || e.name.to_lowercase().contains(&q)
                || e.username.to_lowercase().contains(&q)
        })
    }

    pub fn find_by_query(&self, query: &str) -> Option<&VaultEntry> {
        self.find_totp_by_query(query)
    }

    pub fn remove_by_id(&mut self, id: Uuid) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.id() != id);
        self.items.len() < before
    }

    pub fn merge_totp_entries(&mut self, new_entries: Vec<VaultEntry>) -> usize {
        self.merge_items(
            new_entries
                .into_iter()
                .map(VaultItem::Totp)
                .collect(),
        )
    }

    pub fn merge_items(&mut self, new_items: Vec<VaultItem>) -> usize {
        let mut added = 0;
        for item in new_items {
            let key = item.match_key();
            if self.items.iter().any(|existing| existing.match_key() == key) {
                continue;
            }
            self.items.push(item);
            added += 1;
        }
        self.sort_items();
        added
    }

    fn sort_items(&mut self) {
        self.items.sort_by(|a, b| match (a, b) {
            (VaultItem::Login(la), VaultItem::Login(lb)) => la
                .name
                .to_lowercase()
                .cmp(&lb.name.to_lowercase())
                .then_with(|| la.username.to_lowercase().cmp(&lb.username.to_lowercase())),
            (VaultItem::Totp(ta), VaultItem::Totp(tb)) => ta
                .primary_label()
                .to_lowercase()
                .cmp(&tb.primary_label().to_lowercase())
                .then_with(|| ta.name.to_lowercase().cmp(&tb.name.to_lowercase())),
            (VaultItem::Login(_), VaultItem::Totp(_)) => std::cmp::Ordering::Less,
            (VaultItem::Totp(_), VaultItem::Login(_)) => std::cmp::Ordering::Greater,
        });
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

    #[test]
    fn deserialize_v1_vault_migrates_entries_to_totp_items() {
        let json = r#"{
            "version": 1,
            "entries": [
                {
                    "id": "550e8400-e29b-41d4-a716-446655440000",
                    "name": "GitHub",
                    "issuer": "GitHub",
                    "secret": "JBSWY3DPEHPK3PXP"
                }
            ]
        }"#;
        let vault: Vault = serde_json::from_str(json).expect("deserialize");
        assert_eq!(vault.version, 2);
        assert_eq!(vault.totp_count(), 1);
        assert_eq!(vault.login_count(), 0);
        let totp = vault.totp_entries().next().expect("entry");
        assert_eq!(totp.name, "GitHub");
    }

    #[test]
    fn login_dedup_by_name_and_username() {
        let mut vault = Vault::new();
        let login = LoginEntry::new("GitHub", "user@example.com", "secret");
        let added = vault.merge_items(vec![VaultItem::Login(login.clone())]);
        assert_eq!(added, 1);
        let dup = LoginEntry::new("GitHub", "user@example.com", "other");
        let added = vault.merge_items(vec![VaultItem::Login(dup)]);
        assert_eq!(added, 0);
        assert_eq!(vault.login_count(), 1);
    }

    #[test]
    fn v2_round_trip_serialization() {
        let mut vault = Vault::new();
        vault.merge_items(vec![
            VaultItem::Login(LoginEntry::new("Site", "user", "pass")),
            VaultItem::Totp(VaultEntry::new("account", "issuer", "SECRET")),
        ]);
        let json = serde_json::to_string(&vault).expect("serialize");
        let restored: Vault = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored.login_count(), 1);
        assert_eq!(restored.totp_count(), 1);
        assert_eq!(restored.version, 2);
    }
}
