use std::path::{Path, PathBuf};

use gpui::{
    Div, Hsla, ObjectFit, ParentElement, Styled, StyledImage as _, div, hsla, img,
    linear_color_stop, linear_gradient, px, relative,
};
use x_music_core::CoverId;

fn h(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

fn a(hex: u32, alpha: f32) -> Hsla {
    h(hex).opacity(alpha)
}

fn grad(angle: f32, from: Hsla, to: Hsla) -> gpui::Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.0),
        linear_color_stop(to, 1.0),
    )
}

fn orb(size: f32, left: f32, top: f32, color: Hsla, blur: f32) -> Div {
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .bg(color)
        .shadow(vec![
            gpui::BoxShadow::new(px(0.), px(0.), color.opacity(0.55))
                .blur_radius(px(blur))
                .spread_radius(px(0.)),
        ])
}

fn ring(size: f32, left: f32, top: f32, border: Hsla, width: f32) -> Div {
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .border(px(width))
        .border_color(border)
}

fn bar(left: f32, top: f32, width: f32, height: f32, color: Hsla, radius: f32) -> Div {
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .h(px(height))
        .rounded(px(radius))
        .bg(color)
}

pub fn cover(cover_id: CoverId, size: f32, radius: f32) -> Div {
    let base = div()
        .relative()
        .flex_shrink_0()
        .w(px(size))
        .h(px(size))
        .rounded(px(radius))
        .overflow_hidden();

    match cover_id {
        CoverId::Polaris => base
            .bg(grad(145., h(0x07142b), h(0x162247)))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .bg(grad(120., a(0x27dab7, 0.12), a(0x6f5dff, 0.04))),
            )
            .child(orb(size * 0.68, size * 0.42, -size * 0.16, a(0x3e6eff, 0.64), size * 0.32))
            .child(orb(size * 0.64, -size * 0.16, size * 0.50, a(0xb14dff, 0.57), size * 0.34))
            .child(ring(size * 0.68, size * 0.16, size * 0.15, a(0xe7fbff, 0.34), size * 0.012))
            .child(orb(size * 0.46, size * 0.27, size * 0.26, a(0x4be8da, 0.82), size * 0.24))
            .child(orb(size * 0.43, size * 0.285, size * 0.275, h(0x18365b), size * 0.18))
            .child(bar(size * 0.13, size * 0.15, size * 0.58, size * 0.46, a(0x9af5ff, 0.14), size * 0.22))
            .child(orb(size * 0.028, size * 0.14, size * 0.29, h(0xffffff), size * 0.02))
            .child(orb(size * 0.018, size * 0.80, size * 0.15, h(0xffffff), size * 0.015))
            .child(orb(size * 0.014, size * 0.67, size * 0.72, h(0xbfeaff), size * 0.014))
            .child(orb(size * 0.016, size * 0.22, size * 0.78, h(0xc6c0ff), size * 0.014)),
        CoverId::Night => base
            .bg(grad(160., h(0x09051a), h(0x250b38)))
            .child(orb(size * 0.78, size * 0.18, size * -0.05, a(0xff2e9a, 0.33), size * 0.36))
            .child(
                div()
                    .absolute()
                    .left(px(size * 0.16))
                    .top(px(size * 0.14))
                    .w(px(size * 0.68))
                    .h(px(size * 0.68))
                    .rounded_full()
                    .bg(grad(180., h(0xffe66c), h(0xff338f))),
            )
            .child(orb(size * 0.68, size * 0.16, size * 0.48, h(0x12071f), size * 0.08))
            .child(bar(-size * 0.18, size * 0.62, size * 1.36, size * 0.18, h(0x3d1467), size * 0.02))
            .child(bar(-size * 0.18, size * 0.70, size * 1.36, size * 0.012, a(0xffa3d1, 0.65), 0.0))
            .child(bar(size * 0.12, size * 0.80, size * 0.76, size * 0.012, a(0x16f2ff, 0.68), 0.0))
            .child(bar(size * 0.24, size * 0.86, size * 0.52, size * 0.008, a(0xff2e9a, 0.72), 0.0)),
        CoverId::Tidal => base
            .bg(grad(145., h(0x072a3b), h(0x0c4e65)))
            .child(orb(size * 0.54, size * 0.47, size * 0.09, a(0x8effe8, 0.28), size * 0.26))
            .child(orb(size * 0.30, size * 0.60, size * 0.18, a(0xd7fff4, 0.88), size * 0.18))
            .child(
                div()
                    .absolute()
                    .left(px(size * -0.28))
                    .top(px(size * 0.46))
                    .w(px(size * 1.56))
                    .h(px(size * 0.32))
                    .rounded_full()
                    .border(px(size * 0.075))
                    .border_color(a(0x7bffdf, 0.72)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(size * -0.20))
                    .top(px(size * 0.64))
                    .w(px(size * 1.40))
                    .h(px(size * 0.26))
                    .rounded_full()
                    .border(px(size * 0.05))
                    .border_color(a(0x9bf4ff, 0.44)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(size * -0.08))
                    .top(px(size * 0.80))
                    .w(px(size * 1.16))
                    .h(px(size * 0.18))
                    .rounded_full()
                    .border(px(size * 0.035))
                    .border_color(a(0x6d9cff, 0.48)),
            ),
        CoverId::Orbit => base
            .bg(grad(140., h(0x26130c), h(0x120b09)))
            .child(orb(size * 0.62, size * 0.16, size * 0.20, a(0xf08a44, 0.24), size * 0.34))
            .child(ring(size * 0.72, size * 0.14, size * 0.14, a(0xf3bd82, 0.42), size * 0.012))
            .child(ring(size * 0.54, size * 0.23, size * 0.23, a(0xf7e2c6, 0.25), size * 0.01))
            .child(orb(size * 0.30, size * 0.35, size * 0.35, h(0xdf7e42), size * 0.20))
            .child(orb(size * 0.17, size * 0.415, size * 0.415, h(0xffce96), size * 0.14))
            .child(orb(size * 0.065, size * 0.73, size * 0.24, h(0xffd8aa), size * 0.04))
            .child(bar(size * 0.12, size * 0.82, size * 0.76, size * 0.008, a(0xffe3c4, 0.28), 0.0)),
        CoverId::Amber => base
            .bg(grad(150., h(0xd5672f), h(0x6d291f)))
            .child(orb(size * 0.55, size * 0.22, size * 0.10, a(0xffdf86, 0.82), size * 0.24))
            .child(orb(size * 0.46, size * 0.265, size * 0.145, h(0xffbb64), size * 0.18))
            .child(bar(size * -0.12, size * 0.54, size * 1.24, size * 0.11, a(0x8f3028, 0.86), 0.0))
            .child(bar(size * -0.12, size * 0.67, size * 1.24, size * 0.09, a(0x63211f, 0.90), 0.0))
            .child(bar(size * -0.12, size * 0.78, size * 1.24, size * 0.064, a(0x381718, 0.92), 0.0))
            .child(orb(size * 0.10, size * 0.72, size * 0.72, a(0xffd99b, 0.55), size * 0.06)),
        CoverId::Rain => base
            .bg(grad(135., h(0x192c3a), h(0x2f5465)))
            .child(orb(size * 0.56, size * 0.38, size * 0.42, a(0x8be7f3, 0.20), size * 0.30))
            .child(bar(size * 0.19, size * -0.12, size * 0.035, size * 1.24, a(0xd6f9ff, 0.26), size * 0.04))
            .child(bar(size * 0.36, size * -0.16, size * 0.022, size * 1.20, a(0x9be8f2, 0.22), size * 0.03))
            .child(bar(size * 0.55, size * -0.10, size * 0.046, size * 1.28, a(0xd6f9ff, 0.18), size * 0.04))
            .child(bar(size * 0.72, size * -0.16, size * 0.02, size * 1.22, a(0xffc2d9, 0.23), size * 0.03))
            .child(
                div()
                    .absolute()
                    .left(px(size * 0.12))
                    .top(px(size * 0.74))
                    .w(px(size * 0.76))
                    .h(px(size * 0.014))
                    .rounded_full()
                    .bg(a(0xbff7ff, 0.44)),
            ),
        CoverId::Signal => base
            .bg(grad(135., h(0x090b12), h(0x111726)))
            .child(orb(size * 0.78, size * 0.12, size * 0.12, a(0xff2e9a, 0.24), size * 0.36))
            .child(ring(size * 0.62, size * 0.19, size * 0.19, a(0x16f2ff, 0.25), size * 0.01))
            .child(bar(size * 0.13, size * 0.55, size * 0.74, size * 0.075, h(0xff2e9a), size * 0.03))
            .child(bar(size * 0.23, size * 0.43, size * 0.54, size * 0.075, h(0x16f2ff), size * 0.03))
            .child(bar(size * 0.34, size * 0.31, size * 0.32, size * 0.075, h(0xffe96e), size * 0.03))
            .child(orb(size * 0.12, size * 0.75, size * 0.16, h(0x16f2ff), size * 0.10)),
        CoverId::Static => base
            .bg(grad(135., h(0xdedad1), h(0x817d74)))
            .child(bar(size * 0.10, size * 0.12, size * 0.80, size * 0.09, h(0x1b1b1b), 0.0))
            .child(bar(size * 0.10, size * 0.29, size * 0.55, size * 0.06, a(0x1b1b1b, 0.76), 0.0))
            .child(bar(size * 0.32, size * 0.44, size * 0.58, size * 0.13, h(0x111212), 0.0))
            .child(orb(size * 0.43, size * 0.15, size * 0.39, a(0xf5f2eb, 0.86), size * 0.16))
            .child(bar(size * 0.10, size * 0.76, size * 0.80, size * 0.012, a(0x111212, 0.48), 0.0))
            .child(bar(size * 0.10, size * 0.82, size * 0.24, size * 0.018, h(0x1746f5), 0.0))
            .child(bar(size * 0.39, size * 0.82, size * 0.51, size * 0.018, a(0x111212, 0.28), 0.0)),
    }
}

