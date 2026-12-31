use std::sync::Arc;

use gpui::{
    Background, BoxShadow, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Hsla, Rgba,
    font, linear_color_stop, linear_gradient, px, rgb, rgba,
};
use x_music_core::ThemeId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayFace {
    Sans,
    Serif,
    Mono,
}

#[derive(Clone)]
pub struct Theme {
    pub id: ThemeId,
    pub is_light: bool,
    pub bg: Hsla,
    pub bg_alt: Hsla,
    pub bg_deep: Hsla,
    pub glow_a: Hsla,
    pub glow_b: Hsla,
    pub glow_c: Hsla,
    pub panel: Hsla,
    pub panel_strong: Hsla,
    pub panel_hover: Hsla,
    pub panel_active: Hsla,
    pub panel_solid: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub divider: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_tertiary: Hsla,
    pub text_faint: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_border: Hsla,
    pub accent_2: Hsla,
    pub accent_3: Hsla,
    pub accent_ink: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub dock_bg: Hsla,
    pub titlebar_bg: Hsla,
    pub sidebar_bg: Hsla,
    pub overlay: Hsla,
    pub shadow_color: Hsla,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub radius_xl: f32,
    pub display: DisplayFace,
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn with_alpha(hex: u32, alpha: f32) -> Hsla {
    color(hex).opacity(alpha)
}

/// OpenType features that keep digits and counters from shifting width as they change.
pub fn tabular_features() -> FontFeatures {
    FontFeatures(Arc::new(vec![
        ("tnum".into(), 1),
        ("lnum".into(), 1),
    ]))
}

impl Theme {
    pub fn from_id(id: ThemeId) -> Self {
        match id {
            ThemeId::AuroraGlass => Self::aurora(),
            ThemeId::NeonPulse => Self::neon(),
            ThemeId::VinylAtelier => Self::vinyl(),
            ThemeId::EditorialMono => Self::editorial(),
        }
    }

    fn aurora() -> Self {
        Self {
            id: ThemeId::AuroraGlass,
            is_light: false,
            bg: color(0x061015),
            bg_alt: color(0x0a171d),
            bg_deep: color(0x040a0f),
            glow_a: with_alpha(0x27dab7, 0.22),
            glow_b: with_alpha(0x6f5dff, 0.18),
            glow_c: with_alpha(0xff5fa7, 0.10),
            panel: with_alpha(0xffffff, 0.052),
            panel_strong: with_alpha(0xffffff, 0.082),
            panel_hover: with_alpha(0xffffff, 0.085),
            panel_active: with_alpha(0x7bffdf, 0.11),
            panel_solid: color(0x0c1b21),
            border: with_alpha(0xffffff, 0.095),
            border_strong: with_alpha(0xffffff, 0.17),
            divider: with_alpha(0xffffff, 0.06),
            text: color(0xf3faf8),
            text_muted: with_alpha(0xf3faf8, 0.59),
            text_tertiary: with_alpha(0xf3faf8, 0.50),
            text_faint: with_alpha(0xf3faf8, 0.35),
            accent: color(0x7bffdf),
            accent_soft: with_alpha(0x7bffdf, 0.10),
            accent_border: with_alpha(0x7bffdf, 0.24),
            accent_2: color(0x8e83ff),
            accent_3: color(0xff73b6),
            accent_ink: color(0x052e29),
            success: color(0x72f2bd),
            warning: color(0xf4d47a),
            danger: color(0xff7391),
            dock_bg: with_alpha(0x071116, 0.88),
            titlebar_bg: with_alpha(0x071116, 0.82),
            sidebar_bg: with_alpha(0x071318, 0.64),
            overlay: with_alpha(0x010607, 0.70),
            shadow_color: with_alpha(0x000000, 0.48),
            radius_sm: 7.0,
            radius_md: 11.0,
            radius_lg: 16.0,
            radius_xl: 22.0,
            display: DisplayFace::Sans,
        }
    }

