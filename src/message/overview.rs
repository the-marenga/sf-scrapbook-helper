use iced::Task;

use super::Message as AppMessage;
use crate::{
    AccountIdent, ActionSelection, Config, ServerID, Servers, View,
    backend::{Command, RuntimeHandle, crawler::CrawlCommand},
    overview::{OfflineKey, OverviewAction, OverviewState},
    server::CrawlingStatus,
};

#[derive(Debug, Clone)]
pub enum Message {
    ViewOverview,
    SetOverviewSelected { ident: Vec<AccountIdent>, val: bool },
    SetAction(Option<ActionSelection>),
    SetOfflineAction(Option<OfflineKey>),
    OpenSavedConfig {
        server_id: ServerID,
        server_url: String,
        name: String,
    },
    ForgetSaved {
        server_id: ServerID,
        name: String,
    },
    MultiAction { action: OverviewAction },
    RemoveAccount { ident: AccountIdent },
    ForgetAccount { ident: AccountIdent },
}

pub fn update(
    state: &mut OverviewState,
    view: &mut View,
    servers: &mut Servers,
    config: &mut Config,
    rt: &RuntimeHandle,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::ViewOverview => {
            *state = OverviewState::default();
            *view = View::Overview;
        }
        Message::SetOverviewSelected { ident, val } => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.action = None;
            state.offline_action = None;
            if val {
                for v in ident {
                    state.selected.insert(v);
                }
            } else {
                for v in ident {
                    state.selected.remove(&v);
                }
            }
        }
        Message::SetAction(a) => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.offline_action = None;
            state.action = a;
        }
        Message::SetOfflineAction(action) => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            state.action = None;
            state.offline_action = action;
        }
        Message::OpenSavedConfig {
            server_id,
            server_url,
            name,
        } => {
            state.offline_action = None;
            *view = View::SavedConfig {
                server_id,
                server_url,
                name,
            };
        }
        Message::ForgetSaved { server_id, name } => {
            if config.forget_account(&name, server_id) {
                config.save();
            }
            state.offline_action = None;
        }
        Message::MultiAction { action } => {
            if !matches!(view, View::Overview) {
                return Task::none();
            }
            let targets = match state.action {
                Some(ActionSelection::Multi) => {
                    state.selected.iter().copied().collect()
                }
                Some(ActionSelection::Character(c)) => vec![c],
                None => return Task::none(),
            };

            state.action = None;

            let messages = targets
                .into_iter()
                .map(|a| match action {
                    OverviewAction::Logout => {
                        AppMessage::Overview(Message::RemoveAccount {
                            ident: a,
                        })
                    }
                    OverviewAction::Forget => {
                        AppMessage::Overview(Message::ForgetAccount {
                            ident: a,
                        })
                    }
                    OverviewAction::AutoBattle(nv) => AppMessage::Account(
                        super::account::Message::AutoBattle {
                            ident: a,
                            state: nv,
                        },
                    ),
                })
                .map(|a| Task::perform(async {}, move |_| a));

            return Task::batch(messages);
        }
        Message::RemoveAccount { ident } => {
            remove_active_account(state, view, servers, rt, ident);
        }
        Message::ForgetAccount { ident } => {
            if let Some((server, player)) = servers.get_ident(&ident) {
                let name = player.name.clone();
                let server_id = server.ident.id;
                if config.forget_account(&name, server_id) {
                    config.save();
                }
            }
            remove_active_account(state, view, servers, rt, ident);
        }
    }
    Task::none()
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

    _ = state.selected.remove(&ident);
    state.action = None;
    state.offline_action = None;
    if let View::Account { ident: current, .. } = view
        && *current == ident
    {
        *view = View::Overview;
    }
}
