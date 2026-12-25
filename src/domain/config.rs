use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use iced::Theme;
use log::{debug, error};
use num_format::CustomFormat;
use serde::{Deserialize, Serialize};
use sf_api::session::PWHash;

use crate::{ServerID, fs_util::atomic_write, server::ServerIdent};

pub const CONFIG_FILE: &str = "helper.toml";

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub accounts: Vec<AccountConfig>,
    #[serde(with = "theme_serde")]
    pub theme: Theme,
    pub base_name: String,
    pub auto_fetch_newest: bool,
    #[serde(default)]
    pub auto_poll: bool,
    #[serde(default = "default_threads")]
    pub max_threads: usize,
    #[serde(default = "default_start_threads")]
    pub start_threads: usize,
    #[serde(default)]
    pub show_crawling_restrict: bool,
    #[serde(default = "default_class_icons")]
    pub show_class_icons: bool,
    #[serde(default = "default_blacklist_threshhold")]
    pub blacklist_threshold: usize,

    #[serde(default = "default_locale", skip)]
    pub num_format: CustomFormat,
}

fn default_threads() -> usize {
    10
}

fn default_start_threads() -> usize {
    1
}

fn default_locale() -> CustomFormat {
    let mut cfb = CustomFormat::builder();
    cfb = cfb.separator(",");
    cfb.build().unwrap_or_default()
}

fn default_blacklist_threshhold() -> usize {
    2
}

fn default_class_icons() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        let mut rng = fastrand::Rng::new();
        let mut base_name = rng.alphabetic().to_ascii_uppercase().to_string();
        for _ in 0..rng.u32(6..8) {
            let c = if rng.bool() {
                rng.alphabetic()
            } else {
                rng.digit(10)
            };
            base_name.push(c)
        }

        Self {
            accounts: vec![],
            theme: Theme::Dark,
            base_name,
            auto_fetch_newest: true,
            max_threads: default_threads(),
            auto_poll: false,
            show_crawling_restrict: false,
            show_class_icons: true,
            blacklist_threshold: default_blacklist_threshhold(),
            num_format: default_locale(),
            start_threads: default_start_threads(),
        }
    }
}

impl Config {
    pub fn get_sso_accounts_mut(
        &mut self,
        name: &str,
    ) -> Option<&mut Vec<SFAccCharacter>> {
        let lower_name = name.to_lowercase();
        self.accounts
            .iter_mut()
            .flat_map(|a| match a {
                AccountConfig::SF {
                    name, characters, ..
                } if name.to_lowercase().trim() == lower_name.trim() => {
                    Some(characters)
                }
                _ => None,
            })
            .next()
    }

    pub fn get_char_conf(
        &self,
        name: &str,
        og_server: ServerID,
    ) -> Option<&CharacterConfig> {
        let lower_name = name.trim().to_lowercase();
        self.accounts.iter().find_map(|acc| match acc {
            AccountConfig::Regular {
                name,
                server,
                config,
                ..
            } => (ServerIdent::new(server).id == og_server
                && name.trim().to_lowercase() == lower_name)
                .then_some(config),
            AccountConfig::SF { characters, .. } => {
                characters.iter().find_map(|c| {
                    (ServerIdent::new(&c.ident.server).id == og_server
                        && c.ident.name.trim().to_lowercase() == lower_name)
                        .then_some(&c.config)
                })
            }
        })
    }

    pub fn get_char_conf_mut(
        &mut self,
        name: &str,
        og_server: ServerID,
    ) -> Option<&mut CharacterConfig> {
        let lower_name = name.trim().to_lowercase();
        self.accounts.iter_mut().find_map(|acc| match acc {
            AccountConfig::Regular {
                name,
                server,
                config,
                ..
            } => (ServerIdent::new(server).id == og_server
                && name.trim().to_lowercase() == lower_name)
                .then_some(config),
            AccountConfig::SF { characters, .. } => {
                characters.iter_mut().find_map(|c| {
                    (ServerIdent::new(&c.ident.server).id == og_server
                        && c.ident.name.trim().to_lowercase() == lower_name)
                        .then_some(&mut c.config)
                })
            }
        })
    }

    /// Remove a saved regular account or SF character by server/name.
    /// Returns true when something was removed.
    pub fn forget_account(&mut self, name: &str, server_id: ServerID) -> bool {
        let lower_name = name.trim().to_lowercase();
        let mut changed = false;
        self.accounts.retain_mut(|acc| match acc {
            AccountConfig::Regular {
                name: stored_name,
                server,
                ..
            } => {
                let matches = ServerIdent::new(server).id == server_id
                    && stored_name.trim().to_lowercase() == lower_name;
                if matches {
                    changed = true;
                }
                !matches
            }
            AccountConfig::SF { characters, .. } => {
                let before = characters.len();
                characters.retain(|character| {
                    !(ServerIdent::new(&character.ident.server).id == server_id
                        && character.ident.name.trim().to_lowercase()
                            == lower_name)
                });
                if characters.len() != before {
                    changed = true;
                }
                !characters.is_empty()
            }
        });
        changed
    }