    fn neon() -> Self {
        Self {
            id: ThemeId::NeonPulse,
            is_light: false,
            bg: color(0x06020d),
            bg_alt: color(0x0c0618),
            bg_deep: color(0x030107),
            glow_a: with_alpha(0xff2e9a, 0.20),
            glow_b: with_alpha(0x16f2ff, 0.16),
            glow_c: with_alpha(0x6b2bff, 0.20),
            panel: with_alpha(0x16f2ff, 0.04),
            panel_strong: with_alpha(0x16f2ff, 0.07),
            panel_hover: with_alpha(0x16f2ff, 0.085),
            panel_active: with_alpha(0xff2e9a, 0.14),
            panel_solid: color(0x0b0614),
            border: with_alpha(0x16f2ff, 0.20),
            border_strong: with_alpha(0xff2e9a, 0.42),
            divider: with_alpha(0x16f2ff, 0.11),
            text: color(0xf8f4ff),
            text_muted: with_alpha(0xf8f4ff, 0.59),
            text_tertiary: with_alpha(0xf8f4ff, 0.50),
            text_faint: with_alpha(0xf8f4ff, 0.34),
            accent: color(0x16f2ff),
            accent_soft: with_alpha(0x16f2ff, 0.095),
            accent_border: with_alpha(0x16f2ff, 0.36),
            accent_2: color(0xff2e9a),
            accent_3: color(0xffe96e),
            accent_ink: color(0x10020c),
            success: color(0x53ffc2),
            warning: color(0xffe96e),
            danger: color(0xff467b),
            dock_bg: with_alpha(0x05020c, 0.94),
            titlebar_bg: with_alpha(0x05020c, 0.90),
            sidebar_bg: with_alpha(0x07040f, 0.74),
            overlay: with_alpha(0x020007, 0.78),
            shadow_color: with_alpha(0x000000, 0.60),
            radius_sm: 0.0,
            radius_md: 2.0,
            radius_lg: 4.0,
            radius_xl: 6.0,
            display: DisplayFace::Sans,
        }
    }

    fn vinyl() -> Self {
        Self {
            id: ThemeId::VinylAtelier,
            is_light: false,
            bg: color(0x1b150f),
            bg_alt: color(0x221a13),
            bg_deep: color(0x0d0a08),
            glow_a: with_alpha(0xc9995d, 0.17),
            glow_b: with_alpha(0x7a4e2d, 0.15),
            glow_c: with_alpha(0xf4eadc, 0.06),
            panel: with_alpha(0xf4eadc, 0.05),
            panel_strong: with_alpha(0xf4eadc, 0.082),
            panel_hover: with_alpha(0xf4eadc, 0.10),
            panel_active: with_alpha(0xc9995d, 0.18),
            panel_solid: color(0x201811),
            border: with_alpha(0xd0a971, 0.22),
            border_strong: with_alpha(0xd7b174, 0.42),
            divider: with_alpha(0xcfa76d, 0.16),
            text: color(0xf0e5d5),
            text_muted: with_alpha(0xf0e5d5, 0.61),
            text_tertiary: with_alpha(0xf0e5d5, 0.54),
            text_faint: with_alpha(0xf0e5d5, 0.36),
            accent: color(0xc9995d),
            accent_soft: with_alpha(0xc9995d, 0.13),
            accent_border: with_alpha(0xc9995d, 0.34),
            accent_2: color(0xe8c99a),
            accent_3: color(0x9b7550),
            accent_ink: color(0x21160f),
            success: color(0xa9c58a),
            warning: color(0xe1bd72),
            danger: color(0xd67b6e),
            dock_bg: with_alpha(0x0e0b08, 0.96),
            titlebar_bg: with_alpha(0x110d09, 0.92),
            sidebar_bg: with_alpha(0x18120d, 0.72),
            overlay: with_alpha(0x0a0705, 0.72),
            shadow_color: with_alpha(0x000000, 0.55),
            radius_sm: 2.0,
            radius_md: 4.0,
            radius_lg: 6.0,
            radius_xl: 10.0,
            display: DisplayFace::Serif,
        }
    }

