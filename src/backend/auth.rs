use std::{sync::LazyLock, time::Duration};

use sf_api::{
    error::SFError,
    gamestate::GameState,
    session::{PWHash, ServerConnection, Session},
    sso::{SFAccount, SSOAuth, SSOProvider},
};
use tokio::{
    sync::mpsc::UnboundedSender,
    time::{Instant, sleep, sleep_until},
};

use super::{
    Command,
    account::AccountInit,
    runtime::{ImportStore, RuntimeInput},
};
use crate::{
    AccountIdent, AttemptID, Message, PER_PAGE, PlayerAuth, ServerID,
    config::CharacterConfig, login::SSOStatus, message::LoginMessage,
};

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

fn emit_login(inputs: &UnboundedSender<RuntimeInput>, msg: LoginMessage) {
    let _ = inputs.send(RuntimeInput::Ui(Message::Login(msg)));
}

pub(super) fn spawn_sso_providers(
    import_store: ImportStore,
    inputs: UnboundedSender<RuntimeInput>,
) {
    for provider in [SSOProvider::Steam, SSOProvider::Google] {
        spawn_sso_provider(provider, import_store.clone(), inputs.clone());
    }
}

pub(super) fn spawn_sso_provider(
    provider: SSOProvider,
    import_store: ImportStore,
    inputs: UnboundedSender<RuntimeInput>,
) {
    tokio::spawn(async move {
        sleep(Duration::from_millis(fastrand::u64(500..=1000))).await;
        emit_login(
            &inputs,
            LoginMessage::SSOStatusUpdated {
                provider,
                status: SSOStatus::Initializing,
            },
        );
        let mut auth = match SSOAuth::new(provider).await {
            Ok(auth) => auth,
            Err(e) => {
                emit_sso_error(&inputs, provider, e.to_string());
                return;
            }
        };
        emit_login(
            &inputs,
            LoginMessage::SSOStatusUpdated {
                provider,
                status: SSOStatus::Waiting {
                    url: auth.auth_url().to_string(),
                },
            },
        );

        for _ in 0..50 {
            let resp = match auth.try_login().await {
                Ok(resp) => resp,
                Err(e) => {
                    emit_sso_error(&inputs, provider, e.to_string());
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
                            emit_sso_error(&inputs, provider, e.to_string());
                            return;
                        }
                    };
                    let entries = import_store.store_sessions(chars);
                    emit_login(
                        &inputs,
                        LoginMessage::SSOStatusUpdated {
                            provider,
                            status: SSOStatus::Authenticated,
                        },
                    );
                    emit_login(
                        &inputs,
                        LoginMessage::SSOSuccess {
                            auth_name: name,
                            entries,
                            provider,
                        },
                    );
                    return;
                }
                sf_api::sso::AuthResponse::NoAuth(res) => {
                    auth = res;
                }
            }
            sleep(Duration::from_secs(6)).await;
        }
        emit_sso_error(
            &inputs,
            provider,
            format!(
                "Timed out waiting for {} authentication.",
                sso_provider_name(provider)
            ),
        );
    });
}

fn sso_provider_name(provider: SSOProvider) -> &'static str {
    match provider {
        SSOProvider::Google => "Google",
        SSOProvider::Steam => "Steam",
    }
}

fn emit_sso_error(
    inputs: &UnboundedSender<RuntimeInput>,
    provider: SSOProvider,
    error: String,
) {
    emit_login(inputs, LoginMessage::SSOAuthError { provider, error });
}

pub(super) fn spawn_sf_login(
    name: String,
    pwhash: PWHash,
    remember: bool,
    auto_login: bool,
    attempt: Option<AttemptID>,
    import_store: ImportStore,
    inputs: UnboundedSender<RuntimeInput>,
) {
    tokio::spawn(async move {
        let result = async {
            let account =
                SFAccount::login_hashed(name.clone(), pwhash.clone()).await?;
            let chars: Vec<Session> =
                account.characters().await?.into_iter().flatten().collect();
            Ok::<_, SFError>(import_store.store_sessions(chars))
        }
        .await;
        let msg = match result {
            Ok(entries) => LoginMessage::SSOLoginSuccess {
                name,
                pass: pwhash,
                entries,
                remember,
                auto_login,
                attempt,
            },
            Err(error) => LoginMessage::SSOLoginFailure {
                name,
                error: error.to_string(),
                attempt,
            },
        };
        emit_login(&inputs, msg);
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn finish_login(
    commands: UnboundedSender<Command>,
    inputs: UnboundedSender<RuntimeInput>,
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
    attempt: Option<AttemptID>,
) {
    let server_url_for_msg = server_url.clone();
    let name_for_msg = name.clone();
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
        let _ = commands.send(Command::AddAccount(Box::new(AccountInit {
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
            simulation_iterations: 0,
        })));
        Ok::<usize, SFError>(total_pages)
    }
    .await;
    let msg = match result {
        Ok(total_pages) => LoginMessage::LoggininSuccess {
            ident,
            total_pages,
            auth,
            remember,
            server_url: server_url_for_msg,
            name: name_for_msg,
            attempt,
        },
        Err(error) => LoginMessage::LoggininFailure {
            ident,
            error: error.to_string(),
            attempt,
        },
    };
    emit_login(&inputs, msg);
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
