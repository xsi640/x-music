#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breakpoint {
    Compact,
    Medium,
    Wide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutMetrics {
    pub breakpoint: Breakpoint,
    pub sidebar_width: f32,
    pub lyrics_width: f32,
    pub show_sidebar_labels: bool,
    pub lyrics_as_drawer: bool,
    pub horizontal_padding: f32,
    pub hero_cover: f32,
    pub hero_title: f32,
}

pub fn layout_for_width(width: f32) -> LayoutMetrics {
    if width < 1120.0 {
        LayoutMetrics {
            breakpoint: Breakpoint::Compact,
            sidebar_width: 64.0,
            lyrics_width: 286.0,
            show_sidebar_labels: false,
            lyrics_as_drawer: true,
            horizontal_padding: 22.0,
            hero_cover: 176.0,
            hero_title: 38.0,
        }
    } else if width < 1360.0 {
        LayoutMetrics {
            breakpoint: Breakpoint::Medium,
            sidebar_width: 196.0,
            lyrics_width: 272.0,
            show_sidebar_labels: true,
            lyrics_as_drawer: false,
            horizontal_padding: 24.0,
            hero_cover: 184.0,
            hero_title: 42.0,
        }
    } else {
        LayoutMetrics {
            breakpoint: Breakpoint::Wide,
            sidebar_width: 224.0,
            lyrics_width: 306.0,
            show_sidebar_labels: true,
            lyrics_as_drawer: false,
            horizontal_padding: 32.0,
            hero_cover: 224.0,
            hero_title: 50.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints_cover_supported_window_widths() {
        assert_eq!(layout_for_width(960.0).breakpoint, Breakpoint::Compact);
        assert_eq!(layout_for_width(1119.0).breakpoint, Breakpoint::Compact);
        assert_eq!(layout_for_width(1120.0).breakpoint, Breakpoint::Medium);
        assert_eq!(layout_for_width(1359.0).breakpoint, Breakpoint::Medium);
        assert_eq!(layout_for_width(1360.0).breakpoint, Breakpoint::Wide);
        assert_eq!(layout_for_width(1600.0).breakpoint, Breakpoint::Wide);
    }

    #[test]
    fn compact_mode_uses_icon_rail_and_lyrics_drawer() {
        let compact = layout_for_width(960.0);
        assert_eq!(compact.sidebar_width, 64.0);
        assert!(!compact.show_sidebar_labels);
        assert!(compact.lyrics_as_drawer);
        assert!(layout_for_width(1120.0).sidebar_width > compact.sidebar_width);
    }
}