    fn editorial() -> Self {
        Self {
            id: ThemeId::EditorialMono,
            is_light: true,
            bg: color(0xf5f2eb),
            bg_alt: color(0xede9e0),
            bg_deep: color(0xe4dfd4),
            glow_a: with_alpha(0x1746f5, 0.06),
            glow_b: with_alpha(0xefb242, 0.08),
            glow_c: with_alpha(0xffffff, 0.45),
            panel: color(0xefebe2),
            panel_strong: color(0xfbf9f4),
            panel_hover: color(0xe3ded3),
            panel_active: with_alpha(0x1746f5, 0.095),
            panel_solid: color(0xfbf9f4),
            border: color(0xb4ab9c),
            border_strong: color(0x111212),
            divider: with_alpha(0x111212, 0.13),
            text: color(0x111212),
            text_muted: color(0x655f56),
            text_tertiary: color(0x6b655c),
            text_faint: color(0x928b80),
            accent: color(0x1746f5),
            accent_soft: with_alpha(0x1746f5, 0.09),
            accent_border: with_alpha(0x1746f5, 0.36),
            accent_2: color(0x111212),
            accent_3: color(0xdba63b),
            accent_ink: color(0xffffff),
            success: color(0x2a7d58),
            warning: color(0x805506),
            danger: color(0xc43838),
            dock_bg: with_alpha(0xfbf9f4, 0.98),
            titlebar_bg: with_alpha(0xf5f2eb, 0.93),
            sidebar_bg: with_alpha(0xefebe2, 0.84),
            overlay: with_alpha(0xf4f1e9, 0.82),
            shadow_color: with_alpha(0x111212, 0.17),
            radius_sm: 0.0,
            radius_md: 0.0,
            radius_lg: 2.0,
            radius_xl: 3.0,
            display: DisplayFace::Serif,
        }
    }

    pub fn is_neon_pulse(&self) -> bool {
        self.id == ThemeId::NeonPulse
    }

    pub fn is_vinyl_atelier(&self) -> bool {
        self.id == ThemeId::VinylAtelier
    }

    fn cjk_sans_fallbacks() -> FontFallbacks {
        FontFallbacks::from_fonts(vec![
            "Microsoft YaHei UI".into(),
            "Noto Sans SC".into(),
            "Noto Sans CJK SC".into(),
            "Source Han Sans SC".into(),
            "Segoe UI".into(),
            "PingFang SC".into(),
            "Hiragino Sans GB".into(),
            "SF Pro Text".into(),
            "Helvetica Neue".into(),
            "DejaVu Sans".into(),
        ])
    }

    fn cjk_serif_fallbacks() -> FontFallbacks {
        FontFallbacks::from_fonts(vec![
            "Noto Serif SC".into(),
            "Noto Serif CJK SC".into(),
            "SimSun".into(),
            "Microsoft YaHei UI".into(),
            "Songti SC".into(),
            "STSong".into(),
            "Noto Serif CJK SC".into(),
        ])
    }

    pub fn ui_font(&self, weight: f32) -> Font {
        let mut font = match self.id {
            ThemeId::NeonPulse => font("Chakra Petch"),
            ThemeId::VinylAtelier => font("Manrope"),
            _ => font("Sora"),
        };
        font.weight = FontWeight(weight);
        font.fallbacks = Some(Self::cjk_sans_fallbacks());
        font
    }

    pub fn display_font(&self, weight: f32) -> Font {
        if self.id == ThemeId::NeonPulse {
            let mut font = font("Chakra Petch");
            font.weight = FontWeight(weight);
            font.fallbacks = Some(Self::cjk_sans_fallbacks());
            return font;
        }
        if self.id == ThemeId::VinylAtelier {
            let mut font = font("Cormorant Garamond");
            font.weight = FontWeight(weight);
            font.fallbacks = Some(Self::cjk_serif_fallbacks());
            return font;
        }
        match self.display {
            DisplayFace::Sans => {
                let mut font = font("Sora");
                font.weight = FontWeight(weight);
                font.fallbacks = Some(Self::cjk_sans_fallbacks());
                font
            }
            DisplayFace::Serif => {
                let mut font = font("Cambria");
                font.weight = FontWeight(weight);
                font.fallbacks = Some(Self::cjk_serif_fallbacks());
                font
            }
            DisplayFace::Mono => {
                let mut font = font("Cascadia Mono");
                font.weight = FontWeight(weight);
                font.fallbacks = Some(FontFallbacks::from_fonts(vec![
                    "Consolas".into(),
                    "Microsoft YaHei UI".into(),
                ]));
                font
            }
        }
    }

