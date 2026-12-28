use gpui::{
    Background, BorderStyle, Bounds, Div, Hsla, LineJoin, PaintQuad, Path, PathBuilder, PathStyle,
    Pixels, Rgba, StrokeOptions, canvas, checkerboard, div, linear_color_stop, linear_gradient,
    point, prelude::*, px, quad, size,
};
use x_music_core::ThemeId;

use super::TITLEBAR_HEIGHT;
use crate::theme::Theme;

const VIEW_WIDTH: f32 = 1600.0;
const VIEW_HEIGHT: f32 = 1000.0;
const GLOW_EXTENT: f32 = 1.34;
const GLOW_STEPS: usize = 18;

#[derive(Clone, Copy)]
struct Layout {
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    sidebar: f32,
}

impl Layout {
    fn new(bounds: Bounds<Pixels>, sidebar_fraction: f32) -> Self {
        let origin_x = f32::from(bounds.origin.x);
        let origin_y = f32::from(bounds.origin.y);
        let width = f32::from(bounds.size.width).max(1.0);
        let height = f32::from(bounds.size.height).max(1.0);
        Self {
            origin_x,
            origin_y,
            width,
            height,
            sidebar: origin_x + width * sidebar_fraction.clamp(0.0, 1.0),
        }
    }

    fn x(&self, design_x: f32) -> f32 {
        self.origin_x + design_x / VIEW_WIDTH * self.width
    }

    fn y(&self, design_y: f32) -> f32 {
        self.origin_y + design_y / VIEW_HEIGHT * self.height
    }

    fn sx(&self, design_width: f32) -> f32 {
        design_width / VIEW_WIDTH * self.width
    }

    fn sy(&self, design_height: f32) -> f32 {
        design_height / VIEW_HEIGHT * self.height
    }

    fn uniform(&self, design_length: f32) -> f32 {
        design_length * (self.width / VIEW_WIDTH).min(self.height / VIEW_HEIGHT)
    }

    fn full_bounds(&self) -> Bounds<Pixels> {
        bounds_at(self.origin_x, self.origin_y, self.width, self.height)
    }
}

enum DrawCommand {
    Quad(PaintQuad),
    Path(Path, Background),
}

#[derive(Default)]
struct Scene {
    commands: Vec<DrawCommand>,
}

impl Scene {
    fn quad(&mut self, bounds: Bounds<Pixels>, radius: Pixels, background: impl Into<Background>) {
        self.commands.push(DrawCommand::Quad(quad(
            bounds,
            radius,
            background.into(),
            px(0.0),
            Hsla::transparent_black(),
            BorderStyle::Solid,
        )));
    }

    fn rect(&mut self, bounds: Bounds<Pixels>, color: Hsla) {
        self.quad(bounds, px(0.0), color);
    }

    fn path(&mut self, path: Path, background: impl Into<Background>) {
        self.commands
            .push(DrawCommand::Path(path, background.into()));
    }

    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Hsla) {
        if rx > 0.0 && ry > 0.0 {
            self.path(ellipse_path(cx, cy, rx, ry), color);
        }
    }
}

fn bounds_at(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(px(x), px(y)),
        size(px(width.max(0.0)), px(height.max(0.0))),
    )
}

fn opaque(color: Hsla) -> Hsla {
    Hsla { a: 1.0, ..color }
}

fn with_alpha(color: Hsla, alpha: f32) -> Hsla {
    opaque(color).opacity(alpha)
}

fn mix_color(from: Hsla, to: Hsla, amount: f32) -> Hsla {
    let amount = amount.clamp(0.0, 1.0);
    let from = opaque(from).to_rgb();
    let to = opaque(to).to_rgb();
    Hsla::from(Rgba {
        r: from.r + (to.r - from.r) * amount,
        g: from.g + (to.g - from.g) * amount,
        b: from.b + (to.b - from.b) * amount,
        a: 1.0,
    })
}

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
    const KAPPA: f32 = 0.552_284_8;
    let mut builder = PathBuilder::fill();
    builder.move_to(point(px(cx + rx), px(cy)));
    builder.cubic_bezier_to(
        point(px(cx), px(cy + ry)),
        point(px(cx + rx), px(cy + KAPPA * ry)),
        point(px(cx + KAPPA * rx), px(cy + ry)),
    );
    builder.cubic_bezier_to(
        point(px(cx - rx), px(cy)),
        point(px(cx - KAPPA * rx), px(cy + ry)),
        point(px(cx - rx), px(cy + KAPPA * ry)),
    );
    builder.cubic_bezier_to(
        point(px(cx), px(cy - ry)),
        point(px(cx - rx), px(cy - KAPPA * ry)),
        point(px(cx - KAPPA * rx), px(cy - ry)),
    );
    builder.cubic_bezier_to(
        point(px(cx + rx), px(cy)),
        point(px(cx + KAPPA * rx), px(cy - ry)),
        point(px(cx + rx), px(cy - KAPPA * ry)),
    );
    builder.close();
    builder.build().expect("valid ellipse path")
}

