use iced::Task;

use super::{LoginMessage, Message as AppMessage};
use crate::{
    AccountIdent, Config, ServerID, Servers, View,
    backend::{Command, RuntimeHandle, crawler::CrawlCommand},
    login::LoginState,
    overview::{
        BulkSetting, BulkSettingsDraft, OverviewState, RowKey, RowKind,
        SortColumn, SortOrder, SortSpec, TriChange, build_rows, row_config,
    },
    server::{CrawlingStatus, ServerIdent},
};

#[derive(Debug, Clone)]
pub enum Message {
    ViewOverview,
    SetOverviewSelected { keys: Vec<RowKey>, val: bool },
    ClearSelection,
    SearchChanged(String),
    SortBy(SortColumn),
    SetHovered { key: RowKey, hovered: bool },
    OpenSavedConfig {
        server_id: ServerID,
        server_url: String,
        name: String,
    },
    BatchLogin,
    BatchLogout,
    BatchForget,
    OpenAccountSettings,
    CloseAccountSettings,
    SetBulkSetting {
        setting: BulkSetting,
        change: TriChange,
    },
    ApplyAccountSettings,
    ForgetSaved {
        server_id: ServerID,
        name: String,
    },
    RemoveAccount { ident: AccountIdent },
    ForgetAccount { ident: AccountIdent },
}

pub fn update(
    state: &mut OverviewState,
    view: &mut View,
    servers: &mut Servers,
    config: &mut Config,
    login_state: &mut LoginState,
    rt: &RuntimeHandle,
    message: Message,
) -> Task<AppMessage> {
    if !state.selected.is_empty() || state.hovered.is_some() {
        let existing: Vec<RowKey> = build_rows(servers, config, login_state)
            .into_iter()
            .map(|row| row.key)
            .collect();
        let selected_before = state.selected.len();
        state.selected.retain(|key| existing.contains(key));
        if state.selected.len() != selected_before {
            state.settings_draft = None;
        }
        if state
            .hovered
            .as_ref()
            .is_some_and(|key| !existing.contains(key))
        {
            state.hovered = None;
        }
    }
    match message {
        Message::ViewOverview => {
            *state = OverviewState::default();
            *view = View::Overview;
        }
        Message::SetOverviewSelected { keys, val } => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.confirm_batch_forget = false;
            state.settings_draft = None;
            if val {
                state.selected.extend(keys);
            } else {
                for key in keys {
                    state.selected.remove(&key);
                }
            }
        }
        Message::ClearSelection => {
            state.selected.clear();
            state.confirm_batch_forget = false;
            state.settings_draft = None;
        }
        Message::SearchChanged(query) => {
            state.search = query;
            state.confirm_batch_forget = false;
        }
        Message::SortBy(column) => {
            state.sort = match state.sort {
                Some(current) if current.column == column => {
                    match current.order {
                        SortOrder::Ascending => Some(SortSpec {
                            column,
                            order: SortOrder::Descending,
                        }),
                        SortOrder::Descending => None,
                    }
                }
                _ => Some(SortSpec {
                    column,
                    order: SortOrder::Ascending,
                }),
            };
            state.confirm_batch_forget = false;
        }
        Message::SetHovered { key, hovered } => {
            if hovered {
                state.confirm_batch_forget = false;
                state.hovered = Some(key);
            } else if state.hovered.as_ref() == Some(&key) {
                state.hovered = None;
            }
        }
        Message::OpenSavedConfig {
            server_id,
            server_url,
            name,
        } => {
            state.confirm_batch_forget = false;
            state.hovered = None;
            *view = View::SavedConfig {
                server_id,
                server_url,
                name,
            };
        }
        Message::BatchLogin => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.confirm_batch_forget = false;
            state.settings_draft = None;

            let all_rows = build_rows(servers, config, login_state);
            let targets: Vec<_> = all_rows
                .into_iter()
                .filter(|row| {
                    state.selected.contains(&row.key) && !row.online
                })
                .collect();
            if targets.is_empty() {
                return Task::none();
            }
            state.selected.clear();
            let tasks = targets.into_iter().filter_map(|row| match row.kind {
                RowKind::Saved(saved) => Some(Task::done(
                    AppMessage::Login(LoginMessage::LoginSaved {
                        server_id: saved.server_id,
                        name: saved.name,
                    }),
                )),
                RowKind::Pending(pending) => Some(Task::done(
                    AppMessage::Login(LoginMessage::SSOImport {
                        id: pending.id,
                    }),
                )),
                RowKind::Active(_) => None,
            });
            return Task::batch(tasks);
        }
        Message::BatchLogout => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.confirm_batch_forget = false;
            state.settings_draft = None;

            let all_rows = build_rows(servers, config, login_state);
            let targets: Vec<AccountIdent> = all_rows
                .iter()
                .filter(|row| {
                    state.selected.contains(&row.key) && row.online
                })
                .filter_map(|row| match row.kind {
                    RowKind::Active(ident) => Some(ident),
                    _ => None,
                })
                .collect();
            if targets.is_empty() {
                return Task::none();
            }
            state.selected.clear();
            return Task::batch(targets.into_iter().map(|ident| {
                Task::done(AppMessage::Overview(Message::RemoveAccount {
                    ident,
                }))
            }));
        }
        Message::BatchForget => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.settings_draft = None;
            let all_rows = build_rows(servers, config, login_state);
            let selected_rows: Vec<RowKey> = all_rows
                .into_iter()
                .filter(|row| state.selected.contains(&row.key))
                .map(|row| row.key)
                .collect();
            if selected_rows.is_empty() {
                state.confirm_batch_forget = false;
                return Task::none();
            }
            if !state.confirm_batch_forget {
                state.confirm_batch_forget = true;
                return Task::none();
            }
            state.confirm_batch_forget = false;
            state.selected.clear();
            let tasks = selected_rows.into_iter().map(|key| match key {
                RowKey::Active(ident) => Task::done(
                    AppMessage::Overview(Message::ForgetAccount { ident }),
                ),
                RowKey::Saved { server_id, name, .. } => Task::done(
                    AppMessage::Overview(Message::ForgetSaved {
                        server_id,
                        name,
                    }),
                ),
                RowKey::Pending(id) => Task::done(AppMessage::Login(
                    LoginMessage::DiscardImport { id },
                )),
            });
            return Task::batch(tasks);
        }
        Message::OpenAccountSettings => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.confirm_batch_forget = false;
            let rows = build_rows(servers, config, login_state);
            let has_eligible = rows.iter().any(|row| {
                state.selected.contains(&row.key)
                    && row_config(row, config).is_some()
            });
            if has_eligible {
                state.settings_draft =
                    Some(BulkSettingsDraft::default());
                *view = View::AccountSettings;
            }
        }
        Message::CloseAccountSettings => {
            state.settings_draft = None;
            *view = View::Overview;
        }
        Message::SetBulkSetting { setting, change } => {
            if let Some(draft) = &mut state.settings_draft {
                draft.choose(setting, change);
            }
        }
        Message::ApplyAccountSettings => {
            if !matches!(view, View::AccountSettings | View::Overview) {
                return Task::none();
            }
            let Some(draft) = state.settings_draft.take() else {
                return Task::none();
            };
            if !draft.is_dirty() {
                state.settings_draft = Some(draft);
                return Task::none();
            }
            let rows = build_rows(servers, config, login_state);
            let targets: Vec<(String, ServerID)> = rows
                .iter()
                .filter(|row| {
                    state.selected.contains(&row.key)
                        && row_config(row, config).is_some()
                })
                .map(|row| {
                    (
                        row.name.clone(),
                        ServerIdent::new(&row.server_url).id,
                    )
                })
                .collect();
            if targets.is_empty() {
                return Task::none();
            }
            let battle = draft.auto_battle.desired();
            let lure = draft.auto_lure.desired();
            let login = draft.login.desired();
            for (name, server_id) in targets {
                let Some(char_config) =
                    config.get_char_conf_mut(&name, server_id)
                else {
                    continue;
                };
                if let Some(value) = login {
                    char_config.login = value;
                }
                if let Some(value) = battle {
                    char_config.auto_battle = value;
                }
                if let Some(value) = lure {
                    char_config.auto_lure = value;
                }
                if battle.is_some() || lure.is_some() {
                    rt.send(Command::SetPreferenceByName {
                        server: server_id,
                        name,
                        auto_battle: battle,
                        auto_lure: lure,
                    });
                }
            }
            config.save();
            state.selected.clear();
            state.confirm_batch_forget = false;
            state.settings_draft = None;
            *view = View::Overview;
        }
        Message::ForgetSaved { server_id, name } => {
            forget_saved(config, server_id, &name);
            state.confirm_batch_forget = false;
        }
        Message::RemoveAccount { ident } => {
            remove_active_account(state, view, servers, rt, ident);
        }
        Message::ForgetAccount { ident } => {
            forget_active(state, view, servers, config, rt, ident);
        }
    }
    Task::none()
}

