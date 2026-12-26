use iced::Task;

use super::Message as AppMessage;
use crate::{ClassIconData, ClassImages};

#[derive(Debug, Clone)]
pub enum Message {
    UIActive,
    FontLoaded(Result<(), iced::font::Error>),
    ClassImagesLoaded(Vec<ClassIconData>),
    UpdateResult(bool),
    OpenLink(String),
    FocusNext,
    FocusPrevious,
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
        Message::FocusNext => {
            return iced::widget::operation::focus_next::<AppMessage>();
        }
        Message::FocusPrevious => {
            return iced::widget::operation::focus_previous::<AppMessage>();
        }
    }
    Task::none()
}
