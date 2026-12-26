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

type PageHandler =
    Arc<dyn Fn(usize) -> Result<Vec<PagePlayer>, CrawlerError> + Send + Sync>;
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

async fn collect_until_finished(rx: &mut UnboundedReceiver<CrawlEvent>) {
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match rx.recv().await {
                Some(CrawlEvent::HofBatch { finished, .. }) => {
                    if finished {
                        return;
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
    .expect("timed out waiting for crawl finish");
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

    let job = job_with(&["Alice"], &[]);
    let hof = job.hof.clone();
    let mut h = start_service(job, 2, transport);
    collect_until_finished(&mut h.events).await;
    assert_eq!(hof.read().unwrap().player_info.len(), 1);
    assert!(
        hof.read()
            .unwrap()
            .player_info
            .values()
            .any(|c| c.name == "Alice")
    );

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

    let job = job_with(&["RateLimited"], &[]);
    let hof = job.hof.clone();
    let mut h = start_service(job, 1, transport);
    collect_until_finished(&mut h.events).await;
    assert_eq!(hof.read().unwrap().player_info.len(), 1);
    assert!(
        hof.read()
            .unwrap()
            .player_info
            .values()
            .any(|c| c.name == "RateLimited")
    );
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

    let job = job_with(
        &["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9"],
        &[],
    );
    let hof = job.hof.clone();
    let mut h = start_service(job, 1, transport);
    collect_until_finished(&mut h.events).await;
    assert_eq!(hof.read().unwrap().player_info.len(), 10);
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
    let job_hof = initial_job.hof.clone();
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
    collect_until_finished(&mut h.events).await;
    {
        let hof = job_hof.read().unwrap();
        assert_eq!(hof.player_info.len(), 1);
        assert!(hof.player_info.values().any(|c| c.name == "low"));
    }

    // Restore replaces the shared job HOF and emits a full HofReset event.
    let restored = job_with(&[], &[]);
    restored.hof.write().unwrap().insert(character("seed", 99));
    h.command()
        .send(CrawlCommand::Restore(Box::new(restored)))
        .unwrap();

    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match h.events.recv().await {
                Some(CrawlEvent::HofReset { .. }) => return,
                Some(CrawlEvent::HofBatch { .. }) => {}
                other => panic!("unexpected event: {other:?}"),
            }
        }
    })
    .await
    .expect("timed out waiting for HofReset");
    {
        let hof = job_hof.read().unwrap();
        assert_eq!(hof.player_info.len(), 1);
        assert!(hof.player_info.values().any(|c| c.name == "seed"));
    }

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
        char_handler: Arc::new(move |name, _| Ok(Some(character(name, 42)))),
        page_calls: page_calls.clone(),
        char_calls: char_calls.clone(),
        relog_count: Arc::new(AtomicUsize::new(0)),
    });

    let mut job = job_with(&[], &[]);
    job.que.self_init = true;
    let hof = job.hof.clone();
    let mut h = start_service(job, 2, transport);
    collect_until_finished(&mut h.events).await;
    assert_eq!(hof.read().unwrap().player_info.len(), 1);
    assert!(
        hof.read()
            .unwrap()
            .player_info
            .values()
            .any(|c| c.name == "FromPage")
    );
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

    let job = job_with(&["missing", "good"], &[]);
    let hof = job.hof.clone();
    let mut h = start_service(job, 1, transport);
    collect_until_finished(&mut h.events).await;
    assert_eq!(hof.read().unwrap().player_info.len(), 1);
    assert!(
        hof.read()
            .unwrap()
            .player_info
            .values()
            .any(|c| c.name == "good")
    );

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