pub fn track_cover(
    cover_id: CoverId,
    cover_path: Option<&Path>,
    size: f32,
    radius: f32,
) -> Div {
    let base = cover(cover_id, size, radius);
    match cover_path {
        Some(path) => base.child(
            img(path.to_path_buf())
                .absolute()
                .size_full()
                .object_fit(ObjectFit::Cover),
        ),
        None => base,
    }
}

pub fn playlist_collage(
    covers: &[CoverId],
    cover_paths: &[Option<PathBuf>],
    size: f32,
    radius: f32,
    gap: f32,
) -> Div {
    let cell = (size - gap) / 2.0;
    let mut fallback = [
        CoverId::Polaris,
        CoverId::Night,
        CoverId::Tidal,
        CoverId::Orbit,
    ];
    for (index, cover_id) in covers.iter().take(4).enumerate() {
        fallback[index] = *cover_id;
    }
    let cell_cover = |index: usize| {
        track_cover(
            fallback[index],
            cover_paths.get(index).and_then(|path| path.as_deref()),
            cell,
            0.0,
        )
    };
    div()
        .relative()
        .flex_shrink_0()
        .w(px(size))
        .h(px(size))
        .rounded(px(radius))
        .overflow_hidden()
        .bg(a(0x000000, 0.2))
        .child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .child(cell_cover(0)),
        )
        .child(
            div()
                .absolute()
                .left(px(cell + gap))
                .top(px(0.))
                .child(cell_cover(1)),
        )
        .child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(cell + gap))
                .child(cell_cover(2)),
        )
        .child(
            div()
                .absolute()
                .left(px(cell + gap))
                .top(px(cell + gap))
                .child(cell_cover(3)),
        )
}

