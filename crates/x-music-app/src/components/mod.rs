pub const TITLEBAR_HEIGHT: f32 = 54.0;
pub const PLAYER_DOCK_HEIGHT: f32 = 76.0;

pub mod background;
pub mod create_playlist;
pub mod discover;
pub mod lyrics_panel;
pub mod overlays;
pub mod pages;
pub mod player_dock;
pub mod playlist_page;
pub mod search_page;
pub mod settings;
pub mod sidebar;
pub mod scrollbar;
pub mod titlebar;

use std::{rc::Rc, time::Duration};

use gpui::{
    Animation, AnimationExt, AnyView, App, ClickEvent, Context, Div, ElementId, Hsla, KeyDownEvent,
    Modifiers, Render, Role, SharedString, Stateful, Styled, Svg, TimedTransformation, Toggled,
    Transformation, Window, div, ease_out_quint, prelude::*, px,
};

use crate::{a11y::{FocusKey, is_activation_key}, app::XMusicApp, icons, theme::Theme};

/// Accessible state announced by a shared control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum A11yState {
    None,
    Selected(bool),
    Toggled(bool),
}

/// Deterministic accessibility id derived from a business-stable focus key.
pub(crate) fn accessibility_id_for_key(key: &FocusKey) -> SharedString {
    match key {
        FocusKey::Named(name) => format!("xmusic-{name}"),
        FocusKey::Scoped { namespace, id } => format!("xmusic-{namespace}-{id}"),
    }
    .into()
}

pub(crate) fn row_play_requested(click_count: Option<usize>) -> bool {
    match click_count {
        None => true,
        Some(count) => count >= 2,
    }
}

/// Rotating loading indicator driven by GPUI's scene clock. It automatically
/// stops when reduce-motion is enabled.
pub(crate) fn spinner_icon(size: f32, color: Hsla) -> Svg {
    icons::icon(icons::SPINNER, size, color).with_timed_transformation(
        TimedTransformation::rotation(Duration::from_millis(900), Transformation::default())
            .with_max_fps(60.0),
    )
}

/// Fade an element in over a short ease-out transition. GPUI renders the final
/// state directly when reduce-motion is active.
pub(crate) fn enter_fade<E>(
    id: &'static str,
    element: E,
    duration_ms: u64,
) -> impl IntoElement
where
    E: IntoElement + Styled + 'static,
{
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(duration_ms)).with_easing(ease_out_quint()),
        |element, delta| element.opacity(delta.clamp(0.0, 1.0)),
    )
}

/// Fade and rise a flex child into place. The offset is visual only and does
/// not affect layout or hit testing.
pub(crate) fn enter_rise<E>(
    id: &'static str,
    element: E,
    offset_px: f32,
    duration_ms: u64,
) -> impl IntoElement
where
    E: IntoElement + Styled + 'static,
{
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(duration_ms)).with_easing(ease_out_quint()),
        move |element, delta| {
            let progress = delta.clamp(0.0, 1.0);
            element
                .opacity(progress)
                .relative()
                .top(px(offset_px * (1.0 - progress)))
        },
    )
}

/// Theme-aware text tooltip used for truncation and icon-only controls.
struct TextTooltip {
    label: SharedString,
    theme: Theme,
}

impl Render for TextTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(340.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(self.theme.radius_sm))
            .border_1()
            .border_color(self.theme.border_strong)
            .bg(self.theme.panel_solid)
            .text_color(self.theme.text)
            .text_size(px(11.5))
            .line_height(px(17.0))
            .font(self.theme.ui_font(500.0))
            .shadow(self.theme.soft_shadow())
            .child(self.label.clone())
    }
}

pub(crate) fn text_tooltip(
    label: impl Into<SharedString>,
    theme: &Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = label.into();
    let theme = theme.clone();
    move |_window, cx| {
        let label = label.clone();
        let theme = theme.clone();
        cx.new(|_| TextTooltip { label, theme }).into()
    }
}

/// Shared focus, semantics, focus-ring, and activation toolkit for stateful
/// controls.
pub(crate) trait AccessibleControl: Sized {
    /// Attach a persistent focus handle, role, localized label, optional ARIA
    /// state, and a theme-aware keyboard focus ring.
    fn a11y(
        self,
        app: &mut XMusicApp,
        cx: &mut Context<XMusicApp>,
        key: FocusKey,
        role: Role,
        label: impl Into<SharedString>,
        state: A11yState,
    ) -> Stateful<Div>;

    /// Wire the same action to pointer click and Enter/Space activation.
    fn a11y_activate(
        self,
        cx: &mut Context<XMusicApp>,
        action: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>) + 'static,
    ) -> Stateful<Div>;

    /// Like `a11y_activate`, but forwards click modifiers to the pointer
    /// action so rows can support Ctrl/Cmd-toggle and Shift-range selection.
    /// Keyboard activation passes empty modifiers.
    fn a11y_activate_with_modifiers(
        self,
        cx: &mut Context<XMusicApp>,
        action: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>, Modifiers) + 'static,
    ) -> Stateful<Div>;

    fn a11y_activate_row(
        self,
        cx: &mut Context<XMusicApp>,
        action: impl Fn(
                &mut XMusicApp,
                &mut Window,
                &mut Context<XMusicApp>,
                Modifiers,
                Option<usize>,
            ) + 'static,
    ) -> Stateful<Div>;
}

