pub mod app;
pub mod core;
pub mod features;
pub mod i18n;
mod logging;
pub mod model;
pub mod persist;
pub mod runtime;
pub mod ui;

/// Translate a Fluent message id, optionally with `name = value` arguments.
/// Missing ids and arguments are checked at compile time against the `en`
/// fallback catalog; `ftl-check` checks the other locales in CI.
#[macro_export]
macro_rules! t {
    ($id:literal) => {
        i18n_embed_fl::fl!(&*$crate::i18n::LOADER, $id)
    };
    ($id:literal, $($args:tt)*) => {
        i18n_embed_fl::fl!(&*$crate::i18n::LOADER, $id, $($args)*)
    };
}

pub use core::crawl_queue::*;
pub use core::hof::{CharacterInfo, HofIndex, PlayerIndex};
pub use core::ranking::{
    AttackTarget, PlayerCounts, calc_per_player_count, find_best,
};
pub use core::summary::CrawlView;

pub use app::{AccountPage, App, ClassIconData, ClassImages, Message, View};
use log::info;
pub use model::ids::{AccountID, AccountIdent, AttemptID, QueID, ServerID};
use model::player::{AccountInfo, AccountStatus, PlayerAuth};
pub use model::server::get_server_code;
pub use persist::{backup, config};

pub const PER_PAGE: usize = 51;

pub fn run() -> iced::Result {
    logging::init();
    info!("Starting up");

    let settings = iced::Settings {
        default_text_size: 13.0f32.into(),
        ..Default::default()
    };

    let mut window = iced::window::Settings {
        size: iced::Size::new(1280.0, 800.0),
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
