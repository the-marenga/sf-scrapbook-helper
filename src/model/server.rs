use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

use sf_api::session::ServerConnection;

use crate::core::summary::CrawlView;
use crate::model::ids::{AccountID, AccountIdent, ServerID};
use crate::model::player::AccountInfo;

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum CrawlingStatus {
    Waiting,
    Restoring,
    CrawlingFailed(String),
    Crawling { view: CrawlView },
}

pub struct ServerInfo {
    pub ident: ServerIdent,
    pub accounts: HashMap<AccountID, AccountInfo, foldhash::fast::RandomState>,
    pub crawling: CrawlingStatus,
    pub connection: ServerConnection,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerIdent {
    pub id: ServerID,
    pub url: String,
    pub ident: String,
}

impl ServerIdent {
    pub fn new(url: &str) -> Self {
        let url = url.trim_start_matches("https:");
        let url: String = url
            .chars()
            .map(|a| a.to_ascii_lowercase())
            .filter(|a| *a != '/')
            .collect();
        let ident: String =
            url.chars().filter(|a| a.is_alphanumeric()).collect();
        let mut hasher = foldhash::fast::FixedState::default().build_hasher();
        hasher.write(ident.as_bytes());
        let id = hasher.finish();
        ServerIdent {
            id: ServerID(id),
            url,
            ident,
        }
    }
}

#[derive(Default)]
pub struct Servers(
    pub HashMap<ServerID, ServerInfo, foldhash::fast::RandomState>,
);

impl Servers {
    pub fn get_or_insert_default(
        &mut self,
        server_ident: ServerIdent,
        connection: ServerConnection,
    ) -> &mut ServerInfo {
        self.0.entry(server_ident.id).or_insert_with(|| ServerInfo {
            ident: server_ident.clone(),
            accounts: Default::default(),
            crawling: CrawlingStatus::Waiting,
            connection,
        })
    }

    pub fn get_ident(
        &self,
        ident: &AccountIdent,
    ) -> Option<(&ServerInfo, &AccountInfo)> {
        let server = self.0.get(&ident.server_id)?;
        let account = server.accounts.get(&ident.account)?;
        Some((server, account))
    }

    pub fn get(&self, id: &ServerID) -> Option<&ServerInfo> {
        self.0.get(id)
    }

    pub fn get_mut(&mut self, id: &ServerID) -> Option<&mut ServerInfo> {
        self.0.get_mut(id)
    }

    /// Find an active account on `server_id` matching `name` (trimmed,
    /// case-insensitive).
    pub fn find_account_by_name(
        &self,
        server_id: &ServerID,
        name: &str,
    ) -> Option<AccountIdent> {
        let name = name.trim();
        self.0
            .get(server_id)?
            .accounts
            .values()
            .find_map(|account| {
                account
                    .name
                    .trim()
                    .eq_ignore_ascii_case(name)
                    .then_some(account.ident)
            })
    }
}

pub fn get_server_code(server: &str) -> String {
    let lower = server.trim().to_ascii_lowercase();
    let host = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let host = host.split('/').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    let labels: Vec<&str> = host
        .trim_matches('.')
        .split('.')
        .filter(|label| !label.is_empty())
        .collect();
    let Some(&label) = labels.first() else {
        return String::new();
    };
    let tld = labels.last().copied().unwrap_or("");

    // Country servers like s10.sfgame.eu -> EU10 (s1.sfgame.de -> DE1).
    if tld != "net"
        && tld.len() <= 3
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && let Some(number) = label.strip_prefix('s')
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
    {
        return format!("{}{number}", tld.to_ascii_uppercase());
    }

    // Numbered server codes like f21, am1, w54.
    if label.chars().any(|c| c.is_ascii_digit()) {
        return label.to_ascii_uppercase();
    }

    // Named servers get a compact three-letter code: gnarogrim -> GNA.
    label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase()
}
