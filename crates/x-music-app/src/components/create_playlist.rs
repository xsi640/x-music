use std::rc::Rc;

use gpui::{Context, KeyDownEvent, Role, Toggled, Window, div, prelude::*, px};
use x_music_core::{CoverId, Track, TrackId};
use x_music_i18n::{MessageKey, format_number, format_total_duration, tr, trf};

use crate::{
    a11y::is_activation_key,
    app::{ModalFocusKey, XMusicApp, list_focus_move_for_key, list_focus_target},
    components::{AccessibleControl, enter_fade, enter_rise, icon_button, pages, scrollbar},
    covers, icons,
};

const CREATE_NAME_LIMIT: usize = 48;
const CREATE_DESC_LIMIT: usize = 140;

fn char_count_and_over_limit(content: &str, limit: usize) -> (usize, bool) {
    let count = content.chars().count();
    (count, count > limit)
}

fn show_preview_details(compact: bool, modal_height: f32) -> bool {
    !compact && modal_height >= 500.0
}

/// Modal dialog for naming a new playlist and selecting its tracks in order.
pub fn render(
    app: &mut XMusicApp,
    window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let compact = app.is_compact();
    let wide = app.is_wide();
    let modal_width = if compact {
        820.0_f32.min(app.width - 48.0)
    } else if wide {
        860.0_f32.min(app.width - 48.0)
    } else {
        840.0_f32.min(app.width - 48.0)
    }
    .max(320.0);
    let viewport_height = {
        let height = f32::from(window.viewport_size().height);
        if height > 0.0 { height } else { 720.0 }
    };
    let modal_height = (viewport_height - 40.0).clamp(360.0, 560.0);
    let body_pad = if wide { 24.0 } else if compact { 16.0 } else { 20.0 };
    let column_gap = if wide { 20.0 } else { 16.0 };
    let left_width = if wide { 288.0 } else if compact { 244.0 } else { 266.0 };
    let cover_size = if wide { 140.0 } else if compact { 112.0 } else { 124.0 };
    let selected_list_height = if wide { 102.0 } else if compact { 84.0 } else { 92.0 };

    let selected_ids = app.selected_create_tracks.clone();
    let selected_tracks: Vec<Track> = selected_ids
        .iter()
        .filter_map(|id| app.state.library.track(*id).cloned())
        .collect();
    let candidates: Vec<Track> = app.create_candidates().into_iter().cloned().collect();
    let candidate_ids: Rc<Vec<TrackId>> =
        Rc::new(candidates.iter().map(|track| track.id).collect());
    let error = app.create_error;

    let name_content = app.create_name_input.read(cx).content().to_string();
    let desc_content = app.create_desc_input.read(cx).content().to_string();
    let (name_length, name_over_limit) = char_count_and_over_limit(&name_content, CREATE_NAME_LIMIT);
    let (desc_length, desc_over_limit) =
        char_count_and_over_limit(&desc_content, CREATE_DESC_LIMIT);
    let trimmed_name = name_content.trim();
    let has_name = !trimmed_name.is_empty();
    let preview_title = if has_name {
        trimmed_name.to_owned()
    } else {
        tr(locale, MessageKey::CreateNamePlaceholder).to_owned()
    };
    let name_counter_current = format_number(region, name_length as u64);
    let name_counter_limit = format_number(region, CREATE_NAME_LIMIT as u64);
    let desc_counter_current = format_number(region, desc_length as u64);
    let desc_counter_limit = format_number(region, CREATE_DESC_LIMIT as u64);

    let name_input = app.create_name_input.clone();
    let desc_input = app.create_desc_input.clone();
    let filter_input = app.create_filter_input.clone();
    let create_scroll = app.create_scroll.clone();
    let create_details_scroll = app.create_details_scroll.clone();
    let create_selected_scroll = app.create_selected_scroll.clone();
    let create_body_scroll = app.create_body_scroll.clone();
    let container_focus = app.modal_focus_handle(ModalFocusKey::CreateContainer, cx);
    let close_focus = app.modal_focus_handle(ModalFocusKey::CreateClose, cx);
    let cancel_focus = app.modal_focus_handle(ModalFocusKey::CreateCancel, cx);
    let submit_focus = app.modal_focus_handle(ModalFocusKey::CreateSubmit, cx);
    let focus_bg = theme.accent_soft;
    let focus_border = theme.accent_border;

    let total_duration_ms: u32 = selected_tracks
        .iter()
        .fold(0u32, |total, track| total.saturating_add(track.duration_ms));
    let total_duration = format_total_duration(locale, total_duration_ms);
    let selected_count_text = trf(
        locale,
        MessageKey::CreateSelectedCount,
        &[("count", &format_number(region, selected_tracks.len() as u64))],
    );
    let curator_line = trf(
        locale,
        MessageKey::PlaylistCreatedBy,
        &[("name", tr(locale, MessageKey::CommonYou))],
    );

    let mut preview_covers: Vec<CoverId> = Vec::with_capacity(4);
    let mut preview_cover_paths = Vec::with_capacity(4);
    let preview_tracks: Vec<&Track> = if selected_tracks.is_empty() {
        app.state.library.visible_tracks()
    } else {
        selected_tracks.iter().collect()
    };
    for track in preview_tracks {
        if !preview_covers.contains(&track.cover) {
            preview_covers.push(track.cover);
            preview_cover_paths.push(
                app.track_cover_path(track.id)
                    .map(|path| path.to_path_buf()),
            );
            if preview_covers.len() == 4 {
                break;
            }
        }
    }
    let collage_gap = if wide { 3.0 } else { 2.0 };
    let collage = pages::themed_collage(
        &theme,
        &preview_covers,
        &preview_cover_paths,
        cover_size,
        theme.radius_md,
        collage_gap,
    );
    let show_preview_details = show_preview_details(compact, modal_height);
    let cover_frame = div()
        .relative()
        .p(px(3.0))
        .rounded(px(theme.radius_md + 3.0))
        .border_1()
        .border_color(theme.border_strong.opacity(0.6))
        .bg(theme.panel_strong.opacity(0.45))
        .child(collage);

    let preview_card = if show_preview_details {
        div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .px(px(14.0))
            .pt(px(18.0))
            .pb(px(13.0))
            .rounded(px(theme.radius_lg))
            .border_1()
            .border_color(theme.border)
            .bg(theme.panel)
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .h(px(3.0))
                    .bg(theme.accent_gradient()),
            )
            .child(
                div()
                    .absolute()
                    .right(px(-22.0))
                    .top(px(-22.0))
                    .size(px(76.0))
                    .rounded_full()
                    .bg(theme.accent_soft),
            )
            .child(cover_frame)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .w_full()
                            .line_clamp(2)
                            .text_center()
                            .text_size(px(20.0))
                            .line_height(px(26.0))
                            .font(theme.display_font(700.0))
                            .text_color(if has_name { theme.text } else { theme.text_tertiary })
                            .child(preview_title),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(px(11.5))
                            .line_height(px(17.0))
                            .text_color(theme.text_muted)
                            .child(curator_line),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_wrap()
                    .gap(px(7.0))
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.accent_border)
                    .bg(theme.accent_soft)
                    .text_size(px(11.5))
                    .font(theme.ui_font(550.0))
                    .text_color(theme.accent)
                    .child(selected_count_text.clone())
                    .child(pages::meta_dot(&theme))
                    .child(total_duration.clone()),
            )
    } else {
        div()
            .w_full()
            .flex()
            .justify_center()
            .px(px(8.0))
            .py(px(4.0))
            .child(cover_frame)
    };

    let name_label_row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(12.0))
                .font(theme.ui_font(600.0))
                .text_color(theme.text)
                .child(tr(locale, MessageKey::CreateNameLabel)),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(if name_over_limit { theme.danger } else { theme.text_tertiary })
                .child(name_counter_current)
                .child(pages::meta_dot(&theme))
                .child(name_counter_limit),
        );

    let desc_label_row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(12.0))
                .font(theme.ui_font(600.0))
                .text_color(theme.text)
                .child(tr(locale, MessageKey::CreateDescriptionLabel)),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(if desc_over_limit { theme.danger } else { theme.text_tertiary })
                .child(desc_counter_current)
                .child(pages::meta_dot(&theme))
                .child(desc_counter_limit),
        );

    let details_scroll = div()
        .id("create-details-scroll")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .track_scroll(&create_details_scroll)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .pr(px(12.0))
        .child(preview_card)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(name_label_row)
                .child(name_input)
                .when(name_over_limit, |el| {
                    el.child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(theme.danger)
                            .child(tr(locale, MessageKey::CreateNameTooLong)),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(desc_label_row)
                .child(desc_input)
                .when(desc_over_limit, |el| {
                    el.child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(theme.danger)
                            .child(tr(locale, MessageKey::CreateDescriptionTooLong)),
                    )
                }),
        );

    let details_scroll_view = div()
        .relative()
        .flex()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex_col()
        .child(details_scroll)
        .children(scrollbar::vertical(
            app,
            cx,
            "xmusic-create-details-scrollbar",
            &create_details_scroll,
            &theme,
            0.0,
            0.0,
        ));

    let details_column = div()
        .when(compact, |el| el.w_full())
        .when(!compact, |el| el.w(px(left_width)).h_full())
        .flex_none()
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .child(details_scroll_view);

    let mut selected_rows = Vec::new();
    for (index, track) in selected_tracks.iter().enumerate() {
        let track_id = track.id;
        let title = track.title.clone();
        let artist = track.artist.clone();
        let cover = track.cover;
        let cover_path = app.track_cover_path(track_id).map(|path| path.to_path_buf());
        let order = format_number(region, (index + 1) as u64);
        let remove_hover = theme.danger.opacity(0.12);
        let remove_focus = app.modal_focus_handle(ModalFocusKey::CreateRemove(track_id), cx);
        let remove_label = trf(
            locale,
            MessageKey::A11yRemoveTrack,
            &[("title", title.as_str())],
        );
        let remove_button = div()
            .id(format!("create-remove-{}", track_id.0))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(30.0))
            .rounded(px(theme.radius_sm))
            .border_1()
            .border_color(theme.border.opacity(0.0))
            .cursor_pointer()
            .hover(move |style| style.bg(remove_hover))
            .track_focus(&remove_focus)
            .tab_stop(true)
            .role(Role::Button)
            .accessibility_id(format!("create-remove-{}", track_id.0))
            .aria_label(remove_label)
            .aria_description(title.clone())
            .focus_visible(move |style| style.bg(focus_bg).border_color(focus_border))
            .on_click(cx.listener(move |app, _, _, cx| app.toggle_create_track(track_id, cx)))
            .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
                if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                    return;
                }
                window.prevent_default();
                cx.stop_propagation();
                app.toggle_create_track(track_id, cx);
            }))
            .child(icons::icon(icons::CLOSE, 13.0, theme.text_muted));
        selected_rows.push(
            div()
                .id(format!("create-selected-{}", track_id.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .min_h(px(42.0))
                .pl(px(7.0))
                .pr(px(3.0))
                .py(px(4.0))
                .rounded(px(theme.radius_sm))
                .child(
                    div()
                        .flex_none()
                        .w(px(22.0))
                        .flex()
                        .justify_center()
                        .text_size(px(11.5))
                        .font(theme.mono_font(650.0))
                        .text_color(theme.accent)
                        .child(order),
                )
                .child(covers::track_cover(
                    cover,
                    cover_path.as_deref(),
                    28.0,
                    theme.radius_sm,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.0))
                                .font(theme.ui_font(550.0))
                                .text_color(theme.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.text_muted)
                                .child(artist),
                        ),
                )
                .child(remove_button),
        );
    }

    let selected_panel_body = if selected_rows.is_empty() {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(11.0))
            .py(px(10.0))
            .text_size(px(11.5))
            .line_height(px(17.0))
            .text_color(theme.text_tertiary)
            .child(icons::icon(icons::DISC, 16.0, theme.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(tr(locale, MessageKey::CreateEmptySelection)),
            )
            .into_any_element()
    } else {
        let selected_scroll_area = div()
            .id("create-selected-list")
            .flex()
            .flex_col()
            .gap(px(1.0))
            .max_h(px(selected_list_height))
            .overflow_y_scroll()
            .track_scroll(&create_selected_scroll)
            .p(px(5.0))
            .pr(px(12.0))
            .children(selected_rows);
        div()
            .relative()
            .flex()
            .w_full()
            .flex_col()
            .child(selected_scroll_area)
            .children(scrollbar::vertical(
                app,
                cx,
                "xmusic-create-selected-scrollbar",
                &create_selected_scroll,
                &theme,
                2.0,
                0.0,
            ))
            .into_any_element()
    };

    let selected_panel = div()
        .flex()
        .flex_col()
        .w_full()
        .flex_none()
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(if selected_tracks.is_empty() {
            theme.border
        } else {
            theme.accent_border
        })
        .bg(theme.panel)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .px(px(11.0))
                .py(px(7.0))
                .border_b_1()
                .border_color(theme.divider)
                .child(
                    div()
                        .text_size(px(11.5))
                        .font(theme.ui_font(600.0))
                        .text_color(if selected_tracks.is_empty() {
                            theme.text_muted
                        } else {
                            theme.accent
                        })
                        .child(selected_count_text),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.0))
                        .font(theme.mono_font(500.0))
                        .text_color(theme.text_muted)
                        .child(total_duration),
                ),
        )
        .child(selected_panel_body);

    let mut candidate_rows = Vec::new();
    for (candidate_index, track) in candidates.iter().enumerate() {
        let track_id = track.id;
        let candidate_ids_for_keys = Rc::clone(&candidate_ids);
        let selected_position = selected_ids.iter().position(|id| *id == track_id);
        let selected = selected_position.is_some();
        let title = track.title.clone();
        let artist = track.artist.clone();
        let cover = track.cover;
        let cover_path = app.track_cover_path(track_id).map(|path| path.to_path_buf());
        let duration = app.format_time(track.duration_ms);
        let format_label = track.format.label();
        let hi_res = XMusicApp::is_hi_res(track);
        let row_hover = if selected {
            theme.panel_active
        } else {
            theme.panel_hover
        };
        let row_focus = app.modal_focus_handle(ModalFocusKey::CreateCandidate(track_id), cx);
        let candidate_focus_bg = theme.panel_active;
        let candidate_label = trf(
            locale,
            if selected {
                MessageKey::A11yDeselectTrack
            } else {
                MessageKey::A11ySelectTrack
            },
            &[("title", title.as_str())],
        );
        let indicator = if let Some(position) = selected_position {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded(px(theme.radius_sm))
                .border_1()
                .border_color(theme.accent)
                .bg(theme.accent)
                .text_size(px(11.5))
                .font(theme.mono_font(700.0))
                .text_color(theme.accent_ink)
                .child(format_number(region, (position + 1) as u64))
        } else {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded(px(theme.radius_sm))
                .border_1()
                .border_color(theme.border)
                .bg(theme.panel)
                .child(icons::icon(icons::PLUS, 13.0, theme.text_tertiary))
        };
        let row = div()
            .id(format!("create-candidate-{}", track_id.0))
            .flex()
            .items_center()
            .gap(px(9.0))
            .min_h(px(54.0))
            .px(px(8.0))
            .py(px(7.0))
            .rounded(px(theme.radius_md))
            .border_1()
            .border_color(if selected {
                theme.accent_border
            } else {
                theme.border.opacity(0.72)
            })
            .bg(if selected { theme.panel_active } else { theme.panel })
            .when(selected, |el| el.bg(theme.active_row_bg()))
            .cursor_pointer()
            .hover(move |style| style.bg(row_hover))
            .track_focus(&row_focus)
            .tab_stop(true)
            .role(Role::CheckBox)
            .accessibility_id(format!("create-candidate-{}", track_id.0))
            .aria_label(candidate_label)
            .aria_description(artist.clone())
            .aria_toggled(if selected { Toggled::True } else { Toggled::False })
            .focus_visible(move |style| {
                style
                    .bg(candidate_focus_bg)
                    .border_color(focus_border)
            })
            .a11y_activate(cx, move |app, _, cx| app.toggle_create_track(track_id, cx))
            .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
                if app.ime_is_composing(window, cx) {
                    return;
                }
                let Some(movement) = list_focus_move_for_key(
                    &event.keystroke.key,
                    &event.keystroke.modifiers,
                ) else {
                    return;
                };
                let Some(target) = list_focus_target(
                    Some(candidate_index),
                    candidate_ids_for_keys.len(),
                    movement,
                ) else {
                    return;
                };
                window.prevent_default();
                cx.stop_propagation();
                app.create_scroll.scroll_to_item(target);
                let target_track_id = candidate_ids_for_keys[target];
                let handle =
                    app.modal_focus_handle(ModalFocusKey::CreateCandidate(target_track_id), cx);
                window.focus(&handle, cx);
            }))
            .child(indicator)
            .child(covers::track_cover(
                cover,
                cover_path.as_deref(),
                36.0,
                theme.radius_sm,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(1.5))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .font(theme.ui_font(if selected { 650.0 } else { 550.0 }))
                            .text_color(if selected { theme.accent } else { theme.text })
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child(artist),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.0))
                    .when(hi_res, |el| {
                        el.child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .h(px(20.0))
                                .px(px(6.0))
                                .rounded(px(theme.radius_sm))
                                .border_1()
                                .border_color(theme.accent_border)
                                .bg(theme.accent_soft)
                                .text_size(px(11.0))
                                .font(theme.label_font(600.0))
                                .text_color(theme.accent)
                                .child(tr(locale, MessageKey::LibraryFilterHiRes)),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.0))
                            .font(theme.mono_font(550.0))
                            .text_color(theme.text_muted)
                            .child(format_label),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .font(theme.mono_font(500.0))
                            .text_color(theme.text_tertiary)
                            .child(duration),
                    ),
            );
        candidate_rows.push(row);
    }

    let candidate_area = if candidates.is_empty() {
        div()
            .id("create-candidate-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&create_scroll)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(7.0))
            .px(px(20.0))
            .py(px(28.0))
            .text_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(42.0))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.panel)
                    .child(icons::icon(icons::SEARCH, 18.0, theme.text_tertiary)),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .font(theme.ui_font(600.0))
                    .text_color(theme.text)
                    .child(tr(locale, MessageKey::CreateCandidatesEmptyTitle)),
            )
            .child(
                div()
                    .max_w(px(360.0))
                    .text_size(px(11.5))
                    .line_height(px(17.0))
                    .text_color(theme.text_muted)
                    .child(tr(locale, MessageKey::CreateCandidatesEmptyBody)),
            )
            .into_any_element()
    } else {
        let candidate_scroll_area = div()
            .id("create-candidate-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&create_scroll)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .pr(px(12.0))
            .children(candidate_rows);
        div()
            .relative()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex_col()
            .child(candidate_scroll_area)
            .children(scrollbar::vertical(
                app,
                cx,
                "xmusic-create-candidate-scrollbar",
                &create_scroll,
                &theme,
                2.0,
                0.0,
            ))
            .into_any_element()
    };

    let right_column = div()
        .when(compact, |el| el.w_full())
        .when(!compact, |el| el.flex_1().h_full())
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .line_height(px(21.0))
                        .font(theme.ui_font(650.0))
                        .text_color(theme.text)
                        .child(tr(locale, MessageKey::CreateSelectTracks)),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(px(26.0))
                        .px(px(9.0))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.accent_border)
                        .bg(theme.accent_soft)
                        .text_size(px(11.5))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.accent)
                        .child(trf(
                            locale,
                            MessageKey::CreateSelectedCount,
                            &[("count", &format_number(region, selected_tracks.len() as u64))],
                        )),
                ),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(11.5))
                .line_height(px(17.0))
                .text_color(theme.text_tertiary)
                .child(tr(locale, MessageKey::CreateSelectedOrderHint)),
        )
        .child(
            div()
                .flex_none()
                .w_full()
                .child(filter_input),
        )
        .child(selected_panel)
        .child(candidate_area);

    let header = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(body_pad))
        .pt(px(if compact { 10.0 } else { 11.0 }))
        .pb(px(if compact { 9.0 } else { 10.0 }))
        .border_b_1()
        .border_color(theme.divider)
        .bg(theme.panel.opacity(0.36))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(12.0))
                .gap_y(px(2.0))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(if compact { 21.0 } else if wide { 25.0 } else { 23.0 }))
                        .line_height(px(if compact { 27.0 } else if wide { 31.0 } else { 29.0 }))
                        .font(theme.display_font(700.0))
                        .text_color(theme.text)
                        .child(tr(locale, MessageKey::CreateTitle)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .text_size(px(11.5))
                        .line_height(px(16.5))
                        .text_color(theme.text_muted)
                        .child(tr(locale, MessageKey::CreateSubtitle)),
                )
                .when(!compact, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .w(px(14.0))
                                    .h(px(2.0))
                                    .rounded_full()
                                    .bg(theme.accent),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font(theme.label_font(650.0))
                                    .text_color(theme.accent)
                                    .child(tr(locale, MessageKey::CreateEyebrow)),
                            ),
                    )
                }),
        )
        .child(
            icon_button("create-close", icons::CLOSE, 17.0, 34.0, &theme)
                .border_1()
                .border_color(theme.border.opacity(0.0))
                .track_focus(&close_focus)
                .tab_stop(true)
                .role(Role::Button)
                .accessibility_id("create-close")
                .aria_label(tr(locale, MessageKey::A11yCloseCreatePlaylist))
                .focus_visible(move |style| style.bg(focus_bg).border_color(focus_border))
                .on_click(cx.listener(|app, _, window, cx| {
                    app.close_create_playlist(window, cx);
                }))
                .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                    if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                        return;
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                    app.close_create_playlist(window, cx);
                })),
        );

    let error_banner = error.map(|key| {
        div()
            .id("create-error-banner")
            .role(Role::Alert)
            .flex()
            .flex_none()
            .items_start()
            .gap(px(9.0))
            .mx(px(body_pad))
            .mb(px(10.0))
            .px(px(11.0))
            .py(px(9.0))
            .rounded(px(theme.radius_md))
            .border_1()
            .border_color(theme.danger)
            .bg(theme.danger.opacity(0.10))
            .child(
                div()
                    .flex_none()
                    .mt(px(1.0))
                    .child(icons::icon(icons::INFO, 15.0, theme.danger)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .font(theme.ui_font(550.0))
                    .text_color(theme.danger)
                    .child(tr(locale, key)),
            )
    });

    let cancel_button = pages::secondary_button(
        "create-cancel",
        tr(locale, MessageKey::CreateCancel),
        None,
        &theme,
    )
    .track_focus(&cancel_focus)
    .tab_stop(true)
    .role(Role::Button)
    .accessibility_id("create-cancel")
    .aria_label(tr(locale, MessageKey::CreateCancel))
    .focus_visible(move |style| {
        style
            .bg(theme.panel_active)
            .border_color(focus_border)
    })
    .on_click(cx.listener(|app, _, window, cx| {
        app.close_create_playlist(window, cx);
    }))
    .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
        if !is_activation_key(event) || app.ime_is_composing(window, cx) {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        app.close_create_playlist(window, cx);
    }));
    let submit_button = pages::primary_button(
        "create-submit",
        tr(locale, MessageKey::CreateSubmit),
        Some(icons::PLUS),
        &theme,
    )
    .track_focus(&submit_focus)
    .tab_stop(true)
    .role(Role::Button)
    .accessibility_id("create-submit")
    .aria_label(tr(locale, MessageKey::CreateSubmit))
    .focus_visible(move |style| {
        style
            .bg(theme.accent_2)
            .border_color(theme.accent_ink)
    })
    .on_click(cx.listener(|app, _, window, cx| {
        app.submit_create_playlist(window, cx);
    }))
    .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
        if !is_activation_key(event) || app.ime_is_composing(window, cx) {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        app.submit_create_playlist(window, cx);
    }));
    let footer = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .px(px(body_pad))
        .py(px(12.0))
        .border_t_1()
        .border_color(theme.divider)
        .bg(theme.panel.opacity(0.28))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(140.0))
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_none()
                        .size(px(6.0))
                        .rounded_full()
                        .bg(theme.accent),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.5))
                        .line_height(px(17.0))
                        .text_color(theme.text_muted)
                        .child(tr(locale, MessageKey::CreateSubmitHint)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .child(cancel_button)
                .child(submit_button),
        );

    let modal = div()
        .id("create-playlist-modal")
        .relative()
        .occlude()
        .track_focus(&container_focus)
        .tab_stop(false)
        .tab_group()
        .role(Role::Dialog)
        .accessibility_id("create-playlist-dialog")
        .aria_label(tr(locale, MessageKey::CreateTitle))
        .on_click(|_, _, cx| cx.stop_propagation())
        .w(px(modal_width))
        .h(px(modal_height))
        .flex()
        .flex_col()
        .rounded(px(theme.radius_xl))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.panel_solid)
        .shadow(theme.soft_shadow())
        .overflow_hidden()
        .child(header)
        .child(if compact {
            let body_scroll_area = div()
                .id("create-playlist-body-compact")
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .px(px(body_pad))
                .py(px(12.0))
                .overflow_y_scroll()
                .track_scroll(&create_body_scroll)
                .child(details_column)
                .child(right_column);
            div()
                .id("create-playlist-body-compact-shell")
                .relative()
                .flex()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex_col()
                .child(body_scroll_area)
                .children(scrollbar::vertical(
                    app,
                    cx,
                    "xmusic-create-body-scrollbar",
                    &create_body_scroll,
                    &theme,
                    4.0,
                    2.0,
                ))
        } else {
            div()
                .id("create-playlist-body")
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .gap(px(column_gap))
                .px(px(body_pad))
                .py(px(15.0))
                .overflow_hidden()
                .child(details_column)
                .child(right_column)
        })
        .children(error_banner)
        .child(footer);

    let modal = enter_rise("create-playlist-modal-enter", modal, 8.0, 180);

    let backdrop = div()
        .id("create-playlist-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .p(px(16.0))
        .bg(theme.overlay)
        .on_click(cx.listener(|app, _, window, cx| {
            app.close_create_playlist(window, cx);
        }))
        .child(modal);
    enter_fade("create-playlist-backdrop-enter", backdrop, 160)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ListFocusMove;

    #[test]
    fn char_count_and_limit_handles_unicode_and_boundaries() {
        assert_eq!(char_count_and_over_limit("", CREATE_NAME_LIMIT), (0, false));
        let at_limit = "音".repeat(CREATE_NAME_LIMIT);
        assert_eq!(
            char_count_and_over_limit(&at_limit, CREATE_NAME_LIMIT),
            (CREATE_NAME_LIMIT, false)
        );
        let over_limit = "音".repeat(CREATE_DESC_LIMIT + 1);
        assert_eq!(
            char_count_and_over_limit(&over_limit, CREATE_DESC_LIMIT),
            (CREATE_DESC_LIMIT + 1, true)
        );
        assert_eq!(char_count_and_over_limit("🎵é", 1), (2, true));
    }

    #[test]
    fn preview_metadata_hides_in_compact_or_short_modals() {
        assert!(show_preview_details(false, 560.0));
        assert!(!show_preview_details(false, 499.0));
        assert!(!show_preview_details(true, 560.0));
    }

    #[test]
    fn candidate_navigation_uses_positions_and_wraps_boundaries() {
        let candidates = [TrackId(3), TrackId(5), TrackId(8)];
        assert_eq!(list_focus_target(None, 0, ListFocusMove::Next), None);
        assert_eq!(list_focus_target(Some(0), 1, ListFocusMove::Previous), Some(0));
        assert_eq!(list_focus_target(Some(0), 1, ListFocusMove::Next), Some(0));

        let next = list_focus_target(Some(0), candidates.len(), ListFocusMove::Next)
            .expect("candidates are non-empty");
        assert_eq!(candidates[next], TrackId(5));
        let last = list_focus_target(Some(0), candidates.len(), ListFocusMove::Previous)
            .expect("candidates are non-empty");
        assert_eq!(candidates[last], TrackId(8));
        let wrapped = list_focus_target(Some(2), candidates.len(), ListFocusMove::Next)
            .expect("candidates are non-empty");
        assert_eq!(wrapped, 0);
        assert_eq!(
            ModalFocusKey::CreateCandidate(candidates[wrapped]),
            ModalFocusKey::CreateCandidate(TrackId(3))
        );
        assert_eq!(
            list_focus_target(Some(2), candidates.len(), ListFocusMove::First),
            Some(0)
        );
        assert_eq!(
            list_focus_target(Some(0), candidates.len(), ListFocusMove::Last),
            Some(2)
        );
    }
}
