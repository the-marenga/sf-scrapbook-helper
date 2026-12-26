use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use iced::futures::SinkExt;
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

use crate::{
    Message,
    backend::transport::{CrawlTransport, CrawlerState, SfTransport},
    domain::{
        crawl_queue::{
            CrawlAction, CrawlJobState, CrawlerError, CrawlingOrder,
        },
        hof::CharacterInfo,
        ids::{QueID, ServerID},
        summary::CrawlView,
    },
    message::CrawlingMessage,
};

#[derive(Debug, Clone)]
pub struct CrawlerHandle {
    commands: UnboundedSender<CrawlCommand>,
}

impl CrawlerHandle {
    pub fn set_threads(&self, threads: usize) {
        let _ = self.commands.send(CrawlCommand::SetThreads(threads));
    }

    pub fn set_min_max(&self, min: u32, max: u32) {
        let _ = self.commands.send(CrawlCommand::SetMinMax { min, max });
    }

    pub fn set_only_in_guild(&self, only_in_guild: bool) {
        let _ = self
            .commands
            .send(CrawlCommand::SetOnlyInGuild(only_in_guild));
    }

    pub fn set_order(&self, order: CrawlingOrder) {
        let _ = self.commands.send(CrawlCommand::SetOrder(order));
    }

    pub fn enqueue_accounts(&self, names: Vec<String>) {
        if !names.is_empty() {
            let _ = self.commands.send(CrawlCommand::EnqueueAccounts(names));
        }
    }

    pub fn save_backup(&self, ident: String) {
        let _ = self.commands.send(CrawlCommand::SaveBackup(ident));
    }

    pub fn restore(&self, job: Box<CrawlJobState>) {
        let _ = self.commands.send(CrawlCommand::Restore(job));
    }
}

