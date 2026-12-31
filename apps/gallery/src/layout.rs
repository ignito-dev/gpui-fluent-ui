//! Window bounds and fixed sizes for gallery examples and specimens.
//!
//! Use the layout library's `Space` or `rhythm` for gaps. Keep fixed sizes
//! on Fluent's four-pixel grid and include them in the grid test below.
//! Preserve exact dimensions for approved reference captures.

use gpui_fluent_ui::{Pixels, Point, Size, point, px, size};

/// The size the gallery's window opens at, in logical pixels.
pub const DEFAULT_WINDOW_SIZE: Size<Pixels> = size(px(1440.), px(960.));

/// The smallest the gallery's window can be made. No page scrolls sideways at
/// any size from here up.
pub const MIN_WINDOW_SIZE: Size<Pixels> = size(px(640.), px(400.));

/// The initial size of an isolated `--case` window before it fits its
/// specimen.
pub const CASE_WINDOW_INITIAL_SIZE: Size<Pixels> = size(px(480.), px(240.));

/// Align the window with the screen origin for framebuffer captures.
///
/// GPUI's X11 backend shifts the requested x coordinate by two pixels.
/// Without a window manager, GPUI cannot detect the offset. Recheck this
/// compensation under Xvfb when updating GPUI.
pub fn screen_origin() -> Point<Pixels> {
    let x = if cfg!(target_os = "linux") {
        px(-2.)
    } else {
        Pixels::ZERO
    };
    point(x, Pixels::ZERO)
}

/// Preferred and minimum title bar search widths.
pub const SEARCH_WIDTH: Pixels = px(352.);
pub const SEARCH_LEAST_WIDTH: Pixels = px(96.);

/// Minimum stage height for a live example.
pub const STAGE_LEAST_HEIGHT: Pixels = px(96.);

/// Minimum stage height for home page component cards.
pub const STICKER_HEIGHT: Pixels = px(144.);
/// Allow enough room for tall controls such as the month calendar.
pub const STICKER_TALL_HEIGHT: Pixels = px(288.);
/// The width of the date column on the Table sticker card.
pub const STICKER_COLUMN_WIDTH: Pixels = px(96.);
/// The initial leading pane width on the Splitter sticker card.
pub const STICKER_SPLITTER_START: Pixels = px(80.);

/// Height of the code actions below each example.
pub const FOOTER_HEIGHT: Pixels = px(32.);

/// Height of a foundation card's token preview.
pub const VISUAL_HEIGHT: Pixels = px(40.);

/// Width of the material preview on the home page.
pub const MATERIAL_SAMPLE_WIDTH: Pixels = px(80.);

/// Preferred width for fields, lists and trees.
pub const FIELD_WIDTH: Pixels = px(280.);

/// Minimum dropdown and combobox width, also used for spin buttons.
pub const FIELD_LEAST_WIDTH: Pixels = px(160.);

/// Shared card, slider, progress bar and framed image width.
pub const CARD_WIDTH: Pixels = px(320.);
/// Card preview image height.
pub const PREVIEW_HEIGHT: Pixels = px(160.);

/// Width for three-column grids and wide tag groups.
pub const GRID_WIDTH: Pixels = px(560.);

/// Width for panels, popovers, skeleton cards and navigation panes.
pub const PANEL_WIDTH: Pixels = px(240.);

/// Narrow control width for the font picker and compact slider.
pub const CONTROL_NARROW_WIDTH: Pixels = px(200.);

/// Font style and point size picker widths.
pub const FONT_STYLE_WIDTH: Pixels = px(144.);
pub const FONT_SIZE_WIDTH: Pixels = px(96.);

/// Carousel dimensions and reserved space for overlay thumbnails.
pub const CAROUSEL_WIDTH: Pixels = px(480.);
pub const CAROUSEL_SLIDE_HEIGHT: Pixels = px(272.);
pub const CAROUSEL_THUMBNAIL_SLIDE_HEIGHT: Pixels = px(232.);
pub const CAROUSEL_THUMBNAIL_MARGIN: Pixels = px(72.);
pub const CAROUSEL_CARD_WIDTH: Pixels = px(144.);
pub const CAROUSEL_CARD_HEIGHT: Pixels = px(80.);

/// Image example dimensions: a 16:9 preview inside `CARD_WIDTH`, a fit
/// comparison square, and a shape comparison square.
pub const IMAGE_PREVIEW_HEIGHT: Pixels = px(180.);
pub const IMAGE_FIT_SIZE: Pixels = px(120.);
pub const IMAGE_SHAPE_SIZE: Pixels = px(96.);

