use std::sync::{Arc, Mutex, OnceLock};

use gpui::{
    BorderStyle, Bounds, Div, Hsla, ObjectFit, PaintQuad, Pixels, RenderImage, StyledImage as _,
    canvas, div, img, point, prelude::*, px, quad, size,
};
use x_music_core::ThemeId;

use super::TITLEBAR_HEIGHT;
use crate::theme::Theme;

const AURORA_BACKGROUND: &[u8] = include_bytes!("../../assets/backgrounds/aurora.webp");
const NEON_BACKGROUND: &[u8] = include_bytes!("../../assets/backgrounds/neon.webp");
const VINYL_BACKGROUND: &[u8] = include_bytes!("../../assets/backgrounds/vinyl.webp");
const EDITORIAL_BACKGROUND: &[u8] = include_bytes!("../../assets/backgrounds/editorial.webp");

static BACKGROUND_CACHE: OnceLock<Mutex<Option<(ThemeId, Arc<RenderImage>)>>> = OnceLock::new();


fn background_bytes(theme: ThemeId) -> &'static [u8] {
    match theme {
        ThemeId::AuroraGlass => AURORA_BACKGROUND,
        ThemeId::NeonPulse => NEON_BACKGROUND,
        ThemeId::VinylAtelier => VINYL_BACKGROUND,
        ThemeId::EditorialMono => EDITORIAL_BACKGROUND,
    }
}

fn background_cache() -> &'static Mutex<Option<(ThemeId, Arc<RenderImage>)>> {
    BACKGROUND_CACHE.get_or_init(|| Mutex::new(None))
}

fn decode_background(theme: ThemeId) -> Arc<RenderImage> {
    let decoded = image::load_from_memory_with_format(
        background_bytes(theme),
        image::ImageFormat::WebP,
    )
    .expect("embedded background asset must decode");
    let mut rgba = decoded.into_rgba8();
    // GPUI's renderer consumes BGRA pixel data, matching its own image loader.
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]))
}

/// Synchronously decode and cache a theme background so the first paint can
/// draw it immediately instead of waiting for GPUI's async image asset task.
pub fn preload(theme: ThemeId) -> Arc<RenderImage> {
    if let Some((cached_theme, image)) = background_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
        && *cached_theme == theme
    {
        return image.clone();
    }

    let image = decode_background(theme);
    let mut cache = background_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *cache = Some((theme, image.clone()));
    image
}

fn background_image(theme: ThemeId) -> Arc<RenderImage> {
    preload(theme)
}

fn rule_quad(x: f32, y: f32, width: f32, height: f32, color: Hsla) -> PaintQuad {
    quad(
        Bounds::new(
            point(px(x), px(y)),
            size(px(width.max(0.0)), px(height.max(0.0))),
        ),
        px(0.0),
        color,
        px(0.0),
        Hsla::transparent_black(),
        BorderStyle::Solid,
    )
}

fn editorial_rule_bounds(
    bounds: Bounds<Pixels>,
    sidebar_width: f32,
) -> (f32, f32, f32, f32, f32) {
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width).max(1.0);
    let height = f32::from(bounds.size.height).max(1.0);
    let sidebar_x = origin_x + sidebar_width.clamp(0.0, width);
    (origin_x, origin_y, width, height, sidebar_x)
}

fn editorial_rules(theme: &Theme, sidebar_width: f32) -> Div {
    let rule_color = theme.text;
    div()
        .absolute()
        .inset_0()
        .size_full()
        .child(
            canvas(
                move |bounds, _window, _cx| {
                    let (origin_x, origin_y, width, height, sidebar_x) =
                        editorial_rule_bounds(bounds, sidebar_width);
                    let bottom = origin_y + height;
                    let content_width = (origin_x + width - sidebar_x).max(0.0);
                    let mut quads = vec![rule_quad(
                        sidebar_x,
                        origin_y,
                        1.0,
                        height,
                        rule_color.opacity(0.055),
                    )];
                    let mut rule_y = origin_y + TITLEBAR_HEIGHT;
                    while rule_y < bottom {
                        quads.push(rule_quad(
                            sidebar_x,
                            rule_y,
                            content_width,
                            1.0,
                            rule_color.opacity(0.042),
                        ));
                        rule_y += 72.0;
                    }
                    quads
                },
                |_bounds, quads, window, _cx| {
                    for item in quads {
                        window.paint_quad(item);
                    }
                },
            )
            .size_full(),
        )
}