fn radial_falloff(distance: f32) -> f32 {
    let core = 1.0 - distance * distance;
    core * core
}

fn push_radial_glow(scene: &mut Scene, cx: f32, cy: f32, rx: f32, ry: f32, color: Hsla, peak: f32) {
    if rx <= 0.0 || ry <= 0.0 || peak <= 0.0 {
        return;
    }

    let color = opaque(color);
    let mut covered = 0.0_f32;
    for index in 0..=GLOW_STEPS {
        let progress = index as f32 / GLOW_STEPS as f32;
        let distance = 1.0 - 0.96 * progress;
        let target = (peak * radial_falloff(distance)).clamp(0.0, 1.0);
        if target <= covered + 0.0005 {
            continue;
        }
        let step_alpha = ((target - covered) / (1.0 - covered)).clamp(0.0, 1.0);
        if step_alpha <= 0.0005 {
            continue;
        }
        scene.ellipse(
            cx,
            cy,
            rx * GLOW_EXTENT * distance,
            ry * GLOW_EXTENT * distance,
            color.opacity(step_alpha),
        );
        covered = target;
    }

    if covered < peak - 0.0005 {
        let step_alpha = ((peak - covered) / (1.0 - covered)).clamp(0.0, 1.0);
        scene.ellipse(
            cx,
            cy,
            rx * GLOW_EXTENT * 0.04,
            ry * GLOW_EXTENT * 0.04,
            color.opacity(step_alpha),
        );
    }
}

fn push_grain(scene: &mut Scene, layout: &Layout, color: Hsla, strength: f32) {
    let full = layout.full_bounds();
    for (cell_size, weight) in [(2.0, 0.52), (3.0, 0.40), (5.0, 0.28)] {
        scene.quad(
            full,
            px(0.0),
            checkerboard(with_alpha(color, strength * weight), cell_size),
        );
    }
}

fn cubic_point(
    start: (f32, f32),
    control_a: (f32, f32),
    control_b: (f32, f32),
    end: (f32, f32),
    t: f32,
) -> (f32, f32) {
    let inverse = 1.0 - t;
    let inverse_sq = inverse * inverse;
    let t_sq = t * t;
    (
        inverse_sq * inverse * start.0
            + 3.0 * inverse_sq * t * control_a.0
            + 3.0 * inverse * t_sq * control_b.0
            + t_sq * t * end.0,
        inverse_sq * inverse * start.1
            + 3.0 * inverse_sq * t * control_a.1
            + 3.0 * inverse * t_sq * control_b.1
            + t_sq * t * end.1,
    )
}

fn aurora_point(fine: bool, t: f32) -> (f32, f32) {
    if fine {
        if t < 0.5 {
            cubic_point(
                (-80.0, 650.0),
                (250.0, 380.0),
                (450.0, 730.0),
                (740.0, 430.0),
                t * 2.0,
            )
        } else {
            cubic_point(
                (740.0, 430.0),
                (1_030.0, 130.0),
                (1_200.0, 330.0),
                (1_690.0, 520.0),
                (t - 0.5) * 2.0,
            )
        }
    } else if t < 0.5 {
        cubic_point(
            (-80.0, 690.0),
            (210.0, 360.0),
            (410.0, 770.0),
            (690.0, 450.0),
            t * 2.0,
        )
    } else {
        cubic_point(
            (690.0, 450.0),
            (970.0, 130.0),
            (1_170.0, 300.0),
            (1_690.0, 570.0),
            (t - 0.5) * 2.0,
        )
    }
}