/// The height of the navigation example and the ten-thousand-row data grid
/// showcase.
pub const TALL_STAGE_HEIGHT: Pixels = px(360.);

/// Constrain the toolbar so excess items move into the overflow menu.
pub const OVERFLOW_WIDTH: Pixels = px(340.);

/// Skeleton placeholder widths and square tile edge (also used by image
/// swatches in the SwatchPicker example).
pub const SKELETON_SHORT_WIDTH: Pixels = px(100.);
pub const SKELETON_LINE_WIDTH: Pixels = px(180.);
pub const TILE_SIZE: Pixels = px(64.);

/// The height of a vertical slider in an example.
pub const SLIDER_VERTICAL_HEIGHT: Pixels = px(120.);

/// Text example widths.
pub const PROSE_WIDTH: Pixels = px(420.);
pub const TONE_LIST_WIDTH: Pixels = px(260.);
pub const TEXTAREA_WIDTH: Pixels = px(360.);

/// Swatch chip and brand-ramp step dimensions in `specimen::swatch`.
pub const SWATCH_CHIP_WIDTH: Pixels = px(48.);
pub const SWATCH_CHIP_HEIGHT: Pixels = px(32.);
pub const SWATCH_STEP_WIDTH: Pixels = px(64.);
pub const SWATCH_STEP_HEIGHT: Pixels = px(48.);

/// Fixed column lanes in foundation and reference tables.
pub const LABEL_LANE_WIDTH: Pixels = px(64.);
pub const DURATION_LANE_WIDTH: Pixels = px(96.);
pub const RAMP_STEP_LANE_WIDTH: Pixels = px(128.);
pub const HUE_LANE_WIDTH: Pixels = px(160.);
pub const TOKEN_NAME_LANE_WIDTH: Pixels = px(224.);
pub const CASE_NAME_LANE_WIDTH: Pixels = px(256.);
pub const SWATCH_CELL_WIDTH: Pixels = px(384.);

/// Elevation and shape specimen dimensions on the foundation pages.
pub const ELEVATION_CARD_WIDTH: Pixels = px(192.);
pub const ELEVATION_CARD_HEIGHT: Pixels = px(96.);
pub const ELEVATION_SURFACE_PADDING: Pixels = px(48.);
pub const ELEVATION_ROW_GAP: Pixels = px(64.);
pub const SHAPE_SAMPLE_SIZE: Pixels = px(80.);

/// The edge of the slot an icon glyph is centred in on the Icons foundation
/// page (Fluent's largest design size), and the 16px small icon edge.
pub const ICON_GLYPH_SLOT: Pixels = px(48.);
pub const ICON_SMALL_EDGE: Pixels = px(16.);

/// ContextMenu folder card height and FindBar example box sizes.
pub const CONTEXT_FOLDER_HEIGHT: Pixels = px(200.);
pub const FIND_EDITOR_HEIGHT: Pixels = px(180.);
pub const FIND_FLOATING_TOP: Pixels = px(64.);

/// Dimensions for desktop-tier gallery pages and examples.
pub mod desktop {
    use gpui_fluent_ui::{Pixels, Size, px, size};

    /// Isolated viewport for CommandPalette specimens.
    pub const COMMAND_PALETTE_VIEWPORT: Size<Pixels> = size(px(680.), px(440.));

    /// ContextMenu specimen stages.
    pub const CONTEXT_MENU_EDGE_VIEWPORT: Size<Pixels> = size(px(480.), px(320.));
    pub const CONTEXT_MENU_OPEN_ROOM: Size<Pixels> = size(px(400.), px(340.));

    /// DocumentTabs specimen and example strip widths and heights.
    pub const DOCUMENT_TABS_WIDTH: Pixels = px(540.);
    pub const DOCUMENT_TABS_OVERFLOW_WIDTH: Pixels = px(460.);
    pub const DOCUMENT_TABS_DRAG_HEIGHT: Pixels = px(80.);
    pub const DOCUMENT_TABS_TITLE_BAR_WIDTH: Pixels = px(760.);
    /// Pinned at 750px to match the approved DocumentTabs specimen stage width.
    pub const DOCUMENT_TABS_SPECIMEN_STRIP_WIDTH: Pixels = px(750.);
    pub const DOCUMENT_TABS_SPECIMEN_OVERFLOW_WIDTH: Pixels = px(420.);
    pub const DOCUMENT_TABS_MENU_ROOM: Size<Pixels> = size(px(700.), px(280.));