fn forget_saved(config: &mut Config, server_id: ServerID, name: &str) {
    if config.forget_account(name, server_id) {
        config.save();
    }
}

fn forget_active(
    state: &mut OverviewState,
    view: &mut View,
    servers: &mut Servers,
    config: &mut Config,
    rt: &RuntimeHandle,
    ident: AccountIdent,
) {
    if let Some((server, player)) = servers.get_ident(&ident) {
        let name = player.name.clone();
        let server_id = server.ident.id;
        forget_saved(config, server_id, &name);
    }
    remove_active_account(state, view, servers, rt, ident);
}

fn remove_active_account(
    state: &mut OverviewState,
    view: &mut View,
    servers: &mut Servers,
    rt: &RuntimeHandle,
    ident: AccountIdent,
) {
    let Some(server) = servers.get_mut(&ident.server_id) else {
        return;
    };
    let removed = server.accounts.remove(&ident.account).is_some();
    if removed {
        rt.send(Command::RemoveAccount(ident));
    }
    if server.accounts.is_empty() {
        match &mut server.crawling {
            CrawlingStatus::Crawling { threads, .. } => {
                *threads = 0;
                rt.send(Command::Crawl {
                    server: ident.server_id,
                    command: CrawlCommand::SetThreads(0),
                });
            }
            CrawlingStatus::CrawlingFailed(_) => {
                server.crawling = CrawlingStatus::Waiting;
            }
            _ => {}
        }
    }

    state.selected.remove(&RowKey::Active(ident));
    state.hovered = None;
    state.confirm_batch_forget = false;
    if let View::Account { ident: current, .. } = view
        && *current == ident
    {
        *view = View::Overview;
    }
}