#[derive(Debug)]
pub enum CrawlCommand {
    SetThreads(usize),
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
        characters: Vec<CharacterInfo>,
        invalid_accounts: Vec<String>,
        finished: bool,
    },
    HofReset {
        server: ServerID,
        characters: Vec<CharacterInfo>,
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
    WorkerDone {
        worker_id: usize,
        result: WorkerResult,
    },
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

struct WorkerSlot {
    tx: UnboundedSender<CrawlAction>,
    handle: JoinHandle<()>,
}

struct WorkerPool {
    next_id: usize,
    target: usize,
    workers: HashMap<usize, WorkerSlot>,
    idle: VecDeque<usize>,
    busy: HashMap<usize, QueID>,
}

#[derive(Default)]
struct DispatchOutcome {
    worked: bool,
    progress_changed: bool,
}

impl WorkerPool {
    fn new(target: usize) -> Self {
        Self {
            next_id: 0,
            target,
            workers: HashMap::new(),
            idle: VecDeque::new(),
            busy: HashMap::new(),
        }
    }

    fn spawn_worker(
        &mut self,
        transport: Arc<dyn CrawlTransport>,
        events: UnboundedSender<ServiceEvent>,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        let (tx, mut rx) = unbounded_channel::<CrawlAction>();
        let handle = tokio::spawn(async move {
            while let Some(action) = rx.recv().await {
                let result = execute_action(&transport, action).await;
                if events
                    .send(ServiceEvent::WorkerDone {
                        worker_id: id,
                        result,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        self.workers.insert(id, WorkerSlot { tx, handle });
        self.idle.push_back(id);
    }

    fn remove_worker(&mut self, id: usize) {
        self.idle.retain(|worker| *worker != id);
        self.busy.remove(&id);
        if let Some(slot) = self.workers.remove(&id) {
            slot.handle.abort();
        }
    }

    fn set_target(
        &mut self,
        target: usize,
        transport: Option<&Arc<dyn CrawlTransport>>,
        events: Option<&UnboundedSender<ServiceEvent>>,
    ) {
        self.target = target;
        if let (Some(transport), Some(events)) = (transport, events) {
            while self.workers.len() < self.target {
                self.spawn_worker(transport.clone(), events.clone());
            }
        }
        // Shrink idle workers immediately. Busy workers are retired when they
        // return their result, so no in-flight action is lost.
        while self.workers.len() > self.target {
            let Some(id) = self.idle.front().copied() else {
                break;
            };
            self.idle.pop_front();
            self.remove_worker(id);
        }
    }

    fn has_busy(&self) -> bool {
        !self.busy.is_empty()
    }

    /// Return the generation the finished worker was executing, and release
    /// the worker back to the idle pool unless it should retire.
    fn worker_done(&mut self, id: usize) -> Option<QueID> {
        let generation = self.busy.remove(&id);
        if self.workers.len() > self.target {
            self.remove_worker(id);
        } else if self.workers.contains_key(&id) {
            self.idle.push_back(id);
        } else {
            self.remove_worker(id);
        }
        generation
    }

    fn dispatch(&mut self, job: &mut CrawlJobState) -> DispatchOutcome {
        let mut outcome = DispatchOutcome::default();
        while let Some(&id) = self.idle.front() {
            let before = job.que.count_remaining();
            let action = job.que.next_action();
            if job.que.count_remaining() != before {
                outcome.progress_changed = true;
            }
            if matches!(action, CrawlAction::Wait) {
                break;
            }
            self.idle.pop_front();
            if !self.workers.contains_key(&id) {
                continue;
            }
            self.busy.insert(id, job.que.que_id);
            let Some(slot) = self.workers.get(&id) else {
                self.busy.remove(&id);
                continue;
            };
            if slot.tx.send(action).is_err() {
                self.remove_worker(id);
                continue;
            }
            outcome.worked = true;
        }
        outcome
    }

    fn stop_all(&mut self) {
        for (_, slot) in self.workers.drain() {
            slot.handle.abort();
        }
        self.idle.clear();
        self.busy.clear();
    }
}

fn job_is_finished(
    job: &CrawlJobState,
    pool: &WorkerPool,
    transport: &Option<Arc<dyn CrawlTransport>>,
) -> bool {
    transport.is_some()
        && job.que.todo_pages.is_empty()
        && job.que.todo_accounts.is_empty()
        && job.que.in_flight_pages.is_empty()
        && job.que.in_flight_accounts.is_empty()
        && !job.que.self_init
        && !pool.has_busy()
}

type LoginFuture = Pin<
    Box<dyn Future<Output = Result<Arc<dyn CrawlTransport>, String>> + Send>,
>;

#[allow(clippy::too_many_arguments)]
async fn run_crawler_service(
    server_id: ServerID,
    mut job: CrawlJobState,
    initial_threads: usize,
    login: LoginFuture,
    mut commands: UnboundedReceiver<CrawlCommand>,
    events_tx: UnboundedSender<CrawlEvent>,
    progress_tx: watch::Sender<Option<CrawlView>>,
    progress_interval: Duration,
    batch_interval: Duration,
) {
    let (service_tx, mut service_rx) = unbounded_channel::<ServiceEvent>();
    let mut pool = WorkerPool::new(initial_threads);
    let mut transport: Option<Arc<dyn CrawlTransport>> = None;
    let mut login_active = true;
    let mut login = login;

    let mut progress_tick = interval(progress_interval);
    progress_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut batch_tick = interval(batch_interval);
    batch_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut progress_dirty = true;
    let mut pending_hof: Vec<CharacterInfo> = Vec::new();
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
                    CrawlCommand::SetThreads(threads) => {
                        pool.set_target(
                            threads,
                            transport.as_ref(),
                            Some(&service_tx),
                        );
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
                        pending_hof.clear();
                        finished_pending = false;
                        was_finished = false;
                        progress_dirty = true;
                        let characters = job
                            .hof
                            .player_info
                            .values()
                            .cloned()
                            .collect();
                        let invalid_accounts =
                            job.que.invalid_accounts.clone();
                        if events_tx
                            .send(CrawlEvent::HofReset {
                                server: server_id,
                                characters,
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
                    ServiceEvent::WorkerDone { worker_id, result } => {
                        if let Some(generation) = pool.worker_done(worker_id) {
                            if generation != job.que.que_id {
                                debug!(
                                    "Ignoring stale crawler result on {server_id}"
                                );
                            } else {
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
                                        let view_character = character.clone();
                                        job.hof.insert(character);
                                        pending_hof.push(view_character);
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
                        pool.set_target(
                            pool.target,
                            Some(&new_transport),
                            Some(&service_tx),
                        );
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
                    job_is_finished(&job, &pool, &transport);
                if now_finished {
                    if !was_finished {
                        was_finished = true;
                        finished_pending = true;
                    }
                } else {
                    was_finished = false;
                }
                if !pending_hof.is_empty() || finished_pending {
                    let characters = std::mem::take(&mut pending_hof);
                    let finished = finished_pending;
                    finished_pending = false;
                    let invalid_accounts =
                        job.que.invalid_accounts.clone();
                    if events_tx
                        .send(CrawlEvent::HofBatch {
                            server: server_id,
                            characters,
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

        let outcome = pool.dispatch(&mut job);
        if outcome.progress_changed {
            progress_dirty = true;
        }
        if outcome.worked {
            was_finished = false;
        }
    }

    pool.stop_all();
}

fn event_to_message(event: CrawlEvent) -> Message {
    match event {
        CrawlEvent::HofBatch {
            server,
            characters,
            invalid_accounts,
            finished,
        } => Message::Crawling(CrawlingMessage::HofBatch {
            server,
            characters,
            invalid_accounts,
            finished,
        }),
        CrawlEvent::HofReset {
            server,
            characters,
            invalid_accounts,
        } => Message::Crawling(CrawlingMessage::HofReset {
            server,
            characters,
            invalid_accounts,
        }),
        CrawlEvent::Failed { server, error } => {
            Message::Crawling(CrawlingMessage::CrawlFailed { server, error })
        }
        CrawlEvent::BackupDone { server, error } => {
            Message::Crawling(CrawlingMessage::BackupRes { server, error })
        }
    }
}

pub fn start_crawler_service(
    server_id: ServerID,
    job: CrawlJobState,
    connection: ServerConnection,
    base_name: String,
    threads: usize,
) -> (
    CrawlerHandle,
    impl iced::futures::Stream<Item = Message> + Send + use<>,
) {
    let (commands, command_rx) = unbounded_channel::<CrawlCommand>();
    let (progress_tx, mut progress_rx) =
        watch::channel::<Option<CrawlView>>(None);
    let (out_tx, mut out_rx) = unbounded_channel::<CrawlEvent>();

    let handle = CrawlerHandle { commands };

    let stream = iced::stream::channel(64, async move |mut output| {
        let login = Box::pin(async move {
            let state = CrawlerState::try_login(base_name, connection)
                .await
                .map_err(|e| e.to_string())?;
            let transport: Arc<dyn CrawlTransport> =
                Arc::new(SfTransport::new(Arc::new(state)));
            Ok(transport)
        });

        let service = tokio::spawn(run_crawler_service(
            server_id,
            job,
            threads,
            login,
            command_rx,
            out_tx,
            progress_tx,
            Duration::from_millis(50),
            Duration::from_millis(200),
        ));

        let mut out_open = true;
        let mut progress_open = true;
        loop {
            if !out_open && !progress_open {
                break;
            }
            tokio::select! {
                biased;
                event = out_rx.recv(), if out_open => {
                    match event {
                        Some(event) => {
                            if output
                                .send(event_to_message(event))
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                        None => out_open = false,
                    }
                }
                changed = progress_rx.changed(), if progress_open => {
                    match changed {
                        Ok(()) => {
                            let view = progress_rx
                                .borrow_and_update()
                                .clone();
                            if let Some(view) = view
                                && output
                                    .send(Message::Crawling(
                                        CrawlingMessage::Progress {
                                            server: server_id,
                                            view,
                                        },
                                    ))
                                    .await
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
        service.abort();
    });

    (handle, stream)
}

#[cfg(test)]
mod tests;
