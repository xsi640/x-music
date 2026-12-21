#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breakpoint {
    Compact,
    Medium,
    Wide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutMetrics {
    pub breakpoint: Breakpoint,
    pub dense_height: bool,
    pub sidebar_width: f32,
    pub lyrics_width: f32,
    pub show_sidebar_labels: bool,
    pub lyrics_as_drawer: bool,
    pub horizontal_padding: f32,
    pub hero_cover: f32,
    pub hero_title: f32,
}

pub fn layout_for_width(width: f32) -> LayoutMetrics {
    layout_for_size(width, 720.0)
}

pub fn layout_for_size(width: f32, height: f32) -> LayoutMetrics {
    let mut metrics = if width < 1120.0 {
        LayoutMetrics {
            breakpoint: Breakpoint::Compact,
            dense_height: false,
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
            dense_height: false,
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
            dense_height: false,
            sidebar_width: 224.0,
            lyrics_width: 306.0,
            show_sidebar_labels: true,
            lyrics_as_drawer: false,
            horizontal_padding: 32.0,
            hero_cover: 224.0,
            hero_title: 50.0,
        }
    };
    metrics.dense_height = height > 0.0 && height < 720.0;
    metrics
}

/// Inline lyrics keep enough room for multi-column grids only by default on
/// wide windows; Compact uses the drawer and Medium defaults to collapsed.
pub const fn default_lyrics_open(breakpoint: Breakpoint) -> bool {
    matches!(breakpoint, Breakpoint::Wide)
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

    #[test]
    fn dense_height_activates_only_below_default_window_height() {
        assert!(layout_for_size(960.0, 640.0).dense_height);
        assert!(layout_for_size(960.0, 719.0).dense_height);
        assert!(!layout_for_size(960.0, 720.0).dense_height);
        assert!(!layout_for_size(1360.0, 900.0).dense_height);
        assert!(!layout_for_size(960.0, 0.0).dense_height);
        assert_eq!(layout_for_width(960.0), layout_for_size(960.0, 720.0));
    }

    #[test]
    fn inline_lyrics_default_open_only_on_wide_windows() {
        assert!(!default_lyrics_open(Breakpoint::Compact));
        assert!(!default_lyrics_open(Breakpoint::Medium));
        assert!(default_lyrics_open(Breakpoint::Wide));
        assert!(!layout_for_size(1120.0, 720.0).dense_height);
    }
}
