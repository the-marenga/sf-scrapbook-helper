pub mod app;
pub mod backend;
pub mod domain;
pub mod fs_util;
pub mod login;
pub mod message;
pub mod overview;
pub mod player;
pub mod server;
pub mod ui;

mod update;

pub use app::{AccountPage, App, ClassIconData, ClassImages, View};
pub use domain::{
    backup, config,
    crawl_queue::{
        CrawlAction, CrawlJobState, CrawlerError, CrawlingOrder,
        FailureOutcome, PagePlayer, WorkerQue,
    },
    hof::{CharacterInfo, HofIndex},
    ids::{AccountID, AccountIdent, AttemptID, QueID, ServerID},
    ranking::{AttackTarget, calc_per_player_count, find_best},
    summary::CrawlView,
};
use log::info;
use log4rs::{
    append::{
        console::{ConsoleAppender, Target},
        file::FileAppender,
    },
    config::{Appender, Logger, Root},
    encode::pattern::PatternEncoder,
};
pub use server::get_server_code;
use crate::message::Message;
use player::{AccountInfo, AccountStatus, PlayerAuth};

pub const PER_PAGE: usize = 51;

pub fn run() -> iced::Result {
    let config = get_log_config();
    log4rs::init_config(config).unwrap();
    info!("Starting up");

    let settings = iced::Settings {
        default_text_size: 13.0f32.into(),
        ..Default::default()
    };

    let mut window = iced::window::Settings {
        min_size: Some(iced::Size::new(700.0, 700.0)),
        ..Default::default()
    };

    let raw_img = include_bytes!("../assets/icon.ico");
    let img =
        image::load_from_memory_with_format(raw_img, image::ImageFormat::Ico)
            .ok();
    if let Some(img) = img {
        let height = img.height();
        let width = img.width();
        let icon =
            iced::window::icon::from_rgba(img.into_bytes(), width, height).ok();
        window.icon = icon;
    }

    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .settings(settings)
        .window(window)
        .font(iced_aw::ICED_AW_FONT_BYTES)
        .run()
}

#[derive(Debug)]
struct IgnoreUpdateIgnored;

impl log4rs::filter::Filter for IgnoreUpdateIgnored {
    fn filter(&self, record: &log::Record<'_>) -> log4rs::filter::Response {
        if record.level() == log::Level::Warn
            && record.args().to_string().contains("Update ignored")
        {
            log4rs::filter::Response::Reject
        } else {
            log4rs::filter::Response::Neutral
        }
    }
}

fn get_log_config() -> log4rs::Config {
    let pattern = PatternEncoder::new(
        "{d(%Y-%m-%d %H:%M:%S)} | {({l}):5.5} | {M}:{L} | {m}{n}",
    );
    let stderr = ConsoleAppender::builder()
        .target(Target::Stderr)
        .encoder(Box::new(pattern.clone()))
        .build();

    let logfile = FileAppender::builder()
        .encoder(Box::new(pattern.clone()))
        .build("helper.log")
        .unwrap();

    let logger = log4rs::Config::builder()
        .appender(
            Appender::builder()
                .filter(Box::new(IgnoreUpdateIgnored))
                .build("logfile", Box::new(logfile)),
        )
        .appender(
            Appender::builder()
                .filter(Box::new(IgnoreUpdateIgnored))
                .build("stderr", Box::new(stderr)),
        );
    let root = Root::builder().appender("stderr");

    logger
        .logger(
            Logger::builder()
                .appender("logfile")
                .build("sf_scrapbook_helper", log::LevelFilter::Debug),
        )
        .logger(
            Logger::builder()
                .appender("logfile")
                .build("sf_api", log::LevelFilter::Warn),
        )
        .build(root.build(log::LevelFilter::Error))
        .unwrap()
}

#[cfg(test)]
mod server_code_tests {
    use super::get_server_code;

    #[test]
    fn formats_server_codes() {
        assert_eq!(get_server_code("https://f21.sfgame.net/"), "F21");
        assert_eq!(get_server_code("f1.sfgame.net"), "F1");
        assert_eq!(get_server_code("https://s10.sfgame.eu/"), "EU10");
        assert_eq!(get_server_code("s16.sfgame.eu"), "EU16");
        assert_eq!(get_server_code("https://gnarogrim.sfgame.net/"), "GNA");
        assert_eq!(get_server_code("stumblesteppe.sfgame.net"), "STU");
        assert_eq!(get_server_code("am1.sfgame.net"), "AM1");
        assert_eq!(get_server_code("s1.sfgame.de"), "DE1");
        assert_eq!(get_server_code(""), "");
    }
}