    pub fn accent_serif_font(&self, weight: f32) -> Font {
        if self.id == ThemeId::VinylAtelier {
            let mut font = font("Cormorant Garamond");
            font.weight = FontWeight(weight);
            font.style = FontStyle::Italic;
            font.fallbacks = Some(Self::cjk_serif_fallbacks());
            font
        } else {
            self.display_font(weight)
        }
    }

    pub fn mono_font(&self, weight: f32) -> Font {
        let mut font = match self.id {
            ThemeId::NeonPulse | ThemeId::VinylAtelier => font("Share Tech Mono"),
            _ => font("Cascadia Mono"),
        };
        font.weight = FontWeight(weight);
        font.fallbacks = Some(FontFallbacks::from_fonts(vec![
            "Consolas".into(),
            "Microsoft YaHei UI".into(),
            "SF Mono".into(),
            "Menlo".into(),
            "DejaVu Sans Mono".into(),
            "Noto Sans Mono".into(),
        ]));
        font
    }

    pub fn label_font(&self, weight: f32) -> Font {
        if matches!(self.id, ThemeId::NeonPulse | ThemeId::VinylAtelier) {
            self.mono_font(weight)
        } else {
            self.ui_font(weight)
        }
    }

    pub fn theme_label_font(&self, weight: f32) -> Font {
        match self.id {
            ThemeId::NeonPulse => self.mono_font(weight),
            ThemeId::VinylAtelier => self.accent_serif_font(weight),
            _ => self.ui_font(weight),
        }
    }

    pub fn theme_label_color(&self) -> Hsla {
        match self.id {
            ThemeId::NeonPulse => self.accent_2,
            ThemeId::VinylAtelier => self.accent,
            _ => self.text_muted,
        }
    }

    pub fn brand_text_color(&self) -> Hsla {
        if self.is_neon_pulse() {
            self.accent
        } else {
            self.text
        }
    }

    pub fn brand_dot_color(&self) -> Hsla {
        match self.id {
            ThemeId::NeonPulse => self.accent_2,
            _ => self.accent,
        }
    }

    pub fn brand_icon_backdrop(&self) -> Background {
        match self.id {
            ThemeId::VinylAtelier => linear_gradient(
                145.,
                linear_color_stop(self.accent_2, 0.0),
                linear_color_stop(self.accent_3, 1.0),
            ),
            _ => self.accent.into(),
        }
    }

    pub fn lyrics_palette(&self) -> Self {
        let mut palette = self.clone();
        if self.is_vinyl_atelier() {
            palette.bg_alt = color(0xe8dbc6);
            palette.panel = color(0xe8dbc6);
            palette.panel_strong = color(0xf0e4d0);
            palette.panel_solid = color(0xe8dbc6);
            palette.panel_hover = with_alpha(0x5c3b22, 0.08);
            palette.panel_active = with_alpha(0x5c3b22, 0.12);
            palette.border = with_alpha(0x4b301b, 0.28);
            palette.border_strong = with_alpha(0x4b301b, 0.40);
            palette.divider = with_alpha(0x4b301b, 0.22);
            palette.text = color(0x30241b);
            palette.text_muted = color(0x62513f);
            palette.text_tertiary = color(0x74604c);
            palette.text_faint = with_alpha(0x30241b, 0.36);
            palette.accent = color(0x8a3d32);
            palette.accent_soft = with_alpha(0x8a3d32, 0.10);
            palette.accent_border = with_alpha(0x8a3d32, 0.35);
            palette.accent_2 = color(0x8c745c);
            palette.accent_ink = color(0xf8f0e0);
            palette.overlay = with_alpha(0x1a120c, 0.28);
            palette.shadow_color = with_alpha(0x000000, 0.38);
        } else if self.is_neon_pulse() {
            palette.bg_alt = color(0x0c0518);
            palette.panel_solid = color(0x0b0418);
            palette.border = self.accent_2.opacity(0.26);
            palette.divider = self.accent.opacity(0.12);
        }
        palette
    }

