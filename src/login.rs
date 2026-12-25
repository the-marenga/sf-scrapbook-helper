use iced::{
    Alignment, Element, Length, Renderer, Theme,
    widget::{
        self, button, checkbox, column, container, row, space, text, text_input,
    },
};
use sf_api::session::ServerConnection;

use crate::{
    AccountID, AccountIdent, AccountInfo, AccountPage, View,
    backend::{ImportEntry, ImportID},
    config::{AccountConfig, SFCharIdent},
    get_server_code,
    message::{LoginMessage, Message, OverviewMessage, SystemMessage},
    server::{ServerIdent, Servers},
    top_bar,
};

pub struct LoginState {
    pub login_typ: LoginType,
    pub name: String,
    pub password: String,
    pub server: String,
    pub remember_me: bool,
    pub error: Option<String>,
    pub active_sso: Vec<SSOLogin>,
    pub import_que: Vec<ImportEntry>,
    pub google_sso: SSOStatus,
    pub steam_sso: SSOStatus,
}

#[derive(Debug, Clone)]
pub enum SSOStatus {
    Waiting { url: String },
    Initializing,
}

#[derive(Debug)]
pub struct SSOLogin {
    pub ident: SSOIdent,
    pub status: SSOLoginStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SSOIdent {
    SF(String),
    Google(String),
    Steam(String),
}

#[derive(Debug)]
pub enum SSOLoginStatus {
    Loading,
    Success,
}

impl LoginState {
    /// Find the queued import entry matching a character identity (stable
    /// identity rather than queue position).
    pub fn import_id_for(&self, ident: &SFCharIdent) -> Option<ImportID> {
        let i_name = ident.name.trim().to_lowercase();
        let i_server = ServerIdent::new(&ident.server);
        self.import_que
            .iter()
            .find(|entry| {
                let server = ServerIdent::new(&entry.ident.server);
                let name = entry.ident.name.trim().to_lowercase();
                server == i_server && name == i_name
            })
            .map(|entry| entry.id)
    }

    /// Remove the UI metadata for a queued import session.
    pub fn take_import_entry(&mut self, id: ImportID) -> Option<ImportEntry> {
        let pos = self.import_que.iter().position(|entry| entry.id == id)?;
        Some(self.import_que.remove(pos))
    }

    pub fn view(
        &self,
        accounts: &[AccountConfig],
        has_active: bool,
    ) -> Element<'_, Message> {
        let login_type_button = |label, filter, current_filter| {
            let label: widget::text::Text<'_, Theme, Renderer> = text(label);
            let button = button(label).style(if filter == current_filter {
                button::primary
            } else {
                button::secondary
            });
            button
                .on_press(Message::Login(LoginMessage::LoginViewChanged(
                    filter,
                )))
                .padding(4)
        };

        let mut login_selection = row![
            login_type_button("Regular", LoginType::Regular, self.login_typ),
            login_type_button(
                "S&F Account",
                LoginType::SFAccount,
                self.login_typ
            ),
            login_type_button("Steam", LoginType::Steam, self.login_typ),
            login_type_button("Google", LoginType::Google, self.login_typ),
        ]
        .align_y(Alignment::Center)
        .spacing(10);

        if !accounts.is_empty() {
            login_selection = login_selection.push(login_type_button(
                "Saved",
                LoginType::Saved,
                self.login_typ,
            ))
        }

        if !self.active_sso.is_empty() {
            login_selection = login_selection.push(login_type_button(
                "SSO",
                LoginType::SSOAccounts,
                self.login_typ,
            ))
        }

        if !self.import_que.is_empty() {
            login_selection = login_selection.push(login_type_button(
                "SSO Chars",
                LoginType::SSOChars,
                self.login_typ,
            ))
        }

        let top_bar = top_bar(
            login_selection.into(),
            if has_active {
                Some(Message::Overview(OverviewMessage::ViewOverview))
            } else {
                None
            },
        );