    pub fn write(&self) -> Result<()> {
        self.write_to(Path::new(CONFIG_FILE))
    }

    pub fn write_to(&self, path: &Path) -> Result<()> {
        let serialized =
            toml::to_string_pretty(self).context("serialize config")?;
        atomic_write(path, serialized.as_bytes())
            .with_context(|| format!("write config to {}", path.display()))?;
        Ok(())
    }

    /// Persist the config, logging instead of silently dropping errors.
    pub fn save(&self) {
        if let Err(err) = self.write() {
            error!("Failed to save config to {CONFIG_FILE}: {err}");
        }
    }

    pub fn restore_from(path: &Path) -> Result<Self> {
        let val = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&val)?)
    }

    /// Load config from the default location. Missing files yield defaults. If
    /// an existing file cannot be read or parsed, it is preserved with a
    /// `.corrupt` suffix before falling back to defaults, so a later save never
    /// overwrites the user's only copy.
    pub fn load() -> Self {
        Self::restore_or_default(Path::new(CONFIG_FILE))
    }

    pub fn restore_or_default(path: &Path) -> Self {
        match Self::restore_from(path) {
            Ok(config) => config,
            Err(err) => {
                let not_found = err
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound);
                if not_found {
                    debug!("No config at {}; using defaults", path.display());
                } else {
                    error!("Failed to load config {}: {err}", path.display());
                    match preserve_corrupt_file(path) {
                        Ok(Some(backup)) => error!(
                            "Preserved unreadable config as {}",
                            backup.display()
                        ),
                        Ok(None) => {}
                        Err(backup_err) => error!(
                            "Failed to preserve unreadable config {}: \
                             {backup_err}",
                            path.display()
                        ),
                    }
                }
                Self::default()
            }
        }
    }

    /// Remember/update a regular account without losing its per-character
    /// configuration.
    pub fn remember_regular_account(
        &mut self,
        name: String,
        pw_hash: PWHash,
        server: String,
    ) {
        let matches = |acc: &AccountConfig| {
            matches!(
                acc,
                AccountConfig::Regular { name: n, server: s, .. }
                    if n == &name && s == &server
            )
        };

        if let Some(idx) = self.accounts.iter().position(matches) {
            let mut seen = false;
            self.accounts.retain(|a| {
                if matches(a) {
                    if seen {
                        false
                    } else {
                        seen = true;
                        true
                    }
                } else {
                    true
                }
            });
            if let Some(AccountConfig::Regular {
                pw_hash: stored, ..
            }) = self.accounts.get_mut(idx)
            {
                *stored = pw_hash;
            }
        } else {
            self.accounts.push(AccountConfig::Regular {
                name,
                pw_hash,
                server,
                config: CharacterConfig::default(),
            });
        }
    }

    /// Remember/update an SSO account while preserving stored
    /// `CharacterConfig`s for characters that still exist.
    pub fn remember_sf_account(
        &mut self,
        name: String,
        pw_hash: PWHash,
        mut characters: Vec<SFAccCharacter>,
    ) {
        if let Some(idx) = self.accounts.iter().position(|acc| {
            matches!(
                acc,
                AccountConfig::SF { name: stored, .. }
                    if sf_account_name_matches(stored, &name)
            )
        }) {
            let mut seen = false;
            self.accounts.retain(|acc| match acc {
                AccountConfig::SF { name: stored, .. }
                    if sf_account_name_matches(stored, &name) =>
                {
                    if seen {
                        false
                    } else {
                        seen = true;
                        true
                    }
                }
                _ => true,
            });

            if let Some(AccountConfig::SF {
                pw_hash: stored,
                characters: existing,
                ..
            }) = self.accounts.get_mut(idx)
            {
                *stored = pw_hash;
                let existing_configs: std::collections::HashMap<
                    (ServerID, String),
                    CharacterConfig,
                > = existing
                    .iter()
                    .map(|c| (sf_char_key(&c.ident), c.config.clone()))
                    .collect();

                for character in &mut characters {
                    if let Some(config) =
                        existing_configs.get(&sf_char_key(&character.ident))
                    {
                        character.config = config.clone();
                    }
                }
                *existing = characters;
            }
        } else {
            self.accounts.push(AccountConfig::SF {
                name,
                pw_hash,
                characters,
            });
        }
    }
}

