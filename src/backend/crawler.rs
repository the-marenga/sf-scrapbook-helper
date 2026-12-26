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
        finished: bool,
    },
    HofReset {
        server: ServerID,
        characters: Vec<CharacterInfo>,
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
                        if events_tx
                            .send(CrawlEvent::HofReset {
                                server: server_id,
                                characters,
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
                    if events_tx
                        .send(CrawlEvent::HofBatch {
                            server: server_id,
                            characters,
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
            finished,
        } => Message::Crawling(CrawlingMessage::HofBatch {
            server,
            characters,
            finished,
        }),
        CrawlEvent::HofReset { server, characters } => {
            Message::Crawling(CrawlingMessage::HofReset { server, characters })
        }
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
mod tests {
    use std::{
        collections::BTreeMap,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::Duration,
    };

    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;
    use crate::domain::{
        crawl_queue::{CrawlerError, PagePlayer, WorkerQue},
        hof::{CharacterInfo, HofIndex},
        ids::QueID,
    };

    type PageHandler = Arc<
        dyn Fn(usize) -> Result<Vec<PagePlayer>, CrawlerError> + Send + Sync,
    >;
    type CharHandler = Arc<
        dyn Fn(&str, usize) -> Result<Option<CharacterInfo>, CrawlerError>
            + Send
            + Sync,
    >;

    struct FakeTransport {
        pages: usize,
        page_handler: PageHandler,
        char_handler: CharHandler,
        page_calls: Arc<AtomicUsize>,
        char_calls: Arc<AtomicUsize>,
        relog_count: Arc<AtomicUsize>,
    }

    impl FakeTransport {
        fn no_pages() -> PageHandler {
            Arc::new(|_| Ok(Vec::new()))
        }
    }

    impl CrawlTransport for FakeTransport {
        fn fetch_page(
            &self,
            page: usize,
        ) -> crate::backend::transport::BoxFuture<
            '_,
            Result<Vec<PagePlayer>, CrawlerError>,
        > {
            let n = self.page_calls.fetch_add(1, Ordering::SeqCst);
            let result = (self.page_handler)(page);
            let _ = n;
            Box::pin(async move { result })
        }

        fn fetch_character(
            &self,
            name: String,
        ) -> crate::backend::transport::BoxFuture<
            '_,
            Result<Option<CharacterInfo>, CrawlerError>,
        > {
            let n = self.char_calls.fetch_add(1, Ordering::SeqCst);
            let result = (self.char_handler)(&name, n);
            Box::pin(async move { result })
        }

        fn total_pages(&self) -> usize {
            self.pages
        }

        fn relog(&self) -> crate::backend::transport::BoxFuture<'_, ()> {
            self.relog_count.fetch_add(1, Ordering::SeqCst);
            Box::pin(async {})
        }
    }

    struct Harness {
        commands: Option<UnboundedSender<CrawlCommand>>,
        progress: watch::Receiver<Option<CrawlView>>,
        events: UnboundedReceiver<CrawlEvent>,
        join: JoinHandle<()>,
    }

    impl Harness {
        fn command(&self) -> &UnboundedSender<CrawlCommand> {
            self.commands.as_ref().expect("command sender")
        }

        async fn shutdown(mut self) {
            self.commands.take();
            tokio::time::timeout(Duration::from_secs(2), self.join)
                .await
                .expect("service did not stop")
                .expect("service task panicked");
        }
    }

    fn server_id() -> ServerID {
        ServerID(42)
    }

    fn empty_queue() -> WorkerQue {
        WorkerQue {
            que_id: QueID::new(),
            todo_pages: vec![],
            todo_accounts: vec![],
            invalid_pages: vec![],
            invalid_accounts: vec![],
            in_flight_pages: vec![],
            in_flight_accounts: Default::default(),
            order: CrawlingOrder::Random,
            lvl_skipped_accounts: BTreeMap::new(),
            guild_skipped_accounts: BTreeMap::new(),
            only_in_guild: false,
            min_level: 0,
            max_level: 9999,
            self_init: false,
        }
    }

    fn job_with(accounts: &[&str], pages: &[usize]) -> CrawlJobState {
        let mut que = empty_queue();
        que.todo_accounts = accounts.iter().map(|a| a.to_string()).collect();
        que.todo_pages = pages.to_vec();
        CrawlJobState::new(que, HofIndex::default())
    }

    fn character(name: &str, uid: u32) -> CharacterInfo {
        CharacterInfo {
            equipment: vec![],
            name: name.to_string(),
            uid,
            level: 150,
            stats: Some(123),
            fetch_date: None,
            class: None,
        }
    }

    fn start_service(
        job: CrawlJobState,
        threads: usize,
        transport: Arc<FakeTransport>,
    ) -> Harness {
        start_service_with_login(
            job,
            threads,
            Box::pin(async move { Ok(transport as Arc<dyn CrawlTransport>) }),
        )
    }

    fn start_service_with_login(
        job: CrawlJobState,
        threads: usize,
        login: LoginFuture,
    ) -> Harness {
        let (commands, command_rx) = unbounded_channel();
        let (events_tx, events) = unbounded_channel();
        let (progress_tx, progress) = watch::channel(None);
        let join = tokio::spawn(run_crawler_service(
            server_id(),
            job,
            threads,
            login,
            command_rx,
            events_tx,
            progress_tx,
            Duration::from_millis(2),
            Duration::from_millis(5),
        ));
        Harness {
            commands: Some(commands),
            progress,
            events,
            join,
        }
    }

    async fn wait_for_progress(
        rx: &mut watch::Receiver<Option<CrawlView>>,
        pred: impl Fn(&CrawlView) -> bool,
    ) -> CrawlView {
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Some(view) = rx.borrow_and_update().clone()
                    && pred(&view)
                {
                    return view;
                }
                if rx.changed().await.is_err() {
                    panic!("progress channel closed");
                }
            }
        })
        .await
        .expect("timed out waiting for progress")
    }

    async fn collect_until_finished(
        rx: &mut UnboundedReceiver<CrawlEvent>,
    ) -> Vec<CharacterInfo> {
        tokio::time::timeout(Duration::from_secs(2), async {
            let mut collected = Vec::new();
            loop {
                match rx.recv().await {
                    Some(CrawlEvent::HofBatch {
                        characters,
                        finished,
                        ..
                    }) => {
                        collected.extend(characters);
                        if finished {
                            return collected;
                        }
                    }
                    Some(CrawlEvent::Failed { error, .. }) => {
                        panic!("service failed: {error}");
                    }
                    Some(other) => panic!("unexpected event: {other:?}"),
                    None => panic!("event channel closed before finish"),
                }
            }
        })
        .await
        .expect("timed out waiting for crawl finish")
    }

    #[tokio::test]
    async fn service_crawls_characters_batches_hof_and_reports_progress() {
        let char_calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = char_calls.clone();
        let transport = Arc::new(FakeTransport {
            pages: 0,
            page_handler: FakeTransport::no_pages(),
            char_handler: Arc::new(move |name, _| Ok(Some(character(name, 7)))),
            page_calls: Arc::new(AtomicUsize::new(0)),
            char_calls: calls_ref,
            relog_count: Arc::new(AtomicUsize::new(0)),
        });

        let mut h = start_service(job_with(&["Alice"], &[]), 2, transport);
        let characters = collect_until_finished(&mut h.events).await;
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].name, "Alice");

        let view = wait_for_progress(&mut h.progress, |view| {
            view.crawled == 1 && view.remaining == 0
        })
        .await;
        assert_eq!(view.crawled, 1);
        assert_eq!(view.remaining, 0);
        assert_eq!(char_calls.load(Ordering::SeqCst), 1);

        h.shutdown().await;
    }

    #[tokio::test]
    async fn rate_limit_failure_requeues_and_retries_transparently() {
        let char_calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = char_calls.clone();
        let transport = Arc::new(FakeTransport {
            pages: 0,
            page_handler: FakeTransport::no_pages(),
            char_handler: Arc::new(move |name, attempt| {
                if attempt == 0 {
                    Err(CrawlerError::RateLimit)
                } else {
                    Ok(Some(character(name, 9)))
                }
            }),
            page_calls: Arc::new(AtomicUsize::new(0)),
            char_calls: calls_ref,
            relog_count: Arc::new(AtomicUsize::new(0)),
        });

        let mut h =
            start_service(job_with(&["RateLimited"], &[]), 1, transport);
        let characters = collect_until_finished(&mut h.events).await;
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].name, "RateLimited");
        assert_eq!(char_calls.load(Ordering::SeqCst), 2);

        let view = wait_for_progress(&mut h.progress, |view| {
            view.crawled == 1 && view.remaining == 0
        })
        .await;
        assert_eq!(view.invalid_accounts, Vec::<String>::new());

        h.shutdown().await;
    }

    #[tokio::test]
    async fn ten_generic_failures_trigger_relog_and_recover_failed_actions() {
        let char_calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = char_calls.clone();
        let relog_count = Arc::new(AtomicUsize::new(0));
        let relog_ref = relog_count.clone();
        let transport = Arc::new(FakeTransport {
            pages: 0,
            page_handler: FakeTransport::no_pages(),
            char_handler: Arc::new(move |name, attempt| {
                if attempt < 10 {
                    Err(CrawlerError::Generic("boom".into()))
                } else {
                    let uid = name
                        .strip_prefix('p')
                        .and_then(|n| n.parse::<u32>().ok())
                        .unwrap_or(0);
                    Ok(Some(character(name, uid)))
                }
            }),
            page_calls: Arc::new(AtomicUsize::new(0)),
            char_calls: calls_ref,
            relog_count: relog_ref,
        });

        let mut h = start_service(
            job_with(
                &["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9"],
                &[],
            ),
            1,
            transport,
        );
        let characters = collect_until_finished(&mut h.events).await;
        assert_eq!(characters.len(), 10);
        assert_eq!(relog_count.load(Ordering::SeqCst), 1);
        assert_eq!(char_calls.load(Ordering::SeqCst), 20);

        let view = wait_for_progress(&mut h.progress, |view| {
            view.crawled == 10 && view.remaining == 0
        })
        .await;
        assert!(view.invalid_accounts.is_empty());

        h.shutdown().await;
    }

    #[tokio::test]
    async fn service_applies_typed_commands_and_replaces_hof_on_restore() {
        let char_calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = char_calls.clone();
        let transport = Arc::new(FakeTransport {
            pages: 0,
            page_handler: FakeTransport::no_pages(),
            char_handler: Arc::new(move |name, _| Ok(Some(character(name, 3)))),
            page_calls: Arc::new(AtomicUsize::new(0)),
            char_calls: calls_ref,
            relog_count: Arc::new(AtomicUsize::new(0)),
        });

        let mut initial_job = job_with(&[], &[]);
        initial_job
            .que
            .lvl_skipped_accounts
            .insert(5, vec!["low".to_string()]);
        let mut h = start_service(initial_job, 1, transport);

        h.command()
            .send(CrawlCommand::SetMinMax { min: 20, max: 100 })
            .unwrap();
        let view = wait_for_progress(&mut h.progress, |view| {
            view.min_level == 20 && view.max_level == 100
        })
        .await;
        assert_eq!(view.min_level, 20);

        // The re-queued low-level account gets fetched and completes.
        let characters = collect_until_finished(&mut h.events).await;
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].name, "low");

        // Restore replaces the job and emits a full HofReset snapshot.
        let mut restored = job_with(&[], &[]);
        let mut restored_hof = HofIndex::default();
        restored_hof.insert(character("seed", 99));
        restored.hof = restored_hof;
        h.command()
            .send(CrawlCommand::Restore(Box::new(restored)))
            .unwrap();

        let reset = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                match h.events.recv().await {
                    Some(CrawlEvent::HofReset { characters, .. }) => {
                        return characters;
                    }
                    Some(CrawlEvent::HofBatch { .. }) => {}
                    other => panic!("unexpected event: {other:?}"),
                }
            }
        })
        .await
        .expect("timed out waiting for HofReset");
        assert_eq!(reset.len(), 1);
        assert_eq!(reset[0].name, "seed");

        h.shutdown().await;
    }

    #[tokio::test]
    async fn service_initializes_todo_pages_and_crawls_page_players() {
        let page_calls = Arc::new(AtomicUsize::new(0));
        let char_calls = Arc::new(AtomicUsize::new(0));
        let transport = Arc::new(FakeTransport {
            pages: 1,
            page_handler: Arc::new(|_| {
                Ok(vec![PagePlayer {
                    name: "FromPage".to_string(),
                    level: 150,
                    has_guild: true,
                }])
            }),
            char_handler: Arc::new(move |name, _| {
                Ok(Some(character(name, 42)))
            }),
            page_calls: page_calls.clone(),
            char_calls: char_calls.clone(),
            relog_count: Arc::new(AtomicUsize::new(0)),
        });

        let mut job = job_with(&[], &[]);
        job.que.self_init = true;
        let mut h = start_service(job, 2, transport);
        let characters = collect_until_finished(&mut h.events).await;
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].name, "FromPage");
        assert_eq!(page_calls.load(Ordering::SeqCst), 1);
        assert_eq!(char_calls.load(Ordering::SeqCst), 1);

        let view = wait_for_progress(&mut h.progress, |view| {
            view.crawled == 1 && view.remaining == 0
        })
        .await;
        assert_eq!(view.crawled, 1);

        h.shutdown().await;
    }

    #[tokio::test]
    async fn missing_character_result_is_reported_in_read_model() {
        let char_calls = Arc::new(AtomicUsize::new(0));
        let transport = Arc::new(FakeTransport {
            pages: 0,
            page_handler: FakeTransport::no_pages(),
            char_handler: Arc::new(|name, _| {
                if name == "missing" {
                    Ok(None)
                } else {
                    Ok(Some(character(name, 11)))
                }
            }),
            page_calls: Arc::new(AtomicUsize::new(0)),
            char_calls: char_calls.clone(),
            relog_count: Arc::new(AtomicUsize::new(0)),
        });

        let mut h =
            start_service(job_with(&["missing", "good"], &[]), 1, transport);
        let characters = collect_until_finished(&mut h.events).await;
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].name, "good");

        let view = wait_for_progress(&mut h.progress, |view| {
            view.crawled == 1
                && view.remaining == 0
                && view.invalid_accounts == vec!["missing".to_string()]
        })
        .await;
        assert_eq!(view.invalid_accounts, vec!["missing".to_string()]);

        h.shutdown().await;
    }

    #[tokio::test]
    async fn save_backup_command_emits_result_event() {
        let dir = crate::fs_util::TempDir::new("crawler-save-backup");
        let ident = dir
            .path()
            .join("saved")
            .to_str()
            .expect("utf-8 temp path")
            .to_string();
        let transport = Arc::new(FakeTransport {
            pages: 0,
            page_handler: FakeTransport::no_pages(),
            char_handler: Arc::new(|name, _| Ok(Some(character(name, 5)))),
            page_calls: Arc::new(AtomicUsize::new(0)),
            char_calls: Arc::new(AtomicUsize::new(0)),
            relog_count: Arc::new(AtomicUsize::new(0)),
        });

        let mut h = start_service(job_with(&["saved"], &[]), 1, transport);
        h.command()
            .send(CrawlCommand::SaveBackup(ident.clone()))
            .unwrap();

        let error = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                match h.events.recv().await {
                    Some(CrawlEvent::BackupDone { error, .. }) => return error,
                    Some(CrawlEvent::HofBatch { .. }) => {}
                    Some(other) => panic!("unexpected event: {other:?}"),
                    None => panic!("event channel closed"),
                }
            }
        })
        .await
        .expect("timed out waiting for backup result");
        assert_eq!(error, None);
        assert!(std::path::PathBuf::from(format!("{ident}.zhof")).exists());

        h.shutdown().await;
    }

    #[tokio::test]
    async fn worker_pool_resize_starts_and_retires_idle_workers() {
        let transport: Arc<dyn CrawlTransport> = Arc::new(FakeTransport {
            pages: 0,
            page_handler: FakeTransport::no_pages(),
            char_handler: Arc::new(|_, _| Ok(None)),
            page_calls: Arc::new(AtomicUsize::new(0)),
            char_calls: Arc::new(AtomicUsize::new(0)),
            relog_count: Arc::new(AtomicUsize::new(0)),
        });
        let (events, _rx) = unbounded_channel();
        let mut pool = WorkerPool::new(0);
        pool.set_target(3, Some(&transport), Some(&events));
        assert_eq!(pool.workers.len(), 3);
        assert_eq!(pool.idle.len(), 3);

        pool.set_target(1, Some(&transport), Some(&events));
        assert_eq!(pool.workers.len(), 1);
        assert_eq!(pool.idle.len(), 1);

        pool.set_target(2, Some(&transport), Some(&events));
        assert_eq!(pool.workers.len(), 2);
        assert_eq!(pool.idle.len(), 2);

        pool.stop_all();
        assert!(pool.workers.is_empty());
        assert!(pool.idle.is_empty());
        assert!(!pool.has_busy());
    }

    #[tokio::test]
    async fn login_failure_emits_failed_event_and_stops() {
        let (commands, command_rx) = unbounded_channel();
        let (events_tx, mut events) = unbounded_channel();
        let (progress_tx, _progress) = watch::channel(None);
        let login = Box::pin(async move {
            Err::<Arc<dyn CrawlTransport>, String>("no login".into())
        });
        let join = tokio::spawn(run_crawler_service(
            server_id(),
            job_with(&[], &[]),
            1,
            login,
            command_rx,
            events_tx,
            progress_tx,
            Duration::from_millis(2),
            Duration::from_millis(5),
        ));

        let event = tokio::time::timeout(Duration::from_secs(2), events.recv())
            .await
            .expect("timed out waiting for failure")
            .expect("event channel closed");
        match event {
            CrawlEvent::Failed { error, .. } => assert_eq!(error, "no login"),
            other => panic!("unexpected event: {other:?}"),
        }
        tokio::time::timeout(Duration::from_secs(2), join)
            .await
            .expect("service did not stop")
            .expect("service task panicked");
        drop(commands);
    }
}