    pub fn soft_shadow(&self) -> Vec<BoxShadow> {
        let (lift, blur) = match self.id {
            ThemeId::EditorialMono => (5.0, 8.0),
            ThemeId::NeonPulse => (10.0, 26.0),
            ThemeId::VinylAtelier => (12.0, 30.0),
            ThemeId::AuroraGlass => (14.0, 36.0),
        };
        vec![
            BoxShadow::new(px(0.), px(lift), self.shadow_color)
                .blur_radius(px(blur))
                .spread_radius(px(0.)),
        ]
    }

    pub fn accent_shadow(&self) -> Vec<BoxShadow> {
        match self.id {
            ThemeId::EditorialMono => self.soft_shadow(),
            ThemeId::NeonPulse => vec![
                BoxShadow::new(px(0.), px(7.), self.accent_2.opacity(0.56))
                    .blur_radius(px(24.))
                    .spread_radius(px(0.)),
            ],
            ThemeId::VinylAtelier => vec![
                BoxShadow::new(px(0.), px(10.), self.accent.opacity(0.50))
                    .blur_radius(px(24.))
                    .spread_radius(px(0.)),
            ],
            ThemeId::AuroraGlass => vec![
                BoxShadow::new(px(0.), px(7.), self.accent.opacity(0.25))
                    .blur_radius(px(22.))
                    .spread_radius(px(0.)),
            ],
        }
    }

    pub fn sidebar_surface(&self) -> Background {
        match self.id {
            ThemeId::AuroraGlass | ThemeId::VinylAtelier => Hsla::transparent_black().into(),
            ThemeId::NeonPulse => linear_gradient(
                180.,
                linear_color_stop(self.bg_alt.opacity(0.82), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.66), 1.0),
            ),
            ThemeId::EditorialMono => self.sidebar_bg.into(),
        }
    }

    pub fn sidebar_border_color(&self) -> Hsla {
        match self.id {
            ThemeId::AuroraGlass | ThemeId::VinylAtelier => Hsla::transparent_black(),
            ThemeId::NeonPulse => self.accent.opacity(0.14),
            ThemeId::EditorialMono => self.divider,
        }
    }

    pub fn titlebar_border_color(&self) -> Hsla {
        match self.id {
            ThemeId::NeonPulse => self.accent_2.opacity(0.27),
            ThemeId::VinylAtelier => self.accent.opacity(0.17),
            _ => self.divider,
        }
    }

    pub fn dock_border_color(&self) -> Hsla {
        match self.id {
            ThemeId::NeonPulse => self.accent_2.opacity(0.24),
            ThemeId::VinylAtelier => self.accent.opacity(0.18),
            _ => self.divider,
        }
    }

    pub fn titlebar_underline(&self) -> Background {
        match self.id {
            ThemeId::NeonPulse => linear_gradient(
                90.,
                linear_color_stop(self.accent.opacity(0.10), 0.0),
                linear_color_stop(self.accent_2.opacity(0.42), 1.0),
            ),
            _ => self.accent.opacity(0.55).into(),
        }
    }

    pub fn active_indicator(&self) -> Hsla {
        if self.is_neon_pulse() {
            self.accent_2
        } else {
            self.accent
        }
    }

