use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use log::{debug, error, info, warn};
use sf_api::session::ServerConnection;
use tokio::{
    sync::{
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
        watch,
    },
    task::JoinHandle,
    time::{MissedTickBehavior, interval},
};

use super::runtime::RuntimeInput;
use crate::{
    Message,
    backend::transport::{CrawlTransport, CrawlerState, SfTransport},
    domain::{
        crawl_queue::{
            CrawlAction, CrawlJobState, CrawlerError, CrawlingOrder,
        },
        hof::CharacterInfo,
        ids::ServerID,
        summary::CrawlView,
    },
    message::CrawlingMessage,
};

#[derive(Debug)]
pub enum CrawlCommand {
    SetActive(bool),
    SetMinMax { min: u32, max: u32 },
    SetOnlyInGuild(bool),
    SetOrder(CrawlingOrder),
    EnqueueAccounts(Vec<String>),
    SaveBackup(String),
    Restore(Box<CrawlJobState>),
}

#[derive(Debug)]
pub enum CrawlEvent {
    HofBatch {
        server: ServerID,
        invalid_accounts: Vec<String>,
        finished: bool,
    },
    HofReset {
        server: ServerID,
        invalid_accounts: Vec<String>,
    },
    Failed {
        server: ServerID,
        error: String,
    },
    BackupDone {
        server: ServerID,
        error: Option<String>,
    },
}

#[derive(Debug)]
enum WorkerResult {
    NoOp,
    PageDone {
        page: usize,
        players: Vec<crate::domain::crawl_queue::PagePlayer>,
    },
    CharacterDone {
        character: CharacterInfo,
    },
    CharacterMissing {
        name: String,
    },
    InitTodoDone {
        pages: usize,
    },
    Failed {
        action: CrawlAction,
        error: CrawlerError,
    },
}

#[derive(Debug)]
enum ServiceEvent {
    WorkerDone { result: WorkerResult },
    Revived,
    BackupDone {
        error: Option<String>,
    },
}

async fn execute_action(
    transport: &Arc<dyn CrawlTransport>,
    action: CrawlAction,
) -> WorkerResult {
    match action {
        CrawlAction::Wait => WorkerResult::NoOp,
        CrawlAction::InitTodo => WorkerResult::InitTodoDone {
            pages: transport.total_pages(),
        },
        CrawlAction::Page(page, que_id) => {
            match transport.fetch_page(page).await {
                Ok(players) => WorkerResult::PageDone { page, players },
                Err(error) => WorkerResult::Failed {
                    action: CrawlAction::Page(page, que_id),
                    error,
                },
            }
        }
        CrawlAction::Character(name, que_id) => {
            match transport.fetch_character(name.clone()).await {
                Ok(Some(character)) => {
                    WorkerResult::CharacterDone { character }
                }
                Ok(None) => WorkerResult::CharacterMissing { name },
                Err(error) => WorkerResult::Failed {
                    action: CrawlAction::Character(name, que_id),
                    error,
                },
            }
        }
    }
}

struct CrawlWorker {
    tx: UnboundedSender<CrawlAction>,
    handle: JoinHandle<()>,
}

