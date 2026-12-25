use iced::Task;

use crate::{ui::OverviewAction, *};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    ViewOverview,
    SetOverviewSelected { ident: Vec<AccountIdent>, val: bool },
    SetAction(Option<ActionSelection>),
    MultiAction { action: OverviewAction },
    RemoveAccount { ident: AccountIdent },
}

impl Helper {
    pub(super) fn handle_overview(
        &mut self,
        message: Message,
    ) -> Task<AppMessage> {
        match message {
            Message::ViewOverview => {
                self.current_view = View::Overview {
                    selected: Default::default(),
                    action: Default::default(),
                };
            }
            Message::SetOverviewSelected { ident, val } => {
                let View::Overview { selected, action } =
                    &mut self.current_view
                else {
                    return Task::none();
                };
                *action = None;
                if val {
                    for v in ident {
                        selected.insert(v);
                    }
                } else {
                    for v in ident {
                        selected.remove(&v);
                    }
                }
            }
            Message::SetAction(a) => {
                let View::Overview { action, .. } = &mut self.current_view
                else {
                    return Task::none();
                };
                *action = a;
            }
            Message::MultiAction { action } => {
                let View::Overview {
                    action: ac,
                    selected,
                } = &mut self.current_view
                else {
                    return Task::none();
                };
                let targets = match ac {
                    Some(ActionSelection::Multi) => {
                        selected.iter().copied().collect()
                    }
                    Some(ActionSelection::Character(c)) => vec![*c],
                    None => return Task::none(),
                };

                *ac = None;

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
                let Some(server) = self.servers.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                if let Some(old) = server.accounts.remove(&ident.account)
                    && matches!(old.auth, PlayerAuth::SSO)
                    && let Ok(mut sl) = old.status.lock()
                    && let Some(session) = sl.take_session("Removing")
                {
                    self.login_state.import_que.push(*session);
                }
                if server.accounts.is_empty()
                    && let CrawlingStatus::Crawling { threads, .. } =
                        &mut server.crawling
                {
                    *threads = 0;
                }

                match &mut self.current_view {
                    View::Account { ident: current, .. }
                        if ident == *current =>
                    {
                        self.current_view = View::Login;
                    }
                    View::Overview { selected, action } => {
                        _ = selected.remove(&ident);
                        *action = None;
                    }
                    _ => {}
                }
            }
        }
        Task::none()
    }
}