    pub fn card_backdrop(&self) -> Background {
        match self.id {
            ThemeId::NeonPulse => linear_gradient(
                145.,
                linear_color_stop(self.bg_alt.opacity(0.84), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.74), 1.0),
            ),
            ThemeId::VinylAtelier => linear_gradient(
                150.,
                linear_color_stop(self.bg_alt.opacity(0.76), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.66), 1.0),
            ),
            _ => self.panel.into(),
        }
    }

    pub fn primary_fill(&self) -> Background {
        match self.id {
            ThemeId::NeonPulse => self.accent_2.into(),
            ThemeId::VinylAtelier => linear_gradient(
                145.,
                linear_color_stop(self.accent_2, 0.0),
                linear_color_stop(self.accent_3, 1.0),
            ),
            _ => self.accent.into(),
        }
    }

    pub fn primary_fill_hover(&self) -> Background {
        match self.id {
            ThemeId::NeonPulse => self.accent_2.opacity(0.88).into(),
            ThemeId::VinylAtelier => linear_gradient(
                145.,
                linear_color_stop(self.accent_2, 0.0),
                linear_color_stop(self.accent, 1.0),
            ),
            _ => self.accent_2.into(),
        }
    }

    pub fn primary_fill_active(&self) -> Background {
        match self.id {
            ThemeId::NeonPulse => self.accent_2.into(),
            ThemeId::VinylAtelier => self.accent.into(),
            _ => self.accent.into(),
        }
    }

    pub fn primary_border_color(&self) -> Hsla {
        match self.id {
            ThemeId::NeonPulse | ThemeId::VinylAtelier => self.accent_2.opacity(0.45),
            _ => self.accent_border,
        }
    }

    pub fn progress_fill(&self) -> Background {
        match self.id {
            ThemeId::NeonPulse => linear_gradient(
                90.,
                linear_color_stop(self.accent, 0.0),
                linear_color_stop(self.accent_2, 1.0),
            ),
            ThemeId::VinylAtelier => linear_gradient(
                90.,
                linear_color_stop(self.accent_3, 0.0),
                linear_color_stop(self.accent_2, 1.0),
            ),
            _ => self.accent.into(),
        }
    }

    pub fn progress_knob_color(&self) -> Hsla {
        match self.id {
            ThemeId::NeonPulse | ThemeId::VinylAtelier => self.accent_2,
            _ => self.accent,
        }
    }

    pub fn slider_track_color(&self) -> Hsla {
        match self.id {
            ThemeId::NeonPulse => self.accent.opacity(0.16),
            ThemeId::VinylAtelier => self.accent.opacity(0.24),
            _ => self.border_strong,
        }
    }

    pub fn hero_backdrop(&self) -> gpui::Background {
        match self.id {
            ThemeId::AuroraGlass => linear_gradient(
                145.,
                linear_color_stop(self.bg_alt.opacity(0.46), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.24), 1.0),
            ),
            ThemeId::NeonPulse => linear_gradient(
                145.,
                linear_color_stop(self.bg_alt.opacity(0.56), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.32), 1.0),
            ),
            ThemeId::VinylAtelier => linear_gradient(
                145.,
                linear_color_stop(self.bg_alt.opacity(0.48), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.28), 1.0),
            ),
            ThemeId::EditorialMono => linear_gradient(
                145.,
                linear_color_stop(self.panel_strong.opacity(0.82), 0.0),
                linear_color_stop(self.bg_alt.opacity(0.62), 1.0),
            ),
        }
        .into()
    }

    pub fn titlebar_backdrop(&self) -> gpui::Background {
        match self.id {
            ThemeId::AuroraGlass => linear_gradient(
                180.,
                linear_color_stop(self.bg_deep.opacity(0.72), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.13), 1.0),
            ),
            ThemeId::NeonPulse => linear_gradient(
                180.,
                linear_color_stop(self.bg_deep.opacity(0.92), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.84), 1.0),
            ),
            ThemeId::VinylAtelier => linear_gradient(
                180.,
                linear_color_stop(self.bg_deep.opacity(0.94), 0.0),
                linear_color_stop(self.bg_deep.opacity(0.68), 1.0),
            ),
            ThemeId::EditorialMono => linear_gradient(
                180.,
                linear_color_stop(self.bg.opacity(0.94), 0.0),
                linear_color_stop(self.bg.opacity(0.90), 1.0),
            ),
        }
        .into()
    }

    pub fn accent_gradient(&self) -> gpui::Background {
        match self.id {
            ThemeId::NeonPulse => linear_gradient(
                135.,
                linear_color_stop(self.accent, 0.0),
                linear_color_stop(self.accent_2, 1.0),
            ),
            ThemeId::VinylAtelier => linear_gradient(
                145.,
                linear_color_stop(self.accent_2, 0.0),
                linear_color_stop(self.accent_3, 1.0),
            ),
            _ => linear_gradient(
                135.,
                linear_color_stop(self.accent, 0.0),
                linear_color_stop(self.accent_2, 1.0),
            ),
        }
        .into()
    }

    pub fn active_row_bg(&self) -> gpui::Background {
        match self.id {
            ThemeId::NeonPulse => linear_gradient(
                90.,
                linear_color_stop(self.accent_2.opacity(0.18), 0.0),
                linear_color_stop(self.accent.opacity(0.04), 0.75),
            ),
            ThemeId::VinylAtelier => linear_gradient(
                90.,
                linear_color_stop(self.accent.opacity(0.16), 0.0),
                linear_color_stop(self.accent.opacity(0.02), 0.78),
            ),
            _ => linear_gradient(
                90.,
                linear_color_stop(self.accent_soft, 0.0),
                linear_color_stop(self.panel.opacity(0.0), 1.0),
            ),
        }
        .into()
    }
}

