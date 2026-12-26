use iced::Task;

use crate::*;

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    UIActive,
    FontLoaded(Result<(), iced::font::Error>),
    ClassImagesLoaded(Vec<ClassIconData>),
    UpdateResult(bool),
    OpenLink(String),
}

impl Helper {
    pub(super) fn handle_system(
        &mut self,
        message: Message,
    ) -> Task<AppMessage> {
        match message {
            Message::UIActive => {}
            Message::FontLoaded(_) => {}
            Message::ClassImagesLoaded(icons) => {
                self.class_images.update(icons);
            }
            Message::UpdateResult(should_update) => {
                self.should_update = should_update;
            }
            Message::OpenLink(url) => {
                _ = open::that(url);
            }
        }
        Task::none()
    }
}
