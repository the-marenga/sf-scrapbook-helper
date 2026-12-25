use std::{
    hash::{Hash, Hasher},
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

use iced::futures::{SinkExt, Stream, future};
use sf_api::{
    error::SFError,
    gamestate::GameState,
    session::{PWHash, ServerConnection, Session},
    sso::{SFAccount, SSOAuth, SSOProvider},
};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::{Instant, sleep, sleep_until},
};

use super::hub::{BackendHandle, ImportID};
use crate::{
    AccountIdent, Message, PER_PAGE, PlayerAuth, ServerID,
    config::CharacterConfig, login::SSOStatus, message::LoginMessage,
};

#[derive(Debug, Clone)]
pub struct AuthHandle {
    commands: UnboundedSender<AuthCommand>,
}

impl AuthHandle {
    #[allow(clippy::too_many_arguments)]
    pub fn login_regular(
        &self,
        ident: AccountIdent,
        server_id: ServerID,
        server_url: String,
        username: String,
        name: String,
        pw_hash: PWHash,
        remember: bool,
        char_config: CharacterConfig,
    ) {
        let _ = self.commands.send(AuthCommand::LoginRegular {
            ident,
            server_id,
            server_url,
            username,
            name,
            pw_hash,
            remember,
            char_config,
        });
    }

    pub fn login_sf(
        &self,
        name: String,
        pwhash: PWHash,
        remember: bool,
        auto_login: bool,
    ) {
        let _ = self.commands.send(AuthCommand::LoginSf {
            name,
            pwhash,
            remember,
            auto_login,
        });
    }

    pub fn login_imported(
        &self,
        import_id: ImportID,
        ident: AccountIdent,
        server_id: ServerID,
        server_url: String,
        name: String,
        char_config: CharacterConfig,
    ) {
        let _ = self.commands.send(AuthCommand::LoginImported {
            import_id,
            ident,
            server_id,
            server_url,
            name,
            char_config,
        });
    }
}

#[derive(Debug)]
#[allow(clippy::enum_variant_names)]
enum AuthCommand {
    LoginRegular {
        ident: AccountIdent,
        server_id: ServerID,
        server_url: String,
        username: String,
        name: String,
        pw_hash: PWHash,
        remember: bool,
        char_config: CharacterConfig,
    },
    LoginSf {
        name: String,
        pwhash: PWHash,
        remember: bool,
        auto_login: bool,
    },
    LoginImported {
        import_id: ImportID,
        ident: AccountIdent,
        server_id: ServerID,
        server_url: String,
        name: String,
        char_config: CharacterConfig,
    },
}

#[allow(clippy::enum_variant_names)]
enum AuthEvent {
    LoginSuccess {
        ident: AccountIdent,
        total_pages: usize,
        auth: PlayerAuth,
        remember: bool,
    },
    LoginFailure {
        ident: AccountIdent,
        error: String,
    },
    SsoLoginSuccess {
        name: String,
        pass: PWHash,
        entries: Vec<super::hub::ImportEntry>,
        remember: bool,
        auto_login: bool,
    },
    SsoLoginFailure {
        name: String,
        error: String,
    },
    SsoStatus {
        provider: SSOProvider,
        status: SSOStatus,
    },
    SsoSuccess {
        auth_name: String,
        entries: Vec<super::hub::ImportEntry>,
        provider: SSOProvider,
    },
    SsoAuthError {
        error: String,
    },
    SsoRetry,
}

struct AuthParts {
    commands: UnboundedReceiver<AuthCommand>,
    events: UnboundedReceiver<AuthEvent>,
    event_tx: UnboundedSender<AuthEvent>,
    backend: BackendHandle,
}

#[derive(Clone)]
pub struct AuthKey {
    parts: Arc<Mutex<Option<AuthParts>>>,
}

impl PartialEq for AuthKey {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for AuthKey {}

impl Hash for AuthKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        0x9e3779b9_u32.hash(state);
    }
}

pub fn start_auth(backend: BackendHandle) -> (AuthHandle, AuthKey) {
    let (commands, command_rx) = unbounded_channel();
    let (event_tx, event_rx) = unbounded_channel();
    let handle = AuthHandle { commands };
    let key = AuthKey {
        parts: Arc::new(Mutex::new(Some(AuthParts {
            commands: command_rx,
            events: event_rx,
            event_tx,
            backend,
        }))),
    };
    (handle, key)
}

pub fn auth_stream(
    key: &AuthKey,
) -> impl Stream<Item = Message> + Send + use<> {
    let parts = key.parts.lock().unwrap().take();
    iced::stream::channel(64, async move |mut output| {
        let Some(parts) = parts else {
            future::pending::<()>().await;
            return;
        };
        run_auth(parts, &mut output).await;
    })
}

struct LoginLimiter {
    next_start: Instant,
    gap: Duration,
}