fn aurora_stroke_path(
    layout: &Layout,
    fine: bool,
    from_t: f32,
    to_t: f32,
    width_px: f32,
) -> Option<Path> {
    const SAMPLES: usize = 30;
    let style = StrokeOptions {
        line_width: width_px,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    let mut builder = PathBuilder::stroke(px(width_px)).with_style(PathStyle::Stroke(style));
    for index in 0..=SAMPLES {
        let progress = index as f32 / SAMPLES as f32;
        let t = from_t + (to_t - from_t) * progress;
        let (x, y) = aurora_point(fine, t);
        let pos = point(px(layout.x(x)), px(layout.y(y)));
        if index == 0 {
            builder.move_to(pos);
        } else {
            builder.line_to(pos);
        }
    }
    builder.build().ok()
}

fn ribbon_gradient(from: Hsla, to: Hsla, factor: f32) -> Background {
    linear_gradient(
        90.0,
        linear_color_stop(from.opacity(factor), 0.0),
        linear_color_stop(to.opacity(factor), 1.0),
    )
}

fn push_aurora(scene: &mut Scene, layout: &Layout, theme: &Theme) {
    push_radial_glow(
        scene,
        layout.x(155.0),
        layout.y(115.0),
        layout.sx(295.0),
        layout.sy(295.0),
        theme.glow_a,
        0.53,
    );
    push_radial_glow(
        scene,
        layout.x(1_415.0),
        layout.y(355.0),
        layout.sx(285.0),
        layout.sy(285.0),
        theme.glow_b,
        0.47,
    );
    push_radial_glow(
        scene,
        layout.x(830.0),
        layout.y(1_010.0),
        layout.sx(360.0),
        layout.sy(300.0),
        theme.glow_c,
        0.35,
    );

    let main_widths = [
        (170.0, 0.06),
        (140.0, 0.08),
        (110.0, 0.10),
        (80.0, 0.13),
        (50.0, 0.17),
        (26.0, 0.22),
    ];
    let fine_widths = [(30.0, 0.06), (18.0, 0.10), (8.0, 0.16)];
    let segments = [
        (
            0.0,
            0.35,
            with_alpha(theme.accent, 0.0),
            with_alpha(theme.accent, 0.85),
        ),
        (
            0.35,
            0.68,
            with_alpha(theme.accent, 0.85),
            with_alpha(theme.accent_2, 0.72),
        ),
        (
            0.68,
            1.0,
            with_alpha(theme.accent_2, 0.72),
            with_alpha(theme.accent_3, 0.0),
        ),
    ];

    for (from_t, to_t, from_color, to_color) in segments {
        for (design_width, pass_alpha) in main_widths {
            if let Some(path) =
                aurora_stroke_path(layout, false, from_t, to_t, layout.uniform(design_width))
            {
                scene.path(path, ribbon_gradient(from_color, to_color, pass_alpha));
            }
        }
        for (design_width, pass_alpha) in fine_widths {
            if let Some(path) =
                aurora_stroke_path(layout, true, from_t, to_t, layout.uniform(design_width))
            {
                scene.path(path, ribbon_gradient(from_color, to_color, pass_alpha));
            }
        }
    }

    push_grain(scene, layout, theme.text, 0.024);
}

fn circle_band_path(
    cx: f32,
    cy: f32,
    radius: f32,
    fraction_top: f32,
    fraction_bottom: f32,
) -> Option<Path> {
    if radius <= 0.0 {
        return None;
    }
    let top = (-radius + 2.0 * radius * fraction_top).clamp(-radius, radius);
    let bottom = (-radius + 2.0 * radius * fraction_bottom).clamp(-radius, radius);
    if bottom <= top {
        return None;
    }

    const ARC_STEPS: usize = 28;
    let angle_top = (top / radius).clamp(-1.0, 1.0).asin();
    let angle_bottom = (bottom / radius).clamp(-1.0, 1.0).asin();
    let mut builder = PathBuilder::fill();
    for index in 0..=ARC_STEPS {
        let progress = index as f32 / ARC_STEPS as f32;
        let angle = angle_top + (angle_bottom - angle_top) * progress;
        let point_x = cx + radius * angle.cos();
        let point_y = cy + radius * angle.sin();
        if index == 0 {
            builder.move_to(point(px(point_x), px(point_y)));
        } else {
            builder.line_to(point(px(point_x), px(point_y)));
        }
    }
    for index in (0..=ARC_STEPS).rev() {
        let progress = index as f32 / ARC_STEPS as f32;
        let angle = angle_top + (angle_bottom - angle_top) * progress;
        builder.line_to(point(
            px(cx - radius * angle.cos()),
            px(cy + radius * angle.sin()),
        ));
    }
    builder.close();
    builder.build().ok()
}

fn push_neon(scene: &mut Scene, layout: &Layout, theme: &Theme) {
    push_radial_glow(
        scene,
        layout.x(1_184.0),
        layout.y(240.0),
        layout.sx(470.0),
        layout.sy(300.0),
        theme.glow_c,
        0.34,
    );
    push_radial_glow(
        scene,
        layout.x(320.0),
        layout.y(560.0),
        layout.sx(500.0),
        layout.sy(340.0),
        theme.glow_b,
        0.20,
    );

    for (design_y, alpha) in [
        (340.0, 0.05),
        (356.0, 0.10),
        (378.0, 0.16),
        (410.0, 0.21),
        (452.0, 0.25),
        (508.0, 0.27),
        (580.0, 0.27),
        (675.0, 0.24),
        (800.0, 0.18),
        (950.0, 0.12),
    ] {
        scene.rect(
            bounds_at(layout.origin_x, layout.y(design_y), layout.width, 1.2),
            with_alpha(theme.accent_2, alpha),
        );
    }

    let vanishing_x = layout.x(800.0);
    let vanishing_y = layout.y(140.0);
    let grid_top = layout.y(330.0);
    let bottom_y = layout.origin_y + layout.height;
    let top_ratio = ((grid_top - vanishing_y) / (bottom_y - vanishing_y)).clamp(0.0, 1.0);
    let mut bottom_design_x = -420.0_f32;
    while bottom_design_x <= 2_020.0 {
        let bottom_x = layout.x(bottom_design_x);
        let top_x = vanishing_x + (bottom_x - vanishing_x) * top_ratio;
        let style = StrokeOptions {
            line_width: 1.3,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        let mut builder = PathBuilder::stroke(px(1.3)).with_style(PathStyle::Stroke(style));
        builder.move_to(point(px(top_x), px(grid_top)));
        builder.line_to(point(px(bottom_x), px(bottom_y)));
        if let Ok(path) = builder.build() {
            let fade = linear_gradient(
                180.0,
                linear_color_stop(with_alpha(theme.accent, 0.0), 0.0),
                linear_color_stop(with_alpha(theme.accent, 0.19), 0.52),
            );
            scene.path(path, fade);
        }
        bottom_design_x += 112.0;
    }

    let sun_cx = layout.x(1_105.0);
    let sun_cy = layout.y(291.0);
    let sun_radius = layout.uniform(215.0);
    push_radial_glow(
        scene,
        sun_cx,
        sun_cy,
        sun_radius * 1.35,
        sun_radius * 1.35,
        theme.glow_a,
        0.24,
    );

    let yellow = opaque(theme.accent_3);
    let orange = mix_color(theme.accent_3, theme.danger, 0.5);
    let pink = opaque(theme.accent_2);
    let purple = opaque(theme.glow_c);
    let pink_low = mix_color(pink, purple, 0.22);
    let purple_mid = mix_color(pink, purple, 0.48);
    let purple_high = mix_color(pink, purple, 0.72);
    for (fraction_top, fraction_bottom, from, to) in [
        (0.00, 0.30, yellow, orange),
        (0.30, 0.57, orange, pink),
        (0.60, 0.66, pink, pink_low),
        (0.69, 0.75, purple_mid, purple_high),
        (0.79, 0.86, purple_high, purple),
    ] {
        if let Some(path) =
            circle_band_path(sun_cx, sun_cy, sun_radius, fraction_top, fraction_bottom)
        {
            scene.path(
                path,
                linear_gradient(
                    180.0,
                    linear_color_stop(from.opacity(0.62), 0.0),
                    linear_color_stop(to.opacity(0.62), 1.0),
                ),
            );
        }
    }

    let mut scan_y = layout.origin_y;
    while scan_y < bottom_y {
        scene.rect(
            bounds_at(layout.origin_x, scan_y, layout.width, 1.0),
            with_alpha(theme.text, 0.018),
        );
        scan_y += 4.0;
    }
    push_grain(scene, layout, theme.text, 0.018);
}

fn polygon_path(points: &[(f32, f32)]) -> Option<Path> {
    if points.len() < 3 {
        return None;
    }
    let mut builder = PathBuilder::fill();
    for (index, &(x, y)) in points.iter().enumerate() {
        if index == 0 {
            builder.move_to(point(px(x), px(y)));
        } else {
            builder.line_to(point(px(x), px(y)));
        }
    }
    builder.close();
    builder.build().ok()
}

fn push_vinyl(scene: &mut Scene, layout: &Layout, theme: &Theme) {
    push_radial_glow(
        scene,
        layout.x(864.0),
        layout.y(340.0),
        layout.sx(480.0),
        layout.sy(330.0),
        theme.glow_b,
        0.32,
    );
    push_radial_glow(
        scene,
        layout.x(1_520.0),
        layout.y(800.0),
        layout.sx(390.0),
        layout.sy(280.0),
        theme.glow_b,
        0.17,
    );
    push_radial_glow(
        scene,
        layout.x(980.0),
        layout.y(40.0),
        layout.sx(380.0),
        layout.sy(260.0),
        theme.accent,
        0.055,
    );

    let width = layout.width;
    let height = layout.height;
    let center_x = layout.origin_x + width * 0.48;
    let center_y = layout.origin_y + height * 0.52;
    let direction = (0.970_3, 0.241_9);
    let normal = (-direction.1, direction.0);
    let length = (width * width + height * height).sqrt() * 0.65;
    let extent = width.max(height);
    for half_width in [0.10, 0.06, 0.025] {
        let offset = extent * half_width;
        let corners = [
            (
                center_x - direction.0 * offset + normal.0 * length,
                center_y - direction.1 * offset + normal.1 * length,
            ),
            (
                center_x + direction.0 * offset + normal.0 * length,
                center_y + direction.1 * offset + normal.1 * length,
            ),
            (
                center_x + direction.0 * offset - normal.0 * length,
                center_y + direction.1 * offset - normal.1 * length,
            ),
            (
                center_x - direction.0 * offset - normal.0 * length,
                center_y - direction.1 * offset - normal.1 * length,
            ),
        ];
        if let Some(path) = polygon_path(&corners) {
            scene.path(path, with_alpha(theme.accent_2, 0.015));
        }
    }
    push_grain(scene, layout, theme.text, 0.026);
}

fn push_editorial(scene: &mut Scene, layout: &Layout, theme: &Theme) {
    push_radial_glow(
        scene,
        layout.origin_x + layout.width * 0.08,
        layout.origin_y + layout.height * 0.04,
        layout.width * 0.46,
        layout.height * 0.42,
        theme.glow_c,
        0.38,
    );
    push_radial_glow(
        scene,
        layout.origin_x + layout.width * 0.94,
        layout.origin_y + layout.height * 0.96,
        layout.width * 0.42,
        layout.height * 0.40,
        theme.bg_deep,
        0.32,
    );

    let right = layout.origin_x + layout.width;
    let bottom = layout.origin_y + layout.height;
    scene.rect(
        bounds_at(layout.sidebar, layout.origin_y, 1.0, layout.height),
        with_alpha(theme.text, 0.055),
    );
    let mut rule_y = layout.origin_y + TITLEBAR_HEIGHT;
    while rule_y < bottom {
        scene.rect(
            bounds_at(
                layout.sidebar,
                rule_y,
                (right - layout.sidebar).max(0.0),
                1.0,
            ),
            with_alpha(theme.text, 0.042),
        );
        rule_y += 72.0;
    }

    push_grain(scene, layout, theme.text, 0.032);
}

fn base_background(theme: &Theme) -> Background {
    match theme.id {
        ThemeId::AuroraGlass => linear_gradient(
            145.0,
            linear_color_stop(theme.bg_alt, 0.0),
            linear_color_stop(theme.bg_deep, 1.0),
        ),
        ThemeId::NeonPulse => linear_gradient(
            160.0,
            linear_color_stop(theme.bg_alt, 0.0),
            linear_color_stop(theme.bg_deep, 1.0),
        ),
        ThemeId::VinylAtelier => linear_gradient(
            135.0,
            linear_color_stop(theme.bg, 0.0),
            linear_color_stop(theme.bg_deep, 1.0),
        ),
        ThemeId::EditorialMono => linear_gradient(
            150.0,
            linear_color_stop(theme.bg, 0.0),
            linear_color_stop(theme.bg_alt, 1.0),
        ),
    }
}

fn build_scene(theme: &Theme, bounds: Bounds<Pixels>, sidebar_fraction: f32) -> Scene {
    let layout = Layout::new(bounds, sidebar_fraction);
    let mut scene = Scene::default();
    match theme.id {
        ThemeId::AuroraGlass => push_aurora(&mut scene, &layout, theme),
        ThemeId::NeonPulse => push_neon(&mut scene, &layout, theme),
        ThemeId::VinylAtelier => push_vinyl(&mut scene, &layout, theme),
        ThemeId::EditorialMono => push_editorial(&mut scene, &layout, theme),
    }
    scene
}

/// Full-window theme atmosphere rendered behind the application shell.
pub fn render(theme: &Theme, sidebar_width: f32) -> Div {
    let base = base_background(theme);
    let scene_theme = theme.clone();
    div()
        .absolute()
        .inset_0()
        .size_full()
        .overflow_hidden()
        .bg(base)
        .child(
            canvas(
                move |bounds, _window, _cx| {
                    let width = f32::from(bounds.size.width).max(1.0);
                    let sidebar_fraction = (sidebar_width / width).clamp(0.0, 1.0);
                    build_scene(&scene_theme, bounds, sidebar_fraction)
                },
                |_bounds, scene, window, _cx| {
                    for command in scene.commands {
                        match command {
                            DrawCommand::Quad(quad) => window.paint_quad(quad),
                            DrawCommand::Path(path, background) => {
                                window.paint_path(path, background)
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(0.0)), size(px(1120.0), px(720.0)))
    }

    #[test]
    fn layout_maps_design_coordinates_to_window_bounds() {
        let layout = Layout::new(test_bounds(), 196.0 / 1120.0);
        assert!((layout.x(800.0) - 560.0).abs() < 0.01);
        assert!((layout.y(500.0) - 360.0).abs() < 0.01);
        assert!((layout.sidebar - 196.0).abs() < 0.01);
        assert!((layout.uniform(100.0) - 70.0).abs() < 0.01);
    }

    #[test]
    fn color_mixing_stays_between_theme_tokens() {
        let theme = Theme::from_id(ThemeId::NeonPulse);
        let mixed = mix_color(theme.accent_3, theme.danger, 0.5);
        assert!(mixed.h != theme.accent_3.h || mixed.s != theme.accent_3.s);
        let start = mix_color(theme.accent_3, theme.danger, 0.0).to_rgb();
        let end = mix_color(theme.accent_3, theme.danger, 1.0).to_rgb();
        assert!(start.g > end.g);
        assert!(start.b < end.b);
    }

    #[test]
    fn circle_bands_only_build_for_visible_ranges() {
        assert!(circle_band_path(200.0, 200.0, 100.0, 0.0, 0.3).is_some());
        assert!(circle_band_path(200.0, 200.0, 100.0, 0.6, 0.66).is_some());
        assert!(circle_band_path(200.0, 200.0, 100.0, 0.8, 0.8).is_none());
        assert!(circle_band_path(200.0, 200.0, 0.0, 0.0, 0.3).is_none());
    }

    #[test]
    fn every_theme_builds_a_multi_layer_scene() {
        let counts = [
            ThemeId::AuroraGlass,
            ThemeId::NeonPulse,
            ThemeId::VinylAtelier,
            ThemeId::EditorialMono,
        ]
        .into_iter()
        .map(|id| {
            let scene = build_scene(&Theme::from_id(id), test_bounds(), 196.0 / 1120.0);
            scene.commands.len()
        })
        .collect::<Vec<_>>();
        assert!(counts[0] >= 60, "aurora scene too shallow: {counts:?}");
        assert!(counts[1] >= 50, "neon scene too shallow: {counts:?}");
        assert!(counts[2] >= 45, "vinyl scene too shallow: {counts:?}");
        assert!(counts[3] >= 25, "editorial scene too shallow: {counts:?}");
    }
}