pub fn ambient_scene(cover_id: CoverId) -> Div {
    let palette = match cover_id {
        CoverId::Polaris => (hsla(168. / 360., 0.76, 0.53, 0.24), hsla(251. / 360., 0.92, 0.68, 0.18)),
        CoverId::Night => (hsla(327. / 360., 0.90, 0.59, 0.25), hsla(267. / 360., 0.91, 0.58, 0.20)),
        CoverId::Tidal => (hsla(186. / 360., 0.84, 0.54, 0.24), hsla(216. / 360., 0.91, 0.62, 0.17)),
        CoverId::Orbit => (hsla(27. / 360., 0.84, 0.57, 0.23), hsla(17. / 360., 0.56, 0.40, 0.16)),
        CoverId::Amber => (hsla(34. / 360., 0.90, 0.62, 0.26), hsla(9. / 360., 0.66, 0.44, 0.17)),
        CoverId::Rain => (hsla(194. / 360., 0.66, 0.55, 0.22), hsla(329. / 360., 0.71, 0.66, 0.12)),
        CoverId::Signal => (hsla(324. / 360., 0.93, 0.59, 0.26), hsla(184. / 360., 0.91, 0.55, 0.22)),
        CoverId::Static => (hsla(47. / 360., 0.11, 0.72, 0.14), hsla(222. / 360., 0.82, 0.52, 0.12)),
    };
    div()
        .absolute()
        .size_full()
        .overflow_hidden()
        .child(orb(460., -130., -150., palette.0, 130.))
        .child(orb(420., 360., -170., palette.1, 150.))
        .child(
            div()
                .absolute()
                .left(relative(0.0))
                .bottom(px(-180.))
                .w(px(900.))
                .h(px(420.))
                .rounded_full()
                .bg(palette.0.opacity(0.35))
                .shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), palette.0.opacity(0.32))
                        .blur_radius(px(120.)),
                ]),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(grad(180., h(0x061015).opacity(0.0), h(0x061015).opacity(0.32))),
        )
}

pub fn cover_accent(cover_id: CoverId) -> Hsla {
    match cover_id {
        CoverId::Polaris => h(0x79ffe1),
        CoverId::Night => h(0xff67b4),
        CoverId::Tidal => h(0x72e6f4),
        CoverId::Orbit => h(0xf1ad70),
        CoverId::Amber => h(0xffc16c),
        CoverId::Rain => h(0x9fd9e8),
        CoverId::Signal => h(0xffe96e),
        CoverId::Static => h(0xe6e0d4),
    }
}

pub fn subtle_noise_overlay() -> Div {
    div()
        .absolute()
        .inset_0()
        .bg(grad(135., a(0xffffff, 0.03), a(0x000000, 0.07)))
}