impl LoginLimiter {
    fn new(now: Instant, gap: Duration) -> Self {
        Self {
            next_start: now,
            gap,
        }
    }

    fn reserve(&mut self, now: Instant) -> Instant {
        let start = self.next_start.max(now);
        self.next_start = start + self.gap;
        start
    }
}

static LOGIN_LIMITER: LazyLock<tokio::sync::Mutex<LoginLimiter>> =
    LazyLock::new(|| {
        tokio::sync::Mutex::new(LoginLimiter::new(
            Instant::now(),
            Duration::from_secs(1),
        ))
    });

async fn wait_for_login_slot() {
    let start = {
        let mut limiter = LOGIN_LIMITER.lock().await;
        limiter.reserve(Instant::now())
    };
    if start > Instant::now() {
        sleep_until(start).await;
    }
}

fn spawn_sso_provider(
    provider: SSOProvider,
    backend: BackendHandle,
    event_tx: UnboundedSender<AuthEvent>,
) {
    tokio::spawn(async move {
        sleep(Duration::from_millis(fastrand::u64(500..=1000))).await;
        let mut auth = match SSOAuth::new(provider).await {
            Ok(auth) => auth,
            Err(e) => {
                let _ = event_tx.send(AuthEvent::SsoAuthError {
                    error: e.to_string(),
                });
                return;
            }
        };
        let _ = event_tx.send(AuthEvent::SsoStatus {
            provider,
            status: SSOStatus::Waiting {
                url: auth.auth_url().to_string(),
            },
        });

        for _ in 0..50 {
            let resp = match auth.try_login().await {
                Ok(resp) => resp,
                Err(e) => {
                    let _ = event_tx.send(AuthEvent::SsoAuthError {
                        error: e.to_string(),
                    });
                    return;
                }
            };
            match resp {
                sf_api::sso::AuthResponse::Success(res) => {
                    let name = res.username().to_string();
                    let chars = match res.characters().await {
                        Ok(chars) => {
                            chars.into_iter().flatten().collect::<Vec<_>>()
                        }
                        Err(e) => {
                            let _ = event_tx.send(AuthEvent::SsoAuthError {
                                error: e.to_string(),
                            });
                            return;
                        }
                    };
                    let entries = backend.store_import_sessions(chars);
                    let _ = event_tx.send(AuthEvent::SsoSuccess {
                        auth_name: name,
                        entries,
                        provider,
                    });
                    return;
                }
                sf_api::sso::AuthResponse::NoAuth(res) => {
                    auth = res;
                }
            }
            sleep(Duration::from_secs(6)).await;
        }
        let _ = event_tx.send(AuthEvent::SsoStatus {
            provider,
            status: SSOStatus::Initializing,
        });
        let _ = event_tx.send(AuthEvent::SsoRetry);
    });
}

#[allow(clippy::too_many_arguments)]
async fn finish_login(
    backend: BackendHandle,
    ident: AccountIdent,
    server_id: ServerID,
    server_url: String,
    username: String,
    name: String,
    pw_hash: Option<PWHash>,
    mut session: Option<Session>,
    auth: PlayerAuth,
    remember: bool,
    char_config: CharacterConfig,
    event_tx: UnboundedSender<AuthEvent>,
) {
    wait_for_login_slot().await;
    let result = async {
        let session = match session.take() {
            Some(session) => session,
            None => {
                let connection = ServerConnection::new(&server_url)
                    .ok_or(SFError::InvalidRequest("invalid server URL"))?;
                let pw_hash = pw_hash
                    .ok_or(SFError::InvalidRequest("missing password"))?;
                Session::new_hashed(&username, pw_hash, connection)
            }
        };
        let mut session = session;
        let resp = session.login().await?;
        let gs = GameState::new(resp)?;
        let total_pages =
            (gs.hall_of_fames.players_total as usize).div_ceil(PER_PAGE);
        backend.add_account(super::account::AccountInit {
            ident,
            server_id,
            server_url,
            name,
            auth: auth.clone(),
            session,
            gs,
            config: char_config,
            auto_poll: false,
            crawl_active: false,
        });
        Ok::<usize, SFError>(total_pages)
    }
    .await;
    let event = match result {
        Ok(total_pages) => AuthEvent::LoginSuccess {
            ident,
            total_pages,
            auth,
            remember,
        },
        Err(error) => AuthEvent::LoginFailure {
            ident,
            error: error.to_string(),
        },
    };
    let _ = event_tx.send(event);
}