pub fn rgba_hex(hex: u32, alpha: f32) -> Hsla {
    color(hex).opacity(alpha)
}

#[allow(dead_code)]
pub fn raw_rgba(hex: u32) -> Rgba {
    rgba(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composite(foreground: Rgba, background: Rgba) -> Rgba {
        Rgba {
            r: foreground.r * foreground.a + background.r * (1.0 - foreground.a),
            g: foreground.g * foreground.a + background.g * (1.0 - foreground.a),
            b: foreground.b * foreground.a + background.b * (1.0 - foreground.a),
            a: 1.0,
        }
    }

    fn luminance(color: Rgba) -> f32 {
        fn channel(value: f32) -> f32 {
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
    }

    fn contrast_ratio(foreground: Hsla, background: Rgba) -> f32 {
        let foreground = composite(foreground.to_rgb(), background);
        let foreground_luminance = luminance(foreground);
        let background_luminance = luminance(background);
        (foreground_luminance.max(background_luminance) + 0.05)
            / (foreground_luminance.min(background_luminance) + 0.05)
    }

    #[test]
    fn functional_text_tokens_meet_wcag_aa_on_background_and_panel() {
        let ids = [
            ThemeId::AuroraGlass,
            ThemeId::NeonPulse,
            ThemeId::VinylAtelier,
            ThemeId::EditorialMono,
        ];
        for id in ids {
            let theme = Theme::from_id(id);
            let background = composite(theme.bg.to_rgb(), Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
            let panel = composite(theme.panel.to_rgb(), background);
            let tokens = [
                ("text", theme.text),
                ("text_muted", theme.text_muted),
                ("text_tertiary", theme.text_tertiary),
                ("warning", theme.warning),
            ];
            for (name, token) in tokens {
                for (surface_name, surface) in [("bg", background), ("panel", panel)] {
                    let ratio = contrast_ratio(token, surface);
                    assert!(
                        ratio >= 4.5,
                        "{id:?} {name} on {surface_name} has contrast {ratio:.2}, expected >= 4.5"
                    );
                }
            }
        }
    }

    #[test]
    fn text_tertiary_is_stronger_than_decorative_faint() {
        for id in [
            ThemeId::AuroraGlass,
            ThemeId::NeonPulse,
            ThemeId::VinylAtelier,
            ThemeId::EditorialMono,
        ] {
            let theme = Theme::from_id(id);
            assert!(theme.text_tertiary.a > theme.text_faint.a || theme.is_light);
        }
    }
}
