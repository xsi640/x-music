pub const TITLEBAR_HEIGHT: f32 = 54.0;
pub const PLAYER_DOCK_HEIGHT: f32 = 76.0;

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
pub mod titlebar;

use std::rc::Rc;

use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, KeyDownEvent, Role, SharedString, Stateful,
    Toggled, Window, div, prelude::*, px,
};
use x_music_core::{CoverId, Playlist, Track};
use x_music_i18n::{format_number, format_track_count, tr, trf, MessageKey};

use crate::{a11y::{FocusKey, is_activation_key}, app::XMusicApp, covers, icons, theme::Theme};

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

/// Shared primary or secondary text action button.
pub(crate) fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = if primary {
        theme.accent_2
    } else {
        theme.panel_hover
    };
    let active_bg = if primary {
        theme.accent
    } else {
        theme.panel_active
    };
    let bg = if primary { theme.accent } else { theme.panel };
    let border = if primary {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if primary {
        theme.accent_ink
    } else {
        theme.text
    };
    let radius = theme.radius_md;
    let font = theme.ui_font(600.0);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .h(px(36.0))
        .px(px(15.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(12.5))
        .font(font)
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .child(label.into())
}

/// Shared page heading with a display title and muted subtitle.
pub(crate) fn page_header(theme: &Theme, title: impl Into<String>, subtitle: impl Into<String>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(28.0))
                .font(theme.display_font(700.0))
                .text_color(theme.text)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(19.0))
                .text_color(theme.text_muted)
                .child(subtitle.into()),
        )
}

/// Shared section heading with optional right-aligned metadata text.
pub(crate) fn section_title(
    theme: &Theme,
    title: impl Into<String>,
    meta: Option<String>,
) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(15.0))
                .font(theme.ui_font(650.0))
                .text_color(theme.text)
                .child(title.into()),
        );
    if let Some(meta) = meta {
        row = row.child(
            div()
                .text_size(px(11.5))
                .text_color(theme.text_faint)
                .child(meta),
        );
    }
    row
}