fn event_to_message(event: AuthEvent) -> Message {
    match event {
        AuthEvent::LoginSuccess {
            ident,
            total_pages,
            auth,
            remember,
        } => Message::Login(LoginMessage::LoggininSuccess {
            ident,
            total_pages,
            auth,
            remember,
        }),
        AuthEvent::LoginFailure { ident, error } => {
            Message::Login(LoginMessage::LoggininFailure { ident, error })
        }
        AuthEvent::SsoLoginSuccess {
            name,
            pass,
            entries,
            remember,
            auto_login,
        } => Message::Login(LoginMessage::SSOLoginSuccess {
            name,
            pass,
            entries,
            remember,
            auto_login,
        }),
        AuthEvent::SsoLoginFailure { name, error } => {
            Message::Login(LoginMessage::SSOLoginFailure { name, error })
        }
        AuthEvent::SsoStatus { provider, status } => {
            Message::Login(LoginMessage::SSOStatusUpdated { provider, status })
        }
        AuthEvent::SsoSuccess {
            auth_name,
            entries,
            provider,
        } => Message::Login(LoginMessage::SSOSuccess {
            auth_name,
            entries,
            provider,
        }),
        AuthEvent::SsoAuthError { error } => {
            Message::Login(LoginMessage::SSOAuthError { _error: error })
        }
        AuthEvent::SsoRetry => Message::Login(LoginMessage::SSORetry),
    }
}

async fn run_auth<S>(parts: AuthParts, output: &mut S)
where
    S: iced::futures::Sink<Message> + Unpin,
{
    let AuthParts {
        mut commands,
        mut events,
        event_tx,
        backend,
    } = parts;

    for provider in [SSOProvider::Steam, SSOProvider::Google] {
        spawn_sso_provider(provider, backend.clone(), event_tx.clone());
    }

    loop {
        let event = tokio::select! {
            command = commands.recv() => {
                let Some(command) = command else { break; };
                match command {
                    AuthCommand::LoginRegular {
                        ident,
                        server_id,
                        server_url,
                        username,
                        name,
                        pw_hash,
                        remember,
                        char_config,
                    } => {
                        let backend = backend.clone();
                        let event_tx = event_tx.clone();
                        let auth = PlayerAuth::Normal(pw_hash.clone());
                        tokio::spawn(finish_login(
                            backend,
                            ident,
                            server_id,
                            server_url,
                            username,
                            name,
                            Some(pw_hash),
                            None,
                            auth,
                            remember,
                            char_config,
                            event_tx,
                        ));
                    }
                    AuthCommand::LoginSf {
                        name,
                        pwhash,
                        remember,
                        auto_login,
                    } => {
                        let backend = backend.clone();
                        let event_tx = event_tx.clone();
                        tokio::spawn(async move {
                            let result = async {
                                let account = SFAccount::login_hashed(
                                    name.clone(),
                                    pwhash.clone(),
                                )
                                .await?;
                                let chars: Vec<Session> = account
                                    .characters()
                                    .await?
                                    .into_iter()
                                    .flatten()
                                    .collect();
                                Ok::<_, SFError>(backend.store_import_sessions(chars))
                            }
                            .await;
                            let event = match result {
                                Ok(entries) => AuthEvent::SsoLoginSuccess {
                                    name,
                                    pass: pwhash,
                                    entries,
                                    remember,
                                    auto_login,
                                },
                                Err(error) => AuthEvent::SsoLoginFailure {
                                    name,
                                    error: error.to_string(),
                                },
                            };
                            let _ = event_tx.send(event);
                        });
                    }
                    AuthCommand::LoginImported {
                        import_id,
                        ident,
                        server_id,
                        server_url,
                        name,
                        char_config,
                    } => {
                        let Some(session) =
                            backend.take_import_session(import_id)
                        else {
                            let _ = event_tx.send(AuthEvent::LoginFailure {
                                ident,
                                error: "imported session missing".to_string(),
                            });
                            continue;
                        };
                        let backend = backend.clone();
                        let event_tx = event_tx.clone();
                        let username = session.username().to_string();
                        tokio::spawn(finish_login(
                            backend,
                            ident,
                            server_id,
                            server_url,
                            username,
                            name,
                            None,
                            Some(session),
                            PlayerAuth::SSO,
                            false,
                            char_config,
                            event_tx,
                        ));
                    }
                }
                continue;
            }
            event = events.recv() => {
                let Some(event) = event else { break; };
                event
            }
        };
        if output.send(event_to_message(event)).await.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_limiter_reserves_spaced_slots_without_leaking_on_failure() {
        let t0 = Instant::now();
        let gap = Duration::from_secs(1);
        let mut limiter = LoginLimiter::new(t0, gap);

        assert_eq!(limiter.reserve(t0), t0);
        assert_eq!(limiter.reserve(t0), t0 + gap);
        assert_eq!(limiter.reserve(t0), t0 + 2 * gap);
        let later = t0 + Duration::from_secs(10);
        assert_eq!(limiter.reserve(later), later);
        assert_eq!(limiter.reserve(later), later + gap);
    }
}