fn sf_account_name_matches(stored: &str, incoming: &str) -> bool {
    stored.trim().to_lowercase() == incoming.trim().to_lowercase()
}

fn sf_char_key(ident: &SFCharIdent) -> (ServerID, String) {
    (
        ServerIdent::new(&ident.server).id,
        ident.name.trim().to_lowercase(),
    )
}

fn preserve_corrupt_file(path: &Path) -> std::io::Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }

    let candidate_path = |suffix: &str| {
        let mut os = path.as_os_str().to_os_string();
        os.push(suffix);
        PathBuf::from(os)
    };

    let mut candidate = candidate_path(".corrupt");
    let mut n = 1;
    while candidate.exists() {
        candidate = candidate_path(&format!(".corrupt.{n}"));
        n += 1;
    }
    std::fs::rename(path, &candidate)?;
    Ok(Some(candidate))
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum AccountConfig {
    Regular {
        name: String,
        pw_hash: PWHash,
        server: String,
        #[serde(flatten)]
        config: CharacterConfig,
    },
    SF {
        name: String,
        pw_hash: PWHash,
        #[serde(default)]
        characters: Vec<SFAccCharacter>,
    },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SFAccCharacter {
    pub ident: SFCharIdent,
    pub config: CharacterConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct CharacterConfig {
    #[serde(default)]
    pub login: bool,
    #[serde(default)]
    pub auto_battle: bool,
    #[serde(default)]
    pub auto_lure: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, Hash, PartialEq, Eq)]
pub struct SFCharIdent {
    pub name: String,
    pub server: String,
}

mod theme_serde {
    use iced::Theme;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(theme: &Theme, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&format!("{theme:?}"))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Theme, D::Error>
    where
        D: Deserializer<'de>,
    {
        let name = String::deserialize(deserializer)?;
        Ok(Theme::ALL
            .iter()
            .find(|theme| {
                format!("{theme:?}") == name || theme.to_string() == name
            })
            .cloned()
            .unwrap_or(Theme::Dark))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sf_char(
        name: &str,
        server: &str,
        config: CharacterConfig,
    ) -> SFAccCharacter {
        SFAccCharacter {
            ident: SFCharIdent {
                name: name.to_string(),
                server: server.to_string(),
            },
            config,
        }
    }

    #[test]
    fn config_round_trips_through_atomic_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.toml");

        let mut config = Config {
            auto_poll: true,
            max_threads: 7,
            ..Default::default()
        };
        config.remember_regular_account(
            "alice".to_string(),
            PWHash::from_hash("hash-1".to_string()),
            "f1.sfgame.net".to_string(),
        );
        config.write_to(&path).unwrap();

        let restored = Config::restore_from(&path).unwrap();
        assert!(restored.auto_poll);
        assert_eq!(restored.max_threads, 7);
        assert_eq!(restored.accounts.len(), 1);

        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries.len(), 1, "temporary file left behind: {entries:?}");
    }

    #[test]
    fn corrupt_config_is_preserved_and_not_silently_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.toml");
        std::fs::write(&path, "this is not valid toml = [").unwrap();

        let config = Config::restore_or_default(&path);
        assert!(config.accounts.is_empty());
        assert!(!path.exists());
        let preserved = dir.path().join("helper.toml.corrupt");
        assert_eq!(
            std::fs::read_to_string(&preserved).unwrap(),
            "this is not valid toml = ["
        );

        std::fs::write(&path, "also not toml = [").unwrap();
        let _ = Config::restore_or_default(&path);
        let preserved_again = dir.path().join("helper.toml.corrupt.1");
        assert!(preserved_again.exists());
    }

    #[test]
    fn missing_config_uses_defaults_without_creating_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.toml");
        let config = Config::restore_or_default(&path);
        assert!(config.accounts.is_empty());
        assert!(!path.exists());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn legacy_config_missing_newer_fields_uses_defaults() {
        let legacy = r#"
accounts = []
theme = "CatppuccinMocha"
base_name = "abc"
auto_fetch_newest = true
"#;
        let config: Config = toml::from_str(legacy).unwrap();
        assert!(!config.auto_poll);
        assert_eq!(config.max_threads, 10);
        assert_eq!(config.start_threads, 1);
        assert!(!config.show_crawling_restrict);
        assert!(config.show_class_icons);
        assert_eq!(config.blacklist_threshold, 2);
        assert_eq!(config.theme, Theme::CatppuccinMocha);
        assert!(config.accounts.is_empty());
    }

    #[test]
    fn remember_regular_account_preserves_character_config() {
        let mut config = Config::default();
        let existing_config = CharacterConfig {
            login: true,
            auto_battle: true,
            auto_lure: true,
        };
        config.accounts.push(AccountConfig::Regular {
            name: "alice".to_string(),
            pw_hash: PWHash::from_hash("old".to_string()),
            server: "f1.sfgame.net".to_string(),
            config: existing_config.clone(),
        });
        // Duplicate entry should be collapsed, not amplified.
        config.accounts.push(AccountConfig::Regular {
            name: "alice".to_string(),
            pw_hash: PWHash::from_hash("duplicate".to_string()),
            server: "f1.sfgame.net".to_string(),
            config: CharacterConfig::default(),
        });
        config.accounts.push(AccountConfig::Regular {
            name: "bob".to_string(),
            pw_hash: PWHash::from_hash("bob".to_string()),
            server: "f1.sfgame.net".to_string(),
            config: CharacterConfig::default(),
        });

        config.remember_regular_account(
            "alice".to_string(),
            PWHash::from_hash("new".to_string()),
            "f1.sfgame.net".to_string(),
        );

        assert_eq!(config.accounts.len(), 2);
        let AccountConfig::Regular {
            pw_hash,
            config: char_config,
            ..
        } = &config.accounts[0]
        else {
            panic!("expected regular account");
        };
        assert_eq!(pw_hash.get(), "new");
        assert_eq!(char_config.login, existing_config.login);
        assert_eq!(char_config.auto_battle, existing_config.auto_battle);
        assert_eq!(char_config.auto_lure, existing_config.auto_lure);
    }

    #[test]
    fn remember_sf_account_preserves_matching_character_config() {
        let mut config = Config::default();
        let alice_config = CharacterConfig {
            login: true,
            auto_battle: true,
            auto_lure: false,
        };
        config.accounts.push(AccountConfig::SF {
            name: "Main".to_string(),
            pw_hash: PWHash::from_hash("old".to_string()),
            characters: vec![
                sf_char("Alice", "f1.sfgame.net", alice_config.clone()),
                sf_char("Removed", "f1.sfgame.net", CharacterConfig::default()),
            ],
        });

        config.remember_sf_account(
            " main ".to_string(),
            PWHash::from_hash("new".to_string()),
            vec![
                sf_char("alice", "f1.sfgame.net", CharacterConfig::default()),
                sf_char("Newchar", "f2.sfgame.net", CharacterConfig::default()),
            ],
        );

        assert_eq!(config.accounts.len(), 1);
        let AccountConfig::SF {
            pw_hash,
            characters,
            ..
        } = &config.accounts[0]
        else {
            panic!("expected SF account");
        };
        assert_eq!(pw_hash.get(), "new");
        assert_eq!(characters.len(), 2);

        let alice = characters
            .iter()
            .find(|c| c.ident.name.eq_ignore_ascii_case("alice"))
            .unwrap();
        assert_eq!(alice.config.login, alice_config.login);
        assert_eq!(alice.config.auto_battle, alice_config.auto_battle);
        assert_eq!(alice.config.auto_lure, alice_config.auto_lure);

        let newchar = characters
            .iter()
            .find(|c| c.ident.name == "Newchar")
            .unwrap();
        assert!(!newchar.config.login);
        assert!(!newchar.config.auto_battle);
    }
    #[test]
    fn forget_account_removes_regular_and_sf_characters() {
        let mut config = Config::default();
        config.remember_regular_account(
            "alice".to_string(),
            PWHash::from_hash("hash-1".to_string()),
            "f1.sfgame.net".to_string(),
        );
        config.accounts.push(AccountConfig::SF {
            name: "master".to_string(),
            pw_hash: PWHash::from_hash("hash-2".to_string()),
            characters: vec![
                sf_char(
                    "bob",
                    "https://f1.sfgame.net",
                    CharacterConfig::default(),
                ),
                sf_char(
                    "carol",
                    "https://f1.sfgame.net",
                    CharacterConfig::default(),
                ),
            ],
        });
        let server_id = ServerIdent::new("f1.sfgame.net").id;

        assert!(config.forget_account(" ALICE ", server_id));
        assert!(config.get_char_conf("alice", server_id).is_none());
        assert!(!config.forget_account("alice", server_id));

        assert!(config.forget_account("bob", server_id));
        assert!(config.get_char_conf("bob", server_id).is_none());
        assert!(config.get_char_conf("carol", server_id).is_some());
        assert!(config.forget_account("carol", server_id));
        assert!(config.accounts.is_empty());
    }

}
