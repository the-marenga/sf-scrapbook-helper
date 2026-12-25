pub mod account;
pub mod crawling;
pub mod login;
pub mod overview;
pub mod settings;
pub mod system;

pub use account::Message as AccountMessage;
pub use crawling::Message as CrawlingMessage;
pub use login::Message as LoginMessage;
pub use overview::Message as OverviewMessage;
pub use settings::Message as SettingsMessage;
pub use system::Message as SystemMessage;

use iced::Task;

use crate::Helper;

#[derive(Debug, Clone)]
pub enum Message {
    Login(login::Message),
    Overview(overview::Message),
    Account(account::Message),
    Crawling(crawling::Message),
    Settings(settings::Message),
    System(system::Message),
}

impl Helper {
    pub fn handle_msg(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Login(msg) => login::update(
                &mut self.login_state, &mut self.servers, &mut self.config,
                &mut self.current_view, msg,
            ),
            Message::Overview(msg) => overview::update(
                &mut self.overview, &mut self.current_view, &mut self.servers,
                &mut self.login_state, msg,
            ),
            Message::Account(msg) => account::update(
                &mut self.servers, &self.config, &mut self.current_view, msg,
            ),
            Message::Crawling(msg) => crawling::update(
                &mut self.servers, &self.config, &self.current_view, msg,
            ),
            Message::Settings(msg) => {
                settings::update(&mut self.config, &mut self.current_view, msg)
            }
            Message::System(msg) => system::update(
                &mut self.class_images, &mut self.should_update, msg,
            ),
        }
    }
}