    /// FindBar docked specimen width.
    pub const FIND_BAR_DOCKED_WIDTH: Pixels = px(580.);

    /// MenuBar specimen stages.
    pub const MENU_BAR_ROOM_WIDTH: Pixels = px(560.);
    pub const MENU_BAR_ROOM_HEIGHT: Pixels = px(320.);
    pub const MENU_BAR_COLLAPSED_WIDTH: Pixels = px(480.);
    pub const MENU_BAR_COLLAPSED_HEIGHT: Pixels = px(220.);

    /// SettingsCard specimen widths.
    pub const SETTINGS_CARD_WIDTH: Pixels = px(560.);
    pub const SETTINGS_CARD_NARROW_WIDTH: Pixels = px(320.);

    /// The rooms the specimens of the EmptyState page are centred in.
    pub const EMPTY_STATE_ROOM: Size<Pixels> = size(px(480.), px(280.));
    pub const EMPTY_STATE_NARROW_ROOM: Size<Pixels> = size(px(220.), px(340.));

    /// Minimum pane size and specimen room on the Splitter page.
    pub const SPLITTER_MIN_PANE: Pixels = px(48.);
    pub const SPLITTER_SPECIMEN_ROOM: Size<Pixels> = size(px(320.), px(160.));

    /// StatusBar specimen width and stable-readout item minimum width.
    pub const STATUS_BAR_WIDTH: Pixels = px(560.);
    pub const STATUS_BAR_ITEM_MIN_WIDTH: Pixels = px(96.);
}

/// The showcase width of the ten-thousand-row DataGrid figure.
pub const DATAGRID_MANY_WIDTH: Pixels = px(640.);

/// Minimum content widths passed to `StateGroup::fits` so narrow reference
/// figures share a row cleanly on the page grid.
pub const CALENDAR_FIT_WIDTH: Pixels = px(260.);
pub const CALENDAR_WIDE_FIT_WIDTH: Pixels = px(500.);
pub const TRIGGER_ROW_FIT_WIDTH: Pixels = px(528.);

/// Dimensions for the pages restyled from upstream GPUI Kit components
/// (Charts, Dock, Code editor, Virtual list).
pub mod upstream {
    use gpui_fluent_ui::{Pixels, px};

    /// Height of a Cartesian, radar or Sankey chart plot box.
    pub const CHART_HEIGHT: Pixels = px(224.);
    /// Side length of the square donut chart box.
    pub const DONUT_SIZE: Pixels = px(224.);
    /// Dimensions of an inline sparkline inside a KPI row.
    pub const SPARKLINE_WIDTH: Pixels = px(144.);
    pub const SPARKLINE_HEIGHT: Pixels = px(36.);
    /// Dimensions of each semicircular gauge chart (segmented adds 6 base units
    /// for the zone legend row so both arcs share a baseline).
    pub const GAUGE_WIDTH: Pixels = px(208.);
    pub const GAUGE_HEIGHT: Pixels = px(136.);
    pub const GAUGE_SEGMENTED_HEIGHT: Pixels = px(160.);

    /// Initial geometry of the Dock workspace.
    pub const DETAILS_SPLIT_WIDTH: Pixels = px(240.);
    pub const LEFT_DOCK_WIDTH: Pixels = px(200.);
    pub const BOTTOM_DOCK_HEIGHT: Pixels = px(140.);
    pub const WORKSPACE_HEIGHT: Pixels = px(480.);

    /// Dimensions of the Code editor boxes (40rem, 22rem, 9rem at 16px base).
    pub const EDITOR_WIDTH: Pixels = px(640.);
    pub const SOURCE_EDITOR_HEIGHT: Pixels = px(352.);
    pub const PLAIN_EDITOR_HEIGHT: Pixels = px(144.);

    /// Dimensions of the Virtual list items and viewport boxes.
    pub const LIST_ROW_HEIGHT: Pixels = px(36.);
    pub const LIST_COLUMN_WIDTH: Pixels = px(96.);
    pub const LIST_BOX_WIDTH: Pixels = px(384.);
    pub const LIST_BOX_HEIGHT: Pixels = px(320.);
    pub const HORIZONTAL_LIST_WIDTH: Pixels = px(448.);
    pub const HORIZONTAL_LIST_HEIGHT: Pixels = px(80.);
}

#[cfg(test)]
mod tests {
    use gpui_fluent_ui::component::layout::BASE_UNIT;

    use super::*;