        let current_login = match self.login_typ {
            LoginType::SFAccount => {
                let title = text("S&F Account Login").size(20);
                let name_input =
                    text_input("Username", &self.name).on_input(|v| {
                        Message::Login(LoginMessage::LoginNameInputChange(v))
                    });

                let pw_input = text_input("Password", &self.password)
                    .on_input(|v| {
                        Message::Login(LoginMessage::LoginPWInputChange(v))
                    })
                    .on_submit(Message::Login(LoginMessage::LoginSFSubmit))
                    .secure(true);

                let sso_login_button = button("Login")
                    .on_press(Message::Login(LoginMessage::LoginSFSubmit))
                    .padding(4);

                let remember_me = checkbox(self.remember_me)
                    .label("Remember me")
                    .on_toggle(|v| Message::Login(LoginMessage::RememberMe(v)));
                let options_row = row!(remember_me)
                    .width(Length::Fill)
                    .align_y(Alignment::Start);
                let error_msg = row!(
                    space::horizontal(),
                    text(
                        self.error
                            .as_ref()
                            .map(|a| format!("Error: {a}"))
                            .unwrap_or_default()
                    ),
                    space::horizontal()
                )
                .width(Length::Fill)
                .align_y(Alignment::Center);

                column![
                    title, name_input, pw_input, options_row, sso_login_button,
                    error_msg
                ]
            }
            LoginType::Regular => {
                let title: widget::text::Text<'_, Theme, Renderer> =
                    text("Login").size(20);
                let name_input =
                    text_input("Username", &self.name).on_input(|v| {
                        Message::Login(LoginMessage::LoginNameInputChange(v))
                    });
                let pw_input = text_input("Password", &self.password)
                    .on_input(|v| {
                        Message::Login(LoginMessage::LoginPWInputChange(v))
                    })
                    .on_submit(Message::Login(LoginMessage::LoginRegularSubmit))
                    .secure(true);
                let server_input = text_input("f1.sfgame.net", &self.server)
                    .on_input(|v| {
                        Message::Login(LoginMessage::LoginServerChange(v))
                    })
                    .on_submit(Message::Login(
                        LoginMessage::LoginRegularSubmit,
                    ));
                let regular_login_button = button("Login")
                    .on_press(Message::Login(LoginMessage::LoginRegularSubmit))
                    .padding(4);

                let remember_me = checkbox(self.remember_me)
                    .label("Remember me")
                    .on_toggle(|v| Message::Login(LoginMessage::RememberMe(v)));
                let options_row = row!(remember_me)
                    .width(Length::Fill)
                    .align_y(Alignment::Start);

                column![
                    title, name_input, pw_input, server_input, options_row,
                    regular_login_button
                ]
            }
            LoginType::Steam => {
                let title: widget::text::Text<'_, Theme, Renderer> =
                    text("Steam").size(20);

                let info: Element<Message> = match &self.steam_sso {
                    SSOStatus::Waiting { url } => button(text("Login"))
                        .on_press(Message::System(SystemMessage::OpenLink(
                            url.to_string(),
                        )))
                        .into(),
                    _ => text("Waiting...").into(),
                };

                let info = container(info).padding(20);
                column!(title, info)
            }
            LoginType::Google => {
                let title: widget::text::Text<'_, Theme, Renderer> =
                    text("Google").size(20);

                let info: Element<Message> = match &self.google_sso {
                    SSOStatus::Waiting { url } => button(text("Login"))
                        .on_press(Message::System(SystemMessage::OpenLink(
                            url.to_string(),
                        )))
                        .into(),
                    _ => text("Waiting...").into(),
                };

                let info = container(info).padding(20);
                column!(title, info)
            }
            LoginType::Saved => {
                let title: widget::text::Text<'_, Theme, Renderer> =
                    text("Accounts").size(20);

                let mut accounts_col =
                    column!().spacing(10).width(Length::Fill).padding(20);

                for acc in accounts {
                    match &acc {
                        AccountConfig::Regular { name, server, .. } => {
                            let login_msg =
                                Message::Login(LoginMessage::Login {
                                    account: acc.clone(),
                                    auto_login: false,
                                });

                            // TODO: Make sure they can not login twice

                            let server_ident = get_server_code(server);

                            let button = button(
                                row!(
                                    text(
                                        titlecase::titlecase(name).to_string()
                                    ),
                                    space::horizontal(),
                                    text(server_ident)
                                )
                                .width(Length::Fill),
                            )
                            .on_press(login_msg)
                            .width(Length::Fill);
                            accounts_col = accounts_col.push(button);
                        }
                        AccountConfig::SF { name, .. } => {
                            let login_msg =
                                Message::Login(LoginMessage::Login {
                                    account: acc.clone(),
                                    auto_login: false,
                                });

                            let button = button(
                                row!(
                                    text(
                                        titlecase::titlecase(name).to_string()
                                    ),
                                    space::horizontal(),
                                    text("SF")
                                )
                                .width(Length::Fill),
                            )
                            .on_press(login_msg)
                            .style(button::success)
                            .width(Length::Fill);
                            accounts_col = accounts_col.push(button);
                        }
                    };
                }

                let scroll = widget::scrollable(accounts_col);

                column!(title, scroll)
            }
            LoginType::SSOAccounts => {
                let title: widget::text::Text<'_, Theme, Renderer> =
                    text("SSO Accounts").size(20);

                let mut col = column!()
                    .padding(20)
                    .spacing(10)
                    .width(Length::Fixed(400.0))
                    .align_x(Alignment::Center);

                for active in &self.active_sso {
                    let button = button(
                        row!(
                            text(
                                titlecase::titlecase(match &active.ident {
                                    SSOIdent::SF(name)
                                    | SSOIdent::Google(name)
                                    | SSOIdent::Steam(name) => name.as_str(),
                                })
                                .to_string()
                            ),
                            space::horizontal(),
                            text(match active.status {
                                SSOLoginStatus::Loading => "Loading..",
                                SSOLoginStatus::Success => "",
                            })
                        )
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .style(match active.status {
                        SSOLoginStatus::Loading => button::secondary,
                        SSOLoginStatus::Success => button::success,
                    })
                    .on_press_maybe(match active.status {
                        SSOLoginStatus::Loading => None,
                        SSOLoginStatus::Success => Some(Message::Login(
                            LoginMessage::LoginViewChanged(LoginType::SSOChars),
                        )),
                    });

                    col = col.push(button);
                }
                column!(title, widget::scrollable(col))
            }
            LoginType::SSOChars => {
                let title: widget::text::Text<'_, Theme, Renderer> =
                    text("SSO Characters").size(20);

                let mut col = column!()
                    .padding(20)
                    .spacing(10)
                    .width(Length::Fixed(400.0))
                    .align_x(Alignment::Center);

                for active in &self.import_que {
                    let ident = get_server_code(&active.ident.server);
                    let name = active.name().to_string();

                    let button = button(
                        row!(
                            text(
                                titlecase::titlecase(name.as_str()).to_string()
                            ),
                            space::horizontal(),
                            text(ident)
                        )
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .on_press(Message::Login(
                        LoginMessage::SSOImport { id: active.id },
                    ));

                    col = col.push(button);
                }
                column!(title, widget::scrollable(col))
            }
        };

        let col = current_login
            .padding(20)
            .spacing(10)
            .width(Length::Fixed(400.0))
            .height(Length::Fill)
            .align_x(Alignment::Center);

        let col_container = container(col).align_y(Alignment::Center);

        column!(top_bar, col_container)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .spacing(50)
            .into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Copy)]
pub enum LoginType {
    Regular,
    SFAccount,
    Steam,
    Google,
    Saved,
    SSOAccounts,
    SSOChars,
}

pub struct LoginTarget {
    pub ident: AccountIdent,
    pub server_id: crate::ServerID,
    pub server_url: String,
    pub username: String,
    pub name: String,
}

/// Create the server/account snapshot placeholder for a login and update the
/// view. Returns `None` when the input is invalid or the account is already
/// logged in (in which case the existing account view is selected).
pub fn prepare_login(
    login_state: &mut LoginState,
    servers: &mut Servers,
    view: &mut View,
    name: &str,
    server: &str,
    auto_login: bool,
) -> Option<LoginTarget> {
    let server = server.trim();
    let Some(connection) = ServerConnection::new(server) else {
        login_state.error = Some("Invalid Server URL".to_string());
        return None;
    };
    let server_ident = ServerIdent::new(server);
    let username = name.trim().to_string();
    let name: String =
        username.chars().map(|c| c.to_ascii_lowercase()).collect();

    let account_id = AccountID::new();
    let ident = AccountIdent {
        server_id: server_ident.id,
        account: account_id,
    };
    let info = AccountInfo::new(&name, ident);
    let server_entry =
        servers.get_or_insert_default(server_ident.clone(), connection);

    if let Some(existing) =
        server_entry.accounts.values().find(|a| a.name == name)
    {
        *view = View::Account {
            ident: existing.ident,
            page: AccountPage::Scrapbook,
        };
        return None;
    }
    if !auto_login {
        *view = View::Account {
            ident,
            page: AccountPage::Scrapbook,
        };
    }
    server_entry.accounts.insert(account_id, info);

    Some(LoginTarget {
        ident,
        server_id: server_ident.id,
        server_url: server_ident.url,
        username,
        name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_login_creates_placeholder_and_detects_duplicates() {
        let mut state = LoginState {
            login_typ: LoginType::Regular,
            name: String::new(),
            password: String::new(),
            server: String::new(),
            remember_me: false,
            error: None,
            active_sso: vec![],
            import_que: vec![],
            google_sso: SSOStatus::Initializing,
            steam_sso: SSOStatus::Initializing,
        };
        let mut servers = Servers::default();
        let mut view = View::Login;

        let target = prepare_login(
            &mut state, &mut servers, &mut view, " Alice ", "f1.sfgame.net",
            false,
        )
        .expect("new account");
        assert_eq!(target.name, "alice");
        assert_eq!(target.server_url, "f1.sfgame.net");
        assert!(
            matches!(view, View::Account { ident, .. } if ident == target.ident)
        );
        assert_eq!(
            servers
                .get_ident(&target.ident)
                .expect("placeholder snapshot")
                .1
                .name,
            "alice"
        );

        // Logging in the same account again selects the existing snapshot.
        let duplicate = prepare_login(
            &mut state, &mut servers, &mut view, "alice", "f1.sfgame.net",
            false,
        );
        assert!(duplicate.is_none());

        let invalid = prepare_login(
            &mut state, &mut servers, &mut view, "bob", "not a valid url",
            false,
        );
        assert!(invalid.is_none());
        assert!(state.error.is_some());
    }

    #[test]
    fn import_metadata_is_looked_up_by_identity_and_id() {
        let mut state = LoginState {
            login_typ: LoginType::Regular,
            name: String::new(),
            password: String::new(),
            server: String::new(),
            remember_me: false,
            error: None,
            active_sso: vec![],
            import_que: vec![
                ImportEntry {
                    id: ImportID(1),
                    ident: SFCharIdent {
                        name: "Alice".to_string(),
                        server: "https://f1.sfgame.net".to_string(),
                    },
                },
                ImportEntry {
                    id: ImportID(2),
                    ident: SFCharIdent {
                        name: "Bob".to_string(),
                        server: "https://f1.sfgame.net".to_string(),
                    },
                },
            ],
            google_sso: SSOStatus::Initializing,
            steam_sso: SSOStatus::Initializing,
        };

        let id = state
            .import_id_for(&SFCharIdent {
                name: " alice ".to_string(),
                server: "F1.SFGAME.NET".to_string(),
            })
            .unwrap();
        assert_eq!(id, ImportID(1));
        let entry = state.take_import_entry(id).unwrap();
        assert_eq!(entry.name(), "Alice");
        assert_eq!(state.import_que.len(), 1);
        assert_eq!(state.import_que[0].name(), "Bob");
        assert!(state.take_import_entry(id).is_none());
    }
}
