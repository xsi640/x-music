use gpui::{
    BoxShadow, Font, FontFallbacks, FontWeight, Hsla, Rgba, font, linear_color_stop,
    linear_gradient, px, rgb, rgba,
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
            dock_bg: with_alpha(0x071116, 0.97),
            titlebar_bg: with_alpha(0x071116, 0.94),
            sidebar_bg: with_alpha(0x071318, 0.72),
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
            panel: with_alpha(0x16f2ff, 0.038),
            panel_strong: with_alpha(0xffffff, 0.066),
            panel_hover: with_alpha(0x16f2ff, 0.085),
            panel_active: with_alpha(0xff2e9a, 0.14),
            panel_solid: color(0x0b0614),
            border: with_alpha(0x16f2ff, 0.18),
            border_strong: with_alpha(0xff2e9a, 0.42),
            divider: with_alpha(0xffffff, 0.075),
            text: color(0xf8f4ff),
            text_muted: with_alpha(0xf8f4ff, 0.59),
            text_faint: with_alpha(0xf8f4ff, 0.34),
            accent: color(0x16f2ff),
            accent_soft: with_alpha(0x16f2ff, 0.095),
            accent_border: with_alpha(0x16f2ff, 0.36),
            accent_2: color(0xff2e9a),
            accent_3: color(0xffe96e),
            accent_ink: color(0x04151a),
            success: color(0x53ffc2),
            warning: color(0xffe96e),
            danger: color(0xff467b),
            dock_bg: with_alpha(0x07030f, 0.98),
            titlebar_bg: with_alpha(0x080311, 0.96),
            sidebar_bg: with_alpha(0x090415, 0.80),
            overlay: with_alpha(0x020007, 0.78),
            shadow_color: with_alpha(0x000000, 0.62),
            radius_sm: 3.0,
            radius_md: 5.0,
            radius_lg: 8.0,
            radius_xl: 11.0,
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
            panel: with_alpha(0xf4eadc, 0.045),
            panel_strong: with_alpha(0xf4eadc, 0.075),
            panel_hover: with_alpha(0xf4eadc, 0.085),
            panel_active: with_alpha(0xc9995d, 0.16),
            panel_solid: color(0x201811),
            border: with_alpha(0xf4eadc, 0.10),
            border_strong: with_alpha(0xc9995d, 0.38),
            divider: with_alpha(0xf4eadc, 0.07),
            text: color(0xf0e5d5),
            text_muted: with_alpha(0xf0e5d5, 0.61),
            text_faint: with_alpha(0xf0e5d5, 0.36),
            accent: color(0xc9995d),
            accent_soft: with_alpha(0xc9995d, 0.13),
            accent_border: with_alpha(0xc9995d, 0.34),
            accent_2: color(0xe8c99a),
            accent_3: color(0x9b7550),
            accent_ink: color(0x1b1209),
            success: color(0xa9c58a),
            warning: color(0xe1bd72),
            danger: color(0xd67b6e),
            dock_bg: with_alpha(0x120e0b, 0.98),
            titlebar_bg: with_alpha(0x1a140e, 0.96),
            sidebar_bg: with_alpha(0x18120d, 0.80),
            overlay: with_alpha(0x0a0705, 0.72),
            shadow_color: with_alpha(0x000000, 0.52),
            radius_sm: 8.0,
            radius_md: 13.0,
            radius_lg: 20.0,
            radius_xl: 28.0,
            display: DisplayFace::Serif,
        }
    }

    fn editorial() -> Self {
        Self {
            id: ThemeId::EditorialMono,
            is_light: true,
            bg: color(0xf5f2eb),
            bg_alt: color(0xeeeae1),
            bg_deep: color(0xe7e2d7),
            glow_a: with_alpha(0x1746f5, 0.06),
            glow_b: with_alpha(0xefb242, 0.08),
            glow_c: with_alpha(0xffffff, 0.45),
            panel: with_alpha(0x111212, 0.03),
            panel_strong: with_alpha(0x111212, 0.055),
            panel_hover: with_alpha(0x111212, 0.07),
            panel_active: with_alpha(0x1746f5, 0.095),
            panel_solid: color(0xfbf9f4),
            border: color(0xcfc9bd),
            border_strong: color(0x111212),
            divider: with_alpha(0x111212, 0.13),
            text: color(0x111212),
            text_muted: color(0x655f56),
            text_faint: color(0x928b80),
            accent: color(0x1746f5),
            accent_soft: with_alpha(0x1746f5, 0.09),
            accent_border: with_alpha(0x1746f5, 0.36),
            accent_2: color(0x111212),
            accent_3: color(0xdba63b),
            accent_ink: color(0xffffff),
            success: color(0x2a7d58),
            warning: color(0xa36e10),
            danger: color(0xc43838),
            dock_bg: with_alpha(0xfbf9f4, 0.98),
            titlebar_bg: with_alpha(0xf5f2eb, 0.97),
            sidebar_bg: with_alpha(0xefebe2, 0.90),
            overlay: with_alpha(0xf4f1e9, 0.82),
            shadow_color: with_alpha(0x111212, 0.17),
            radius_sm: 0.0,
            radius_md: 0.0,
            radius_lg: 2.0,
            radius_xl: 3.0,
            display: DisplayFace::Serif,
        }
    }

    pub fn ui_font(&self, weight: f32) -> Font {
        let mut font = font("Sora");
        font.weight = FontWeight(weight);
        font.fallbacks = Some(FontFallbacks::from_fonts(vec![
            "Microsoft YaHei UI".into(),
            "Noto Sans SC".into(),
            "Segoe UI".into(),
        ]));
        font
    }

    pub fn display_font(&self, weight: f32) -> Font {
        match self.display {
            DisplayFace::Sans => {
                let mut font = font("Sora");
                font.weight = FontWeight(weight);
                font.fallbacks = Some(FontFallbacks::from_fonts(vec![
                    "Microsoft YaHei UI".into(),
                    "Noto Sans SC".into(),
                    "Segoe UI".into(),
                ]));
                font
            }
            DisplayFace::Serif => {
                let family = if self.id == ThemeId::VinylAtelier {
                    "Georgia"
                } else {
                    "Cambria"
                };
                let mut font = font(family);
                font.weight = FontWeight(weight);
                font.fallbacks = Some(FontFallbacks::from_fonts(vec![
                    "Noto Serif SC".into(),
                    "SimSun".into(),
                    "Microsoft YaHei UI".into(),
                ]));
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

    pub fn mono_font(&self, weight: f32) -> Font {
        let mut font = font("Cascadia Mono");
        font.weight = FontWeight(weight);
        font.fallbacks = Some(FontFallbacks::from_fonts(vec![
            "Consolas".into(),
            "Microsoft YaHei UI".into(),
        ]));
        font
    }

    pub fn label_font(&self, weight: f32) -> Font {
        if self.id == ThemeId::NeonPulse {
            self.mono_font(weight)
        } else {
            self.ui_font(weight)
        }
    }

    pub fn soft_shadow(&self) -> Vec<BoxShadow> {
        let lift = if self.id == ThemeId::EditorialMono {
            5.0
        } else {
            14.0
        };
        vec![
            BoxShadow::new(px(0.), px(lift), self.shadow_color)
                .blur_radius(px(if self.id == ThemeId::EditorialMono { 8. } else { 36. }))
                .spread_radius(px(0.)),
        ]
    }

    pub fn accent_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow::new(px(0.), px(7.), self.accent.opacity(0.25))
                .blur_radius(px(22.))
                .spread_radius(px(0.)),
        ]
    }

    pub fn hero_backdrop(&self) -> gpui::Background {
        linear_gradient(
            145.,
            linear_color_stop(self.bg_alt, 0.0),
            linear_color_stop(self.bg_deep, 1.0),
        )
        .into()
    }

    pub fn accent_gradient(&self) -> gpui::Background {
        linear_gradient(
            135.,
            linear_color_stop(self.accent, 0.0),
            linear_color_stop(self.accent_2, 1.0),
        )
        .into()
    }

    pub fn active_row_bg(&self) -> gpui::Background {
        linear_gradient(
            90.,
            linear_color_stop(self.accent_soft, 0.0),
            linear_color_stop(self.panel.opacity(0.0), 1.0),
        )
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