impl CrawlWorker {
    fn spawn(
        transport: Arc<dyn CrawlTransport>,
        events: UnboundedSender<ServiceEvent>,
    ) -> Self {
        let (tx, mut rx) = unbounded_channel::<CrawlAction>();
        let handle = tokio::spawn(async move {
            while let Some(action) = rx.recv().await {
                let result = execute_action(&transport, action).await;
                if events
                    .send(ServiceEvent::WorkerDone { result })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self { tx, handle }
    }
}

impl Drop for CrawlWorker {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

fn job_is_finished(
    job: &CrawlJobState,
    worker_busy: bool,
    transport: &Option<Arc<dyn CrawlTransport>>,
) -> bool {
    transport.is_some()
        && job.que.todo_pages.is_empty()
        && job.que.todo_accounts.is_empty()
        && job.que.in_flight_pages.is_empty()
        && job.que.in_flight_accounts.is_empty()
        && !job.que.self_init
        && !worker_busy
}

type LoginFuture = Pin<
    Box<dyn Future<Output = Result<Arc<dyn CrawlTransport>, String>> + Send>,
>;

#[allow(clippy::too_many_arguments)]
async fn run_crawler_service(
    server_id: ServerID,
    mut job: CrawlJobState,
    login: LoginFuture,
    mut commands: UnboundedReceiver<CrawlCommand>,
    events_tx: UnboundedSender<CrawlEvent>,
    progress_tx: watch::Sender<Option<CrawlView>>,
    progress_interval: Duration,
    batch_interval: Duration,
) {
    let (service_tx, mut service_rx) = unbounded_channel::<ServiceEvent>();
    let mut worker: Option<CrawlWorker> = None;
    let mut worker_busy = false;
    let mut dispatched_que = None;
    let mut active = true;
    let mut transport: Option<Arc<dyn CrawlTransport>> = None;
    let mut login_active = true;
    let mut login = login;

    let mut progress_tick = interval(progress_interval);
    progress_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut batch_tick = interval(batch_interval);
    batch_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut progress_dirty = true;
    let mut hof_dirty = false;
    let mut finished_pending = false;
    let mut was_finished = false;
    let mut relog_in_progress = false;

    loop {
        tokio::select! {
            command = commands.recv() => {
                let Some(command) = command else {
                    break;
                };
                match command {
                    CrawlCommand::SetActive(enabled) => {
                        active = enabled;
                    }
                    CrawlCommand::SetMinMax { min, max } => {
                        job.que.set_min_max(min, max);
                        progress_dirty = true;
                    }
                    CrawlCommand::SetOnlyInGuild(only_in_guild) => {
                        job.que.set_only_in_guild(only_in_guild);
                        progress_dirty = true;
                    }
                    CrawlCommand::SetOrder(order) => {
                        job.que.set_order(order);
                        progress_dirty = true;
                    }
                    CrawlCommand::EnqueueAccounts(names) => {
                        if job.que.enqueue_accounts(names) {
                            progress_dirty = true;
                            was_finished = false;
                        }
                    }
                    CrawlCommand::SaveBackup(ident) => {
                        let backup =
                            crate::domain::backup::ZHofBackup::from_job(&job);
                        let events = service_tx.clone();
                        tokio::spawn(async move {
                            let result = backup.write(&ident).await;
                            let error = result.err().map(|e| e.to_string());
                            let _ =
                                events.send(ServiceEvent::BackupDone { error });
                        });
                    }
                    CrawlCommand::Restore(restored) => {
                        job.apply_restore(*restored);
                        hof_dirty = false;
                        finished_pending = false;
                        was_finished = false;
                        progress_dirty = true;
                        let invalid_accounts =
                            job.que.invalid_accounts.clone();
                        if events_tx
                            .send(CrawlEvent::HofReset {
                                server: server_id,
                                invalid_accounts,
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            }
            event = service_rx.recv() => {
                let Some(event) = event else {
                    break;
                };
                match event {
                    ServiceEvent::WorkerDone { result } => {
                        worker_busy = false;
                        let generation = dispatched_que.take();
                        if generation != Some(job.que.que_id) {
                            debug!(
                                "Ignoring stale crawler result on {server_id}"
                            );
                        } else {
                            let generation = job.que.que_id;
                            match result {
                                WorkerResult::NoOp => {}
                                WorkerResult::PageDone { page, players } => {
                                    job.que.apply_page(page, players);
                                    progress_dirty = true;
                                }
                                WorkerResult::CharacterDone { character } => {
                                    job.que.finish_character(&character.name);
                                    job.recent_failures.clear();
                                    job.last_update = chrono::Local::now();
                                    job.hof
                                        .write()
                                        .unwrap()
                                        .insert(character);
                                    hof_dirty = true;
                                    progress_dirty = true;
                                }
                                WorkerResult::CharacterMissing { name } => {
                                    warn!("No player result");
                                    job.que.mark_missing_character(
                                        &name, generation,
                                    );
                                    progress_dirty = true;
                                }
                                WorkerResult::InitTodoDone { pages } => {
                                    job.que.init_todo(pages);
                                    progress_dirty = true;
                                }
                                WorkerResult::Failed { action, error } => {
                                    let outcome = job
                                        .que
                                        .failure_disposition(&action, &error);
                                    job.que.apply_failure(&action, &error);
                                    progress_dirty = true;
                                    if outcome
                                        == crate::domain::crawl_queue::FailureOutcome::RecordFailure
                                    {
                                        match &error {
                                            CrawlerError::NotFound => {}
                                            CrawlerError::Generic(err) => warn!(
                                                "Crawler was unable to complete: '{action}' on {} -> {err}",
                                                server_id
                                            ),
                                            CrawlerError::RateLimit => {}
                                        }
                                        job.recent_failures.push(action);
                                        if job.recent_failures.len() == 10
                                            && !relog_in_progress
                                            && let Some(transport) =
                                                transport.clone()
                                        {
                                            debug!(
                                                "Restarting crawler on {server_id}"
                                            );
                                            relog_in_progress = true;
                                            let events = service_tx.clone();
                                            tokio::spawn(async move {
                                                transport.relog().await;
                                                let _ = events
                                                    .send(ServiceEvent::Revived);
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                    ServiceEvent::Revived => {
                        info!("Crawler revived");
                        job.que.recover_failed_actions(
                            &mut job.recent_failures,
                        );
                        relog_in_progress = false;
                        progress_dirty = true;
                    }
                    ServiceEvent::BackupDone { error } => {
                        if events_tx
                            .send(CrawlEvent::BackupDone {
                                server: server_id,
                                error,
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            }
            result = &mut login, if login_active => {
                login_active = false;
                match result {
                    Ok(new_transport) => {
                        transport = Some(new_transport.clone());
                        worker = Some(CrawlWorker::spawn(
                            new_transport,
                            service_tx.clone(),
                        ));
                        progress_dirty = true;
                    }
                    Err(error) => {
                        error!("Crawler login failed on {server_id}: {error}");
                        let _ = events_tx.send(CrawlEvent::Failed {
                            server: server_id,
                            error,
                        });
                        break;
                    }
                }
            }
            _ = progress_tick.tick() => {
                if progress_dirty {
                    progress_dirty = false;
                    let _ = progress_tx
                        .send(Some(CrawlView::from_job(&job)));
                }
            }
            _ = batch_tick.tick() => {
                let now_finished =
                    job_is_finished(&job, worker_busy, &transport);
                if now_finished {
                    if !was_finished {
                        was_finished = true;
                        finished_pending = true;
                    }
                } else {
                    was_finished = false;
                }
                if hof_dirty || finished_pending {
                    hof_dirty = false;
                    let finished = finished_pending;
                    finished_pending = false;
                    let invalid_accounts =
                        job.que.invalid_accounts.clone();
                    if events_tx
                        .send(CrawlEvent::HofBatch {
                            server: server_id,
                            invalid_accounts,
                            finished,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }

        if active
            && !worker_busy
            && let Some(worker) = worker.as_ref()
        {
            let before = job.que.count_remaining();
            let action = job.que.next_action();
            if job.que.count_remaining() != before {
                progress_dirty = true;
            }
            if !matches!(action, CrawlAction::Wait) {
                let que_id = job.que.que_id;
                if worker.tx.send(action).is_ok() {
                    worker_busy = true;
                    dispatched_que = Some(que_id);
                    was_finished = false;
                } else {
                    error!("Crawler worker stopped on {server_id}");
                    let _ = events_tx.send(CrawlEvent::Failed {
                        server: server_id,
                        error: "crawler worker stopped".to_string(),
                    });
                    break;
                }
            }
        }
    }
}

pub(super) fn spawn_crawler(
    server_id: ServerID,
    job: CrawlJobState,
    connection: ServerConnection,
    base_name: String,
    inputs: UnboundedSender<RuntimeInput>,
) -> UnboundedSender<CrawlCommand> {
    let (commands, command_rx) = unbounded_channel::<CrawlCommand>();
    let (progress_tx, mut progress_rx) =
        watch::channel::<Option<CrawlView>>(None);
    let (out_tx, mut out_rx) = unbounded_channel::<CrawlEvent>();

    let login = Box::pin(async move {
        let state = CrawlerState::try_login(base_name, connection)
            .await
            .map_err(|e| e.to_string())?;
        let transport: Arc<dyn CrawlTransport> =
            Arc::new(SfTransport::new(Arc::new(state)));
        Ok(transport)
    });

    tokio::spawn(run_crawler_service(
        server_id,
        job,
        login,
        command_rx,
        out_tx,
        progress_tx,
        Duration::from_millis(50),
        Duration::from_millis(200),
    ));

    tokio::spawn(async move {
        let mut out_open = true;
        let mut progress_open = true;
        while out_open || progress_open {
            tokio::select! {
                biased;
                event = out_rx.recv(), if out_open => {
                    match event {
                        Some(event) => {
                            if inputs.send(RuntimeInput::Crawl(event)).is_err() {
                                break;
                            }
                        }
                        None => out_open = false,
                    }
                }
                changed = progress_rx.changed(), if progress_open => {
                    match changed {
                        Ok(()) => {
                            let view = progress_rx.borrow_and_update().clone();
                            if let Some(view) = view
                                && inputs
                                    .send(RuntimeInput::Ui(Message::Crawling(
                                        CrawlingMessage::Progress {
                                            server: server_id,
                                            view,
                                        },
                                    )))
                                    .is_err()
                            {
                                break;
                            }
                        }
                        Err(_) => progress_open = false,
                    }
                }
            }
        }
    });

    commands
}

#[cfg(test)]
mod tests;
