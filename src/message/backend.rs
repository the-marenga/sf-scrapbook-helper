use iced::Task;

use crate::{
    Config,
    backend::BackendEvent,
    login::LoginState,
    server::{CrawlingStatus, Servers},
    *,
};

pub fn update(
    servers: &mut Servers,
    config: &mut Config,
    login_state: &mut LoginState,
    event: BackendEvent,
) -> Task<Message> {
    match event {
        BackendEvent::AccountSnapshot(snapshot) => {
            let snapshot = *snapshot;
            let Some(server) = servers.get_mut(&snapshot.ident.server_id)
            else {
                return Task::none();
            };
            server.accounts.insert(snapshot.ident.account, snapshot);
        }
        BackendEvent::ImportEntryAdded(entry) => {
            if !login_state
                .import_que
                .iter()
                .any(|existing| existing.id == entry.id)
            {
                login_state.import_que.push(entry);
            }
        }
        BackendEvent::PreferenceChanged {
            ident,
            auto_battle,
            auto_lure,
        } => {
            let Some(server) = servers.get(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get(&ident.account) else {
                return Task::none();
            };
            let name = account.name.clone();
            let Some(char_config) =
                config.get_char_conf_mut(&name, ident.server_id)
            else {
                return Task::none();
            };
            if let Some(auto_battle) = auto_battle {
                char_config.auto_battle = auto_battle;
            }
            if let Some(auto_lure) = auto_lure {
                char_config.auto_lure = auto_lure;
            }
            config.save();
        }
        BackendEvent::CrawlThreadsChanged { server, threads } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling {
                threads: current, ..
            } = &mut server.crawling
            {
                *current = threads;
            }
        }
        BackendEvent::ClipboardText(text) => {
            return iced::clipboard::write(text);
        }
    }
    Task::none()
}
