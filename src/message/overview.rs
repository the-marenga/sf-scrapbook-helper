use iced::Task;

use crate::{
    AccountIdent, ActionSelection, CrawlingStatus, LoginState, PlayerAuth,
    Servers, View,
    overview::{OverviewAction, OverviewState},
};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    ViewOverview,
    SetOverviewSelected { ident: Vec<AccountIdent>, val: bool },
    SetAction(Option<ActionSelection>),
    MultiAction { action: OverviewAction },
    RemoveAccount { ident: AccountIdent },
}

pub fn update(
    state: &mut OverviewState,
    view: &mut View,
    servers: &mut Servers,
    login_state: &mut LoginState,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::ViewOverview => {
            *state = OverviewState::default();
            *view = View::Overview;
        }
        Message::SetOverviewSelected { ident, val } => {
            if !matches!(*view, View::Overview) {
                return Task::none();
            }
            state.action = None;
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
            if !matches!(*view, View::Overview) {
                return Task::none();
            }
            state.action = a;
        }
        Message::MultiAction { action } => {
            if !matches!(*view, View::Overview) {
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
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            if let Some(mut old) = server.accounts.remove(&ident.account)
                && matches!(old.auth, PlayerAuth::SSO)
                && let Some(session) = old.status.take_session("Removing")
            {
                login_state.import_que.push(*session);
            }
            if server.accounts.is_empty() {
                match &mut server.crawling {
                    CrawlingStatus::Crawling {
                        threads, crawler, ..
                    } => {
                        *threads = 0;
                        if let Some(handle) = crawler {
                            handle.set_threads(0);
                        }
                    }
                    CrawlingStatus::CrawlingFailed(_) => {
                        server.crawling = CrawlingStatus::Waiting;
                    }
                    _ => {}
                }
            }

            match *view {
                View::Account { ident: current, .. } if current == ident => {
                    *view = View::Login;
                }
                View::Overview => {
                    _ = state.selected.remove(&ident);
                    state.action = None;
                }
                _ => {}
            }
        }
    }
    Task::none()
}