    #[test]
    fn every_size_is_a_whole_number_of_base_units() {
        for (name, length) in [
            ("default window width", DEFAULT_WINDOW_SIZE.width),
            ("default window height", DEFAULT_WINDOW_SIZE.height),
            ("min window width", MIN_WINDOW_SIZE.width),
            ("min window height", MIN_WINDOW_SIZE.height),
            ("case window width", CASE_WINDOW_INITIAL_SIZE.width),
            ("case window height", CASE_WINDOW_INITIAL_SIZE.height),
            ("search", SEARCH_WIDTH),
            ("search least", SEARCH_LEAST_WIDTH),
            ("stage", STAGE_LEAST_HEIGHT),
            ("sticker", STICKER_HEIGHT),
            ("tall sticker", STICKER_TALL_HEIGHT),
            ("sticker column", STICKER_COLUMN_WIDTH),
            ("sticker splitter start", STICKER_SPLITTER_START),
            ("footer", FOOTER_HEIGHT),
            ("visual", VISUAL_HEIGHT),
            ("material sample", MATERIAL_SAMPLE_WIDTH),
            ("field", FIELD_WIDTH),
            ("field least", FIELD_LEAST_WIDTH),
            ("card", CARD_WIDTH),
            ("preview", PREVIEW_HEIGHT),
            ("grid", GRID_WIDTH),
            ("panel", PANEL_WIDTH),
            ("control narrow", CONTROL_NARROW_WIDTH),
            ("font style", FONT_STYLE_WIDTH),
            ("font size", FONT_SIZE_WIDTH),
            ("carousel width", CAROUSEL_WIDTH),
            ("carousel slide height", CAROUSEL_SLIDE_HEIGHT),
            (
                "carousel thumbnail slide height",
                CAROUSEL_THUMBNAIL_SLIDE_HEIGHT,
            ),
            ("carousel thumbnail margin", CAROUSEL_THUMBNAIL_MARGIN),
            ("carousel card width", CAROUSEL_CARD_WIDTH),
            ("carousel card height", CAROUSEL_CARD_HEIGHT),
            ("image preview height", IMAGE_PREVIEW_HEIGHT),
            ("image fit size", IMAGE_FIT_SIZE),
            ("image shape size", IMAGE_SHAPE_SIZE),
            ("tall stage height", TALL_STAGE_HEIGHT),
            ("overflow width", OVERFLOW_WIDTH),
            ("skeleton short width", SKELETON_SHORT_WIDTH),
            ("skeleton line width", SKELETON_LINE_WIDTH),
            ("tile size", TILE_SIZE),
            ("slider vertical height", SLIDER_VERTICAL_HEIGHT),
            ("prose width", PROSE_WIDTH),
            ("tone list width", TONE_LIST_WIDTH),
            ("textarea width", TEXTAREA_WIDTH),
            ("swatch chip width", SWATCH_CHIP_WIDTH),
            ("swatch chip height", SWATCH_CHIP_HEIGHT),
            ("swatch step width", SWATCH_STEP_WIDTH),
            ("swatch step height", SWATCH_STEP_HEIGHT),
            ("label lane", LABEL_LANE_WIDTH),
            ("duration lane", DURATION_LANE_WIDTH),
            ("ramp step lane", RAMP_STEP_LANE_WIDTH),
            ("hue lane", HUE_LANE_WIDTH),
            ("token name lane", TOKEN_NAME_LANE_WIDTH),
            ("case name lane", CASE_NAME_LANE_WIDTH),
            ("swatch cell", SWATCH_CELL_WIDTH),
            ("elevation card width", ELEVATION_CARD_WIDTH),
            ("elevation card height", ELEVATION_CARD_HEIGHT),
            ("elevation surface padding", ELEVATION_SURFACE_PADDING),
            ("elevation row gap", ELEVATION_ROW_GAP),
            ("shape sample size", SHAPE_SAMPLE_SIZE),
            ("icon glyph slot", ICON_GLYPH_SLOT),
            ("icon small edge", ICON_SMALL_EDGE),
            ("context folder height", CONTEXT_FOLDER_HEIGHT),
            ("find editor height", FIND_EDITOR_HEIGHT),
            ("find floating top", FIND_FLOATING_TOP),
            (
                "command palette viewport width",
                desktop::COMMAND_PALETTE_VIEWPORT.width,
            ),
            (
                "command palette viewport height",
                desktop::COMMAND_PALETTE_VIEWPORT.height,
            ),
            (
                "context menu edge viewport width",
                desktop::CONTEXT_MENU_EDGE_VIEWPORT.width,
            ),
            (
                "context menu edge viewport height",
                desktop::CONTEXT_MENU_EDGE_VIEWPORT.height,
            ),
            (
                "context menu open room width",
                desktop::CONTEXT_MENU_OPEN_ROOM.width,
            ),
            (
                "context menu open room height",
                desktop::CONTEXT_MENU_OPEN_ROOM.height,
            ),
            ("document tabs width", desktop::DOCUMENT_TABS_WIDTH),
            (
                "document tabs overflow width",
                desktop::DOCUMENT_TABS_OVERFLOW_WIDTH,
            ),
            (
                "document tabs drag height",
                desktop::DOCUMENT_TABS_DRAG_HEIGHT,
            ),
            (
                "document tabs title bar width",
                desktop::DOCUMENT_TABS_TITLE_BAR_WIDTH,
            ),
            (
                "document tabs specimen overflow width",
                desktop::DOCUMENT_TABS_SPECIMEN_OVERFLOW_WIDTH,
            ),
            (
                "document tabs menu room width",
                desktop::DOCUMENT_TABS_MENU_ROOM.width,
            ),
            (
                "document tabs menu room height",
                desktop::DOCUMENT_TABS_MENU_ROOM.height,
            ),
            ("find bar docked width", desktop::FIND_BAR_DOCKED_WIDTH),
            ("menu bar room width", desktop::MENU_BAR_ROOM_WIDTH),
            ("menu bar room height", desktop::MENU_BAR_ROOM_HEIGHT),
            (
                "menu bar collapsed width",
                desktop::MENU_BAR_COLLAPSED_WIDTH,
            ),
            (
                "menu bar collapsed height",
                desktop::MENU_BAR_COLLAPSED_HEIGHT,
            ),
            ("settings card width", desktop::SETTINGS_CARD_WIDTH),
            (
                "settings card narrow width",
                desktop::SETTINGS_CARD_NARROW_WIDTH,
            ),
            ("empty state room width", desktop::EMPTY_STATE_ROOM.width),
            ("empty state room height", desktop::EMPTY_STATE_ROOM.height),
            (
                "empty state narrow room width",
                desktop::EMPTY_STATE_NARROW_ROOM.width,
            ),
            (
                "empty state narrow room height",
                desktop::EMPTY_STATE_NARROW_ROOM.height,
            ),
            ("splitter min pane", desktop::SPLITTER_MIN_PANE),
            (
                "splitter specimen room width",
                desktop::SPLITTER_SPECIMEN_ROOM.width,
            ),
            (
                "splitter specimen room height",
                desktop::SPLITTER_SPECIMEN_ROOM.height,
            ),
            ("status bar width", desktop::STATUS_BAR_WIDTH),
            (
                "status bar item min width",
                desktop::STATUS_BAR_ITEM_MIN_WIDTH,
            ),
            ("datagrid many width", DATAGRID_MANY_WIDTH),
            ("calendar fit", CALENDAR_FIT_WIDTH),
            ("calendar wide fit", CALENDAR_WIDE_FIT_WIDTH),
            ("trigger row fit", TRIGGER_ROW_FIT_WIDTH),
            ("chart height", upstream::CHART_HEIGHT),
            ("donut size", upstream::DONUT_SIZE),
            ("sparkline width", upstream::SPARKLINE_WIDTH),
            ("sparkline height", upstream::SPARKLINE_HEIGHT),
            ("gauge width", upstream::GAUGE_WIDTH),
            ("gauge height", upstream::GAUGE_HEIGHT),
            ("gauge segmented height", upstream::GAUGE_SEGMENTED_HEIGHT),
            ("details split width", upstream::DETAILS_SPLIT_WIDTH),
            ("left dock width", upstream::LEFT_DOCK_WIDTH),
            ("bottom dock height", upstream::BOTTOM_DOCK_HEIGHT),
            ("workspace height", upstream::WORKSPACE_HEIGHT),
            ("editor width", upstream::EDITOR_WIDTH),
            ("source editor height", upstream::SOURCE_EDITOR_HEIGHT),
            ("plain editor height", upstream::PLAIN_EDITOR_HEIGHT),
            ("list row height", upstream::LIST_ROW_HEIGHT),
            ("list column width", upstream::LIST_COLUMN_WIDTH),
            ("list box width", upstream::LIST_BOX_WIDTH),
            ("list box height", upstream::LIST_BOX_HEIGHT),
            ("horizontal list width", upstream::HORIZONTAL_LIST_WIDTH),
            ("horizontal list height", upstream::HORIZONTAL_LIST_HEIGHT),
        ] {
            assert_eq!(f32::from(length) % f32::from(BASE_UNIT), 0., "{name}");
        }
    }
}
