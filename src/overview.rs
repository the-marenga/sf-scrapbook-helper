use std::collections::HashSet;

use crate::{
    AccountIdent, ServerID,
    backend::{ImportEntry, ImportID},
    config::{AccountConfig, CharacterConfig, Config},
    login::LoginState,
    server::{ServerIdent, Servers},
};

#[derive(Default, Debug)]
pub struct OverviewState {
    pub selected: HashSet<AccountIdent>,
    pub action: Option<ActionSelection>,
    pub offline_action: Option<OfflineKey>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ActionSelection {
    Multi,
    Character(AccountIdent),
}

#[derive(Debug, Clone, Copy)]
pub enum OverviewAction {
    Logout,
    Forget,
    AutoBattle(bool),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OfflineKey {
    Saved {
        server_id: ServerID,
        server_url: String,
        name: String,
    },
    Pending(ImportID),
}

#[derive(Debug, Clone)]
pub struct SavedAccount {
    pub server_id: ServerID,
    pub server_url: String,
    pub name: String,
    pub config: CharacterConfig,
}

impl SavedAccount {
    pub fn key(&self) -> OfflineKey {
        OfflineKey::Saved {
            server_id: self.server_id,
            server_url: self.server_url.clone(),
            name: self.name.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum OverviewEntry {
    Active(AccountIdent),
    Saved(SavedAccount),
    Pending(ImportEntry),
}

/// Merges active sessions, saved configs, and pending SSO imports into one
/// deduplicated overview list. Active wins over saved, which wins over pending.
pub fn build_entries(
    servers: &Servers,
    config: &Config,
    login_state: &LoginState,
) -> Vec<OverviewEntry> {
    let mut entries = Vec::new();
    let mut active_keys: HashSet<(ServerID, String)> = HashSet::new();
    for server in servers.0.values() {
        for account in server.accounts.values() {
            active_keys.insert((
                server.ident.id,
                account.name.trim().to_lowercase(),
            ));
            entries.push(OverviewEntry::Active(account.ident));
        }
    }

    let mut saved_keys: HashSet<(ServerID, String)> = HashSet::new();
    for account in &config.accounts {
        match account {
            AccountConfig::Regular {
                name,
                server,
                config,
                ..
            } => {
                let server_id = ServerIdent::new(server).id;
                let key = (server_id, name.trim().to_lowercase());
                if !active_keys.contains(&key) && saved_keys.insert(key) {
                    entries.push(OverviewEntry::Saved(SavedAccount {
                        server_id,
                        server_url: server.clone(),
                        name: name.clone(),
                        config: config.clone(),
                    }));
                }
            }
            AccountConfig::SF { characters, .. } => {
                for character in characters {
                    let server_id =
                        ServerIdent::new(&character.ident.server).id;
                    let key = (
                        server_id,
                        character.ident.name.trim().to_lowercase(),
                    );
                    if !active_keys.contains(&key) && saved_keys.insert(key) {
                        entries.push(OverviewEntry::Saved(SavedAccount {
                            server_id,
                            server_url: character.ident.server.clone(),
                            name: character.ident.name.clone(),
                            config: character.config.clone(),
                        }));
                    }
                }
            }
        }
    }

    let mut pending_keys: HashSet<(ServerID, String)> = HashSet::new();
    for entry in &login_state.import_que {
        let server_id = ServerIdent::new(&entry.ident.server).id;
        let key = (server_id, entry.ident.name.trim().to_lowercase());
        if !active_keys.contains(&key)
            && !saved_keys.contains(&key)
            && pending_keys.insert(key)
        {
            entries.push(OverviewEntry::Pending(entry.clone()));
        }
    }

    entries.sort_by_key(|entry| match entry {
        OverviewEntry::Active(ident) => {
            let (server, account) =
                servers.get_ident(ident).expect("active account");
            (
                ServerIdent::new(&server.ident.url).ident,
                account.name.to_lowercase(),
            )
        }
        OverviewEntry::Saved(saved) => (
            ServerIdent::new(&saved.server_url).ident,
            saved.name.to_lowercase(),
        ),
        OverviewEntry::Pending(pending) => (
            ServerIdent::new(&pending.ident.server).ident,
            pending.ident.name.to_lowercase(),
        ),
    });
    entries
}


#[cfg(test)]
mod tests {
    use super::*;
    use sf_api::session::{PWHash, ServerConnection};

    use crate::{
        backend::{ImportEntry, ImportID},
        config::{AccountConfig, CharacterConfig, SFAccCharacter, SFCharIdent},
        domain::ids::AccountID,
        login::{LoginState, LoginType, SSOStatus},
        player::AccountInfo,
        server::ServerIdent,
    };

    fn login_state() -> LoginState {
        LoginState {
            login_typ: LoginType::Regular,
            name: String::new(),
            password: String::new(),
            server: String::new(),
            remember_me: false,
            error: None,
            active_sso: vec![],
            import_que: vec![],
            pending_sf_import: None,
            google_sso: SSOStatus::Initializing,
            steam_sso: SSOStatus::Initializing,
        }
    }

    fn char_ident(name: &str) -> SFCharIdent {
        SFCharIdent {
            name: name.to_string(),
            server: "https://f1.sfgame.net".to_string(),
        }
    }

    #[test]
    fn merges_and_deduplicates_active_saved_and_pending_accounts() {
        let mut config = Config::default();
        config.accounts.push(AccountConfig::Regular {
            name: "alice".to_string(),
            pw_hash: PWHash::from_hash("hash".to_string()),
            server: "f1.sfgame.net".to_string(),
            config: CharacterConfig::default(),
        });
        config.accounts.push(AccountConfig::SF {
            name: "master".to_string(),
            pw_hash: PWHash::from_hash("hash2".to_string()),
            characters: vec![SFAccCharacter {
                ident: char_ident("bob"),
                config: CharacterConfig::default(),
            }],
        });

        let server_ident = ServerIdent::new("https://f1.sfgame.net");
        let mut servers = Servers::default();
        let server = servers.get_or_insert_default(
            server_ident.clone(),
            ServerConnection::new("f1.sfgame.net").unwrap(),
        );
        let ident = AccountIdent {
            server_id: server_ident.id,
            account: AccountID::new(),
        };
        server
            .accounts
            .insert(ident.account, AccountInfo::new("Alice", ident));

        let mut state = login_state();
        // Duplicate of saved "bob" must not create a pending row.
        state.import_que.push(ImportEntry {
            id: ImportID(1),
            ident: char_ident("bob"),
        });
        state.import_que.push(ImportEntry {
            id: ImportID(2),
            ident: char_ident("carol"),
        });
        state.import_que.push(ImportEntry {
            id: ImportID(3),
            ident: char_ident("carol"),
        });

        let entries = build_entries(&servers, &config, &state);
        assert_eq!(entries.len(), 3);

        assert!(matches!(
            &entries[0],
            OverviewEntry::Active(found) if *found == ident
        ));
        match &entries[1] {
            OverviewEntry::Saved(saved) => {
                assert_eq!(saved.name, "bob");
                assert_eq!(saved.server_id, server_ident.id);
            }
            other => panic!("expected saved bob, got {other:?}"),
        }
        match &entries[2] {
            OverviewEntry::Pending(pending) => {
                assert_eq!(pending.name(), "carol");
            }
            other => panic!("expected pending carol, got {other:?}"),
        }
    }
}