/// Full-window theme atmosphere rendered behind the application shell.
///
/// Each theme uses an offline-rendered atmosphere image (blur, gradients and
/// grain baked from the design boards) so runtime rendering stays on the GPU
/// image/composite path. Editorial Mono additionally draws its library rules
/// dynamically so they stay aligned with the responsive sidebar and titlebar.
pub fn render(theme: &Theme, sidebar_width: f32) -> Div {
    let base = div()
        .absolute()
        .inset_0()
        .size_full()
        .overflow_hidden()
        .bg(theme.bg)
        .child(
            img(background_image(theme.id))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover),
        );

    if theme.id == ThemeId::EditorialMono {
        base.child(editorial_rules(theme, sidebar_width))
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(0.0)), size(px(1120.0), px(720.0)))
    }

    fn webp_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
        if bytes.len() < 30 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
            return None;
        }
        let chunk = &bytes[12..16];
        match chunk {
            b"VP8X" => {
                let width = 1 + u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]);
                let height = 1 + u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]);
                Some((width, height))
            }
            b"VP8 " => {
                let width = u32::from_le_bytes([bytes[26], bytes[27], 0, 0]) & 0x3fff;
                let height = u32::from_le_bytes([bytes[28], bytes[29], 0, 0]) & 0x3fff;
                Some((width, height))
            }
            _ => None,
        }
    }

    #[test]
    fn every_theme_ships_a_portrait_ready_webp_background() {
        let mut ids = std::collections::HashSet::new();
        for theme in [
            ThemeId::AuroraGlass,
            ThemeId::NeonPulse,
            ThemeId::VinylAtelier,
            ThemeId::EditorialMono,
        ] {
            let bytes = background_bytes(theme);
            assert!(bytes.len() > 8_000, "{theme:?} background asset is too small");
            let (width, height) = webp_dimensions(bytes).expect("valid WebP header");
            assert_eq!((width, height), (1920, 1200), "{theme:?} asset dimensions");
            assert!(
                ids.insert(background_image(theme).id),
                "duplicate background asset"
            );
        }
    }

    #[test]
    fn background_cache_keeps_only_the_active_theme() {
        let first = background_image(ThemeId::AuroraGlass);
        let second = background_image(ThemeId::AuroraGlass);
        assert!(Arc::ptr_eq(&first, &second));
        let switched = background_image(ThemeId::NeonPulse);
        assert!(!Arc::ptr_eq(&first, &switched));
        let back = background_image(ThemeId::AuroraGlass);
        assert!(!Arc::ptr_eq(&first, &back));
        let size = back.size(0);
        assert_eq!((u32::from(size.width), u32::from(size.height)), (1920, 1200));
    }

    #[test]
    fn editorial_rules_anchor_to_sidebar_and_titlebar() {
        let bounds = test_bounds();
        let (origin_x, origin_y, width, height, sidebar_x) =
            editorial_rule_bounds(bounds, 196.0);
        assert!((origin_x - 0.0).abs() < 0.01);
        assert!((origin_y - 0.0).abs() < 0.01);
        assert!((width - 1120.0).abs() < 0.01);
        assert!((height - 720.0).abs() < 0.01);
        assert!((sidebar_x - 196.0).abs() < 0.01);

        let first_rule_y = origin_y + TITLEBAR_HEIGHT;
        assert!(first_rule_y > 0.0);
        assert!(first_rule_y + 72.0 < origin_y + height);
    }

    #[test]
    fn editorial_rules_clamp_sidebar_inside_the_window() {
        let (_, _, _, _, wide_sidebar) = editorial_rule_bounds(test_bounds(), 2_000.0);
        assert!((wide_sidebar - 1120.0).abs() < 0.01);
        let (_, _, _, _, negative_sidebar) = editorial_rule_bounds(test_bounds(), -40.0);
        assert!((negative_sidebar - 0.0).abs() < 0.01);
    }
}
