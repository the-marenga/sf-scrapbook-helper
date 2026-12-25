use std::{sync::atomic::AtomicU64, time::Duration};

use iced::{
    Alignment, Element, Length, Renderer, Task, Theme,
    futures::SinkExt,
    widget::{
        self, button, checkbox, column, container, row, space, text, text_input,
    },
};
use sf_api::{
    error::SFError,
    gamestate::GameState,
    session::{PWHash, ServerConnection, Session},
    sso::{SFAccount, SSOAuth, SSOProvider},
};
use tokio::time::sleep;

use crate::{
    AccountID, AccountIdent, AccountInfo, AccountPage, View,
    config::AccountConfig,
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
    pub import_que: Vec<Session>,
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

                for (pos, active) in self.import_que.iter().enumerate() {
                    let ident = get_server_code(active.server_url().as_str());

                    let button = button(
                        row!(
                            text(
                                titlecase::titlecase(active.username())
                                    .to_string()
                            ),
                            space::horizontal(),
                            text(ident)
                        )
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .on_press(Message::Login(LoginMessage::SSOImport { pos }));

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

pub fn sso_stream(
    provider: &SSOProvider,
) -> impl iced::futures::Stream<Item = Message> + Send + use<> {
    let provider = *provider;
    iced::stream::channel(16, async move |mut output| {
        sleep(Duration::from_millis(fastrand::u64(500..=1000))).await;
        let mut auth = match SSOAuth::new(provider).await {
            Ok(auth) => auth,
            Err(e) => {
                let _ = output
                    .send(Message::Login(LoginMessage::SSOAuthError {
                        _error: e.to_string(),
                    }))
                    .await;
                return;
            }
        };
        let _ = output
            .send(Message::Login(LoginMessage::SSOStatusUpdated {
                provider,
                status: SSOStatus::Waiting {
                    url: auth.auth_url().to_string(),
                },
            }))
            .await;

        for _ in 0..50 {
            let resp = match auth.try_login().await {
                Ok(resp) => resp,
                Err(e) => {
                    let _ = output
                        .send(Message::Login(LoginMessage::SSOAuthError {
                            _error: e.to_string(),
                        }))
                        .await;
                    return;
                }
            };
            match resp {
                sf_api::sso::AuthResponse::Success(res) => {
                    println!("Success");
                    let name = res.username().to_string();
                    let chars = match res.characters().await {
                        Ok(chars) => {
                            chars.into_iter().flatten().collect::<Vec<_>>()
                        }
                        Err(e) => {
                            let _ = output
                                .send(Message::Login(
                                    LoginMessage::SSOAuthError {
                                        _error: e.to_string(),
                                    },
                                ))
                                .await;
                            return;
                        }
                    };
                    let _ = output
                        .send(Message::Login(LoginMessage::SSOSuccess {
                            auth_name: name,
                            chars,
                            provider,
                        }))
                        .await;
                    return;
                }
                sf_api::sso::AuthResponse::NoAuth(res) => {
                    auth = res;
                }
            }
            sleep(Duration::from_secs(6)).await;
        }
        let _ = output
            .send(Message::Login(LoginMessage::SSOStatusUpdated {
                provider,
                status: SSOStatus::Initializing,
            }))
            .await;
        let _ = output.send(Message::Login(LoginMessage::SSORetry)).await;
    })
}

#[allow(clippy::too_many_arguments)]
pub fn login_regular(
    login_state: &mut LoginState,
    servers: &mut Servers,
    view: &mut View,
    name: String,
    server: String,
    pw_hash: PWHash,
    remember: bool,
    auto_login: bool,
) -> Task<Message> {
    let name = name.trim().to_string();
    let server = server.trim().to_string();

    let Some(con) = ServerConnection::new(&server) else {
        login_state.error = Some("Invalid Server URL".to_string());
        return Task::none();
    };

    let session =
        sf_api::session::Session::new_hashed(&name, pw_hash.clone(), con);

    login(
        login_state,
        servers,
        view,
        session,
        remember,
        PlayerAuth::Normal(pw_hash),
        auto_login,
    )
}

pub fn login(
    login_state: &mut LoginState,
    servers: &mut Servers,
    view: &mut View,
    mut session: sf_api::session::Session,
    remember: bool,
    auth: PlayerAuth,
    auto_login: bool,
) -> Task<Message> {
    let server_ident = ServerIdent::new(session.server_url().as_str());
    let Some(connection) = ServerConnection::new(&server_ident.url) else {
        login_state.error = Some("Server Url is not valid".to_string());
        return Task::none();
    };
    let name: String = session
        .username()
        .chars()
        .map(|a| a.to_ascii_lowercase())
        .collect();

    let account_id = AccountID::new();
    let account_ident = AccountIdent {
        server_id: server_ident.id,
        account: account_id,
    };
    let info = AccountInfo::new(&name, auth, account_ident);
    let server = servers.get_or_insert_default(server_ident, connection);

    if let Some((_, existing)) =
        server.accounts.iter().find(|(_, a)| a.name == name)
    {
        *view = View::Account {
            ident: existing.ident,
            page: AccountPage::Scrapbook,
        };
        return Task::none();
    }
    if !auto_login {
        *view = View::Account {
            ident: info.ident,
            page: AccountPage::Scrapbook,
        };
    }
    server.accounts.insert(info.ident.account, info);
    static WAITING: AtomicU64 = AtomicU64::new(0);

    Task::perform(
        async move {
            // This likely has some logic issues
            let w = WAITING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if w > 0 {
                sleep(Duration::from_secs(w)).await;
            }
            let resp = session.login().await.inspect(|_| {
                WAITING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            })?;
            let gs = GameState::new(resp)?;
            let gs = Box::new(gs);
            Ok((gs, Box::new(session)))
        },
        move |a: Result<_, SFError>| match a {
            Ok((gs, session)) => {
                Message::Login(LoginMessage::LoggininSuccess {
                    ident: account_ident,
                    gs,
                    session,
                    remember,
                })
            }
            Err(err) => Message::Login(LoginMessage::LoggininFailure {
                ident: account_ident,
                error: err.to_string(),
            }),
        },
    )
}

pub fn login_sf_acc(
    login_state: &mut LoginState,
    name: String,
    pwhash: PWHash,
    remember_sf: bool,
    auto_login: bool,
) -> Task<Message> {
    let ident = SSOIdent::SF(name.clone());
    login_state.login_typ = LoginType::SSOAccounts;
    if login_state.active_sso.iter().any(
        |a| matches!(&a.ident, SSOIdent::SF(s) if s.as_str() == name.as_str()),
    ) {
        return Task::none();
    }
    login_state.active_sso.push(SSOLogin {
        ident: ident.clone(),
        status: SSOLoginStatus::Loading,
    });

    let n2 = name.clone();
    let p2 = pwhash.clone();
    Task::perform(
        async move {
            let account = SFAccount::login_hashed(n2, p2).await?;
            account.characters().await.into_iter().flatten().collect()
        },
        move |res| match res {
            Ok(chars) => Message::Login(LoginMessage::SSOLoginSuccess {
                name,
                pass: pwhash,
                chars,
                remember: remember_sf,
                auto_login,
            }),
            Err(error) => Message::Login(LoginMessage::SSOLoginFailure {
                name,
                error: error.to_string(),
            }),
        },
    )
}

#[allow(clippy::upper_case_acronyms)]
pub enum PlayerAuth {
    Normal(PWHash),
    SSO,
}
