use std::{collections::HashMap, hash::Hasher};

use sf_api::session::ServerConnection;

use crate::{
    domain::{
        ids::{AccountID, AccountIdent, ServerID},
        summary::CrawlView,
    },
    player::AccountInfo,
};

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
    pub accounts: HashMap<AccountID, AccountInfo, ahash::RandomState>,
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
        let mut hasher = ahash::AHasher::default();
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
pub struct Servers(pub HashMap<ServerID, ServerInfo, ahash::RandomState>);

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