impl AccessibleControl for Stateful<Div> {
    fn a11y(
        self,
        app: &mut XMusicApp,
        cx: &mut Context<XMusicApp>,
        key: FocusKey,
        role: Role,
        label: impl Into<SharedString>,
        state: A11yState,
    ) -> Stateful<Div> {
        let theme = app.theme().clone();
        let accessibility_id = accessibility_id_for_key(&key);
        let focus_handle = app.focus_handle(key, cx);
        let control = self
            .track_focus(&focus_handle)
            .role(role)
            .aria_label(label)
            .accessibility_id(accessibility_id)
            .focus_visible(move |style| {
                style
                    .border_1()
                    .border_color(theme.accent)
                    .shadow(vec![gpui::BoxShadow::new(
                        px(0.0),
                        px(0.0),
                        theme.accent.opacity(0.55),
                    )
                    .blur_radius(px(0.0))
                    .spread_radius(px(2.0))])
            });
        match state {
            A11yState::None => control,
            A11yState::Selected(selected) => control.aria_selected(selected),
            A11yState::Toggled(toggled) => control.aria_toggled(if toggled {
                Toggled::True
            } else {
                Toggled::False
            }),
        }
    }

    fn a11y_activate(
        self,
        cx: &mut Context<XMusicApp>,
        action: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>) + 'static,
    ) -> Stateful<Div> {
        let action: Rc<dyn Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>)> =
            Rc::new(action);
        let click_action = action.clone();
        let key_action = action;
        self.on_click(cx.listener(move |app, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            click_action(app, window, cx);
        }))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                return;
            }
            window.prevent_default();
            cx.stop_propagation();
            key_action(app, window, cx);
        }))
    }

    fn a11y_activate_with_modifiers(
        self,
        cx: &mut Context<XMusicApp>,
        action: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>, Modifiers) + 'static,
    ) -> Stateful<Div> {
        let action: Rc<
            dyn Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>, Modifiers),
        > = Rc::new(action);
        let click_action = action.clone();
        let key_action = action;
        self.on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
            cx.stop_propagation();
            click_action(app, window, cx, event.modifiers());
        }))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                return;
            }
            window.prevent_default();
            cx.stop_propagation();
            key_action(app, window, cx, Modifiers::default());
        }))
    }

    fn a11y_activate_row(
        self,
        cx: &mut Context<XMusicApp>,
        action: impl Fn(
                &mut XMusicApp,
                &mut Window,
                &mut Context<XMusicApp>,
                Modifiers,
                Option<usize>,
            ) + 'static,
    ) -> Stateful<Div> {
        let action: Rc<
            dyn Fn(
                &mut XMusicApp,
                &mut Window,
                &mut Context<XMusicApp>,
                Modifiers,
                Option<usize>,
            ),
        > = Rc::new(action);
        let click_action = action.clone();
        let key_action = action;
        self.on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
            cx.stop_propagation();
            click_action(
                app,
                window,
                cx,
                event.modifiers(),
                Some(event.click_count()),
            );
        }))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                return;
            }
            window.prevent_default();
            cx.stop_propagation();
            key_action(app, window, cx, Modifiers::default(), None);
        }))
    }
}

/// Shared square icon button used by dock and overlay controls.
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static [u8],
    icon_size: f32,
    box_size: f32,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = theme.panel_hover;
    let active_bg = theme.panel_active;
    let color = theme.text_muted;
    let radius = theme.radius_sm;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(box_size))
        .rounded(px(radius))
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .child(icons::icon(icon, icon_size, color))
}

/// Shared compact filter pill used by search, library, and settings sections.
pub(crate) fn pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = theme.panel_hover;
    let active_bg = theme.panel_active;
    let bg = if selected { theme.accent_soft } else { theme.panel };
    let border = if selected {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if selected { theme.accent } else { theme.text_muted };
    let radius = theme.radius_sm;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(30.0))
        .px(px(12.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(12.0))
        .font(theme.ui_font(500.0))
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .child(label.into())
}

/// Empty-state card used when a list has no rows.
pub(crate) fn empty_state(theme: &Theme, message: impl Into<String>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .w_full()
        .py(px(42.0))
        .px(px(24.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .text_center()
        .child(icons::icon(icons::INFO, 24.0, theme.text_faint))
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(19.0))
                .text_color(theme.text_muted)
                .child(message.into()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_ids_derive_from_business_focus_keys() {
        assert_eq!(
            accessibility_id_for_key(&FocusKey::named("player.play")).to_string(),
            "xmusic-player.play"
        );
        assert_eq!(
            accessibility_id_for_key(&FocusKey::scoped("track-row-play", "library:42"))
                .to_string(),
            "xmusic-track-row-play-library:42"
        );
        assert_ne!(
            accessibility_id_for_key(&FocusKey::scoped("track-row-play", "library:42")),
            accessibility_id_for_key(&FocusKey::scoped("track-row-like", "library:42"))
        );
    }

    #[test]
    fn accessible_state_distinguishes_selection_and_toggle() {
        assert_eq!(A11yState::Selected(true), A11yState::Selected(true));
        assert_ne!(A11yState::Selected(true), A11yState::Toggled(true));
        assert_ne!(A11yState::Toggled(true), A11yState::Toggled(false));
    }

    #[test]
    fn track_rows_play_on_double_click_or_keyboard_only() {
        assert!(row_play_requested(None));
        assert!(!row_play_requested(Some(1)));
        assert!(row_play_requested(Some(2)));
        assert!(row_play_requested(Some(3)));
    }
}
