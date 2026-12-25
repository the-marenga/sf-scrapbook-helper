use iced::{
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{Operation, Tree},
    },
    Element, Event, Rectangle, Size, Theme, Vector, keyboard, touch,
};

pub fn modal<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    overlay_content: impl Into<Element<'a, Message>>,
    open: bool,
    on_dismiss: Option<Message>,
) -> Element<'a, Message> {
    Element::new(Modal {
        content: content.into(),
        overlay: overlay_content.into(),
        open,
        on_dismiss,
    })
}

struct Modal<'a, Message> {
    content: Element<'a, Message>,
    overlay: Element<'a, Message>,
    open: bool,
    on_dismiss: Option<Message>,
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Modal<'_, Message>
where
    Message: Clone,
{
    fn size(&self) -> Size<iced::Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<iced::Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            limits,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::new(&self.overlay)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[
            self.content.as_widget(),
            self.overlay.as_widget(),
        ]);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        if !self.open {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                layout,
                renderer,
                operation,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        let mut children = tree.children.iter_mut();
        let content_tree = children.next().unwrap();
        let overlay_tree = children.next().unwrap();

        let content_overlay = self.content.as_widget_mut().overlay(
            content_tree,
            layout,
            renderer,
            viewport,
            translation,
        );
        let modal_overlay = if self.open {
            Some(overlay::Element::new(Box::new(ModalOverlay {
                overlay: &mut self.overlay,
                tree: overlay_tree,
                on_dismiss: self.on_dismiss.as_ref(),
                viewport: *viewport,
            })))
        } else {
            None
        };

        if content_overlay.is_some() || modal_overlay.is_some() {
            Some(
                overlay::Group::with_children(
                    content_overlay.into_iter().chain(modal_overlay).collect(),
                )
                .overlay(),
            )
        } else {
            None
        }
    }
}

struct ModalOverlay<'a, 'b, Message> {
    overlay: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    on_dismiss: Option<&'b Message>,
    viewport: Rectangle,
}

impl<Message> overlay::Overlay<Message, Theme, iced::Renderer>
    for ModalOverlay<'_, '_, Message>
where
    Message: Clone,
{
    fn layout(
        &mut self,
        renderer: &iced::Renderer,
        bounds: Size,
    ) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        self.overlay
            .as_widget_mut()
            .layout(self.tree, renderer, &limits)
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let bounds = layout.bounds();
        self.overlay.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &bounds,
        );
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.overlay
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let is_escape = matches!(
            event,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(
                    keyboard::key::Named::Escape
                ),
                ..
            })
        );
        let is_tab = matches!(
            event,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Tab),
                ..
            })
        );
        if is_escape {
            if let Some(message) = self.on_dismiss {
                shell.publish(message.clone());
            }
            shell.capture_event();
            return;
        }

        let card_bounds = layout
            .children()
            .next()
            .map(|child| child.bounds())
            .unwrap_or(layout.bounds());
        let is_press = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left | mouse::Button::Right
            )) | Event::Touch(touch::Event::FingerPressed { .. })
        );
        let over_card = cursor
            .position()
            .is_some_and(|position| card_bounds.contains(position));
        if is_press && !over_card {
            if let Some(message) = self.on_dismiss {
                shell.publish(message.clone());
            }
            shell.capture_event();
            return;
        }

        self.overlay.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &self.viewport,
        );
        if is_tab {
            // Let the app-level Tab subscription drive focus traversal;
            // the modal base is excluded from operations while open.
            return;
        }
        shell.capture_event();
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        let interaction = self.overlay.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &self.viewport,
            renderer,
        );
        if interaction == mouse::Interaction::None {
            mouse::Interaction::Idle
        } else {
            interaction
        }
    }

    fn overlay<'a>(
        &'a mut self,
        layout: Layout<'a>,
        renderer: &iced::Renderer,
    ) -> Option<overlay::Element<'a, Message, Theme, iced::Renderer>> {
        let viewport = self.viewport;
        self.overlay.as_widget_mut().overlay(
            self.tree,
            layout,
            renderer,
            &viewport,
            Vector::ZERO,
        )
    }
}
