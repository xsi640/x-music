use gpui::{
    Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Role, ScrollHandle,
    Stateful, div, prelude::*, px,
};
use x_music_i18n::{MessageKey, tr};

use crate::{app::XMusicApp, theme::Theme};

fn thumb_metrics(
    viewport_height: f32,
    track_height: f32,
    max_scroll: f32,
    offset: f32,
) -> Option<(f32, f32)> {
    if max_scroll <= 0.5 || track_height <= 24.0 || viewport_height <= 0.0 {
        return None;
    }
    let content_height = viewport_height + max_scroll;
    let thumb_height = (track_height * viewport_height / content_height.max(1.0))
        .clamp(32.0_f32.min(track_height), track_height);
    let travel = (track_height - thumb_height).max(0.0);
    let thumb_top = if travel > 0.0 {
        (offset.clamp(0.0, max_scroll) / max_scroll) * travel
    } else {
        0.0
    };
    Some((thumb_height, thumb_top))
}

/// Draw a theme-aware vertical scrollbar overlay inside a relative parent.
///
/// The returned element is positioned against the parent, so callers should
/// wrap their scrollable viewport and this overlay in one `relative()` shell.
/// Returns `None` when the tracked viewport has no vertical overflow yet.
pub(crate) fn vertical(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    id: &'static str,
    handle: &ScrollHandle,
    theme: &Theme,
    inset_y: f32,
    right: f32,
) -> Option<Stateful<Div>> {
    let max_scroll = f32::from(handle.max_offset().y).max(0.0);
    let bounds = handle.bounds();
    let viewport_height = f32::from(bounds.size.height).max(0.0);
    let track_height = (viewport_height - inset_y * 2.0).max(0.0);
    if max_scroll <= 0.5 || track_height <= 24.0 {
        return None;
    }

    let offset = (-f32::from(handle.offset().y)).clamp(0.0, max_scroll);
    let (thumb_height, thumb_top) =
        thumb_metrics(viewport_height, track_height, max_scroll, offset)?;
    let track_top = f32::from(bounds.top()) + inset_y;
    let handle_for_down = handle.clone();
    let track_color = theme.divider.opacity(0.62);
    let thumb_color = theme.text_muted.opacity(0.86);
    let thumb_hover = theme.accent;
    let label = tr(app.locale(), MessageKey::A11yScrollbar);

    Some(
        div()
            .id(id)
            .absolute()
            .occlude()
            .top(px(inset_y))
            .bottom(px(inset_y))
            .right(px(right))
            .w(px(14.0))
            .cursor_pointer()
            .role(Role::ScrollBar)
            .accessibility_id(id)
            .aria_label(label)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    app.begin_scrollbar_drag(
                        handle_for_down.clone(),
                        track_top,
                        track_height,
                        thumb_height,
                        f32::from(event.position.y),
                        cx,
                    );
                }),
            )
            .on_mouse_move(cx.listener(
                move |app, event: &MouseMoveEvent, _, cx| {
                    if event.pressed_button == Some(MouseButton::Left) {
                        app.drag_scrollbar_to(f32::from(event.position.y), cx);
                    }
                },
            ))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, _: &MouseUpEvent, _, cx| app.end_scrollbar_drag(cx)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .bottom(px(0.0))
                    .right(px(5.0))
                    .w(px(4.0))
                    .rounded_full()
                    .bg(track_color),
            )
            .child(
                div()
                    .absolute()
                    .top(px(thumb_top))
                    .right(px(3.0))
                    .w(px(8.0))
                    .h(px(thumb_height))
                    .rounded_full()
                    .bg(thumb_color)
                    .hover(move |style| style.bg(thumb_hover)),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::thumb_metrics;

    #[test]
    fn thumb_metrics_reject_non_scrollable_tracks() {
        assert_eq!(thumb_metrics(600.0, 560.0, 0.0, 0.0), None);
        assert_eq!(thumb_metrics(0.0, 560.0, 100.0, 0.0), None);
        assert_eq!(thumb_metrics(600.0, 20.0, 100.0, 0.0), None);
    }

    #[test]
    fn thumb_metrics_track_offset_and_clamp_to_bounds() {
        let (height, top) = thumb_metrics(600.0, 560.0, 5_400.0, 0.0).unwrap();
        assert!((height - 56.0).abs() < 0.01);
        assert_eq!(top, 0.0);
        let (_, middle) = thumb_metrics(600.0, 560.0, 5_400.0, 2_700.0).unwrap();
        assert!((middle - 252.0).abs() < 0.01);
        let (_, bottom) = thumb_metrics(600.0, 560.0, 5_400.0, 99_000.0).unwrap();
        assert!((bottom - 504.0).abs() < 0.01);
    }
}
