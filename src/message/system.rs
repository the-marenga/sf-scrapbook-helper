use iced::Task;

use crate::{ClassIconData, ClassImages};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    UIActive,
    FontLoaded(Result<(), iced::font::Error>),
    ClassImagesLoaded(Vec<ClassIconData>),
    UpdateResult(bool),
    OpenLink(String),
}

pub fn update(
    class_images: &mut ClassImages,
    should_update: &mut bool,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::UIActive => {}
        Message::FontLoaded(_) => {}
        Message::ClassImagesLoaded(icons) => {
            class_images.update(icons);
        }
        Message::UpdateResult(update) => {
            *should_update = update;
        }
        Message::OpenLink(url) => {
            _ = open::that(url);
        }
    }
    Task::none()
}