/// Data-driven track row shared across search, playlist, and library pages.
pub(crate) fn track_row(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    list_id: &'static str,
    track: &Track,
    index: usize,
    show_album: bool,
) -> AnyElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let compact = app.is_compact();
    let active = app.is_track_active(track.id);
    let is_playing = active && app.is_playing();
    let hi_res = XMusicApp::is_hi_res(track);
    let track_id = track.id;
    let liked = track.liked;
    let duration = app.format_time(track.duration_ms);
    let row_hover = theme.panel_hover;
    let title_color = if active { theme.accent } else { theme.text };
    let index_label = format_number(region, (index + 1) as u64);
    let play_element_id = format!("{list_id}-play-{}", track_id.0);
    let row_key = format!("{list_id}-row-{}", track_id.0);
    let like_element_id = format!("{list_id}-like-{}", track_id.0);
    let add_element_id = format!("{list_id}-add-{}", track_id.0);
    let play_key = FocusKey::scoped("track-row-play", format!("{list_id}:{}", track_id.0));
    let like_key = FocusKey::scoped("track-row-like", format!("{list_id}:{}", track_id.0));
    let add_key = FocusKey::scoped("track-row-add", format!("{list_id}:{}", track_id.0));
    let play_label = trf(
        locale,
        if is_playing {
            MessageKey::A11yPauseTrack
        } else {
            MessageKey::A11yPlayTrack
        },
        &[("title", track.title.as_str())],
    );
    let like_label = trf(
        locale,
        if liked {
            MessageKey::A11yUnlikeTrack
        } else {
            MessageKey::A11yLikeTrack
        },
        &[("title", track.title.as_str())],
    );
    let add_label = trf(
        locale,
        MessageKey::A11yAddTrackToPlaylist,
        &[("title", track.title.as_str())],
    );

    let index_color = if active {
        theme.accent
    } else {
        theme.text_faint
    };
    let mut play_area = div()
        .id(play_element_id)
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .items_center()
        .gap(px(12.0))
        .cursor_pointer()
        .rounded(px(theme.radius_sm))
        .a11y(app, cx, play_key, Role::Button, play_label, A11yState::None)
        .a11y_activate(cx, move |app, _, cx| app.play_track(track_id, cx))
        .child(
            div()
                .w(px(22.0))
                .flex_none()
                .flex()
                .justify_center()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(index_color)
                .when(is_playing, |el| {
                    el.child(icons::icon(icons::PAUSE, 12.0, theme.accent))
                })
                .when(!is_playing, |el| el.child(index_label)),
        )
        .child(covers::cover(track.cover, 38.0, theme.radius_sm))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.0))
                        .font(theme.ui_font(if active { 600.0 } else { 500.0 }))
                        .text_color(title_color)
                        .child(track.title.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(track.artist.clone()),
                ),
        );

    if show_album && !compact {
        play_area = play_area.child(
            div()
                .w(px(130.0))
                .flex_none()
                .truncate()
                .text_size(px(11.5))
                .text_color(theme.text_muted)
                .child(track.album.clone()),
        );
    }

    if !compact {
        let format_color = if hi_res { theme.accent } else { theme.text_faint };
        play_area = play_area.child(
            div()
                .w(px(94.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(format_color)
                .child(track.format.label()),
        );
    }

    if !compact {
        let duration_color = if active {
            theme.accent
        } else {
            theme.text_faint
        };
        play_area = play_area.child(
            div()
                .w(px(46.0))
                .flex_none()
                .flex()
                .justify_end()
                .text_size(px(11.5))
                .font(theme.mono_font(500.0))
                .text_color(duration_color)
                .child(duration),
        );
    }

    let like_color = if liked {
        theme.accent
    } else {
        theme.text_faint
    };
    let like_hover = theme.panel_hover;
    let like_active = theme.panel_active;
    let like_button = div()
        .id(like_element_id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(theme.radius_sm))
        .cursor_pointer()
        .hover(move |style| style.bg(like_hover))
        .active(move |style| style.bg(like_active))
        .a11y(
            app,
            cx,
            like_key,
            Role::Button,
            like_label,
            A11yState::Toggled(liked),
        )
        .a11y_activate(cx, move |app, _, cx| app.toggle_like(track_id, cx))
        .child(icons::icon(
            if liked {
                icons::HEART_FILLED
            } else {
                icons::HEART
            },
            16.0,
            like_color,
        ));

    let add_button = icon_button(add_element_id, icons::PLUS, 15.0, 32.0, &theme)
        .a11y(app, cx, add_key, Role::Button, add_label, A11yState::None)
        .a11y_activate(cx, move |app, window, cx| {
            app.open_add_to_playlist(track_id, window, cx)
        });

    div()
        .id(row_key)
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(54.0))
        .px(px(10.0))
        .rounded(px(theme.radius_md))
        .hover(move |style| style.bg(row_hover))
        .when(active, |el| el.bg(theme.active_row_bg()))
        .child(play_area)
        .child(like_button)
        .child(add_button)
        .into_any_element()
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

/// Compact playlist card shared by discover and search results.
pub(crate) fn playlist_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    playlist: &Playlist,
    id_prefix: &'static str,
) -> AnyElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let compact = app.is_compact();
    let playlist_id = playlist.id.clone();
    let name = playlist.name.clone();
    let description = playlist.description.clone();
    let track_count = playlist.track_ids.len();
    let pinned = playlist.pinned;
    let updated = app.format_updated(playlist.updated_days_ago);
    let covers: Vec<CoverId> = playlist
        .track_ids
        .iter()
        .filter_map(|id| app.state.library.track(*id).map(|track| track.cover))
        .take(4)
        .collect();
    let collage_size = if compact { 62.0 } else { 72.0 };
    let card_id = format!("{id_prefix}-{}", playlist.id.0);
    let hover_bg = theme.panel_hover;
    let border_hover = theme.border_strong;

    let mut meta = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(format_track_count(locale, track_count)),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(updated),
        );
    if pinned {
        meta = meta.child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_size(px(11.0))
                .text_color(theme.accent)
                .child(icons::icon(icons::STAR, 11.0, theme.accent))
                .child(tr(locale, MessageKey::PlaylistPinned)),
        );
    }

    let open_label = trf(
        locale,
        MessageKey::A11yOpenPlaylist,
        &[("name", playlist.name.as_str())],
    );
    let open_key = FocusKey::scoped("playlist-card-open", format!("{id_prefix}:{}", playlist.id.0));

    div()
        .id(card_id)
        .flex()
        .items_center()
        .gap(px(12.0))
        .p(px(12.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(border_hover))
        .a11y(app, cx, open_key, Role::Button, open_label, A11yState::None)
        .a11y_activate(cx, move |app, _, cx| app.open_playlist(playlist_id.clone(), cx))
        .child(covers::playlist_collage(
            &covers,
            collage_size,
            theme.radius_md,
            2.0,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.text)
                        .child(name),
                )
                .when(!description.trim().is_empty(), |el| {
                    el.child(
                        div()
                            .line_clamp(2)
                            .text_size(px(11.0))
                            .line_height(px(16.5))
                            .text_color(theme.text_muted)
                            .child(description),
                    )
                })
                .child(meta),
        )
        .child(icons::icon(icons::CHEV_RIGHT, 15.0, theme.text_faint))
        .into_any_element()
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
}
