//! Content layout primitives for tab bodies.
//!
//! Three building blocks, all immediate-mode and all derived from the active [`StyleConfig`]:
//!
//! - [`SplitPanel`] / [`PaneArrangement`] — divide a tab into two resizable panes (side by side or
//!   stacked). Panes are plain child [`Ui`]s, so splits nest freely.
//! - [`GridLayout`] — responsive columns that reflow with the available width.
//! - [`Carousel`] — one paged row with arrows, page dots, drag-to-swipe and horizontal wheel.
//!
//! [`content_layout`] renders the same item list as a stack, grid or carousel from one
//! [`ContentLayout`] value, and [`layout_switcher`] is the matching control for letting the user
//! choose.
//!
//! ```ignore
//! dank.panes(ui, "inventory", PaneArrangement::SideBySide, |ui, pane| match pane {
//!     SplitPane::First => dank.content_layout(ui, "items", mode, opts, items.len(), |ui, i| item_card(ui, &items[i])),
//!     SplitPane::Second => inspector(ui, selected),
//! });
//! ```

use crate::icons::{Icon, paint_rotated_chevron};
use crate::theme::{Palette, StyleConfig, data_font, mix, tokens, with_alpha};
use crate::widgets::{Segment, segmented_control};
use egui::{
    Align, Align2, CursorIcon, Id, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    Vec2,
};

/// Height used for a split that is placed somewhere with unbounded height (e.g. directly inside a
/// vertical `ScrollArea`) and was not given an explicit [`SplitPanel::height`].
const FALLBACK_SPLIT_HEIGHT: f32 = 320.0;
/// Width assumed when a layout is placed somewhere with unbounded width.
const FALLBACK_WIDTH: f32 = 480.0;

#[inline]
fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

// =========================================================================
// Pure layout math (unit-tested below)
// =========================================================================

/// Returns `(columns, cell_width)` for a row `available` px wide where every cell wants at least
/// `min_cell_width` px and cells are separated by `gap` px. Always yields at least one column and
/// the cells always fill the row exactly.
pub fn grid_columns(
    available: f32,
    min_cell_width: f32,
    gap: f32,
    max_columns: usize,
) -> (usize, f32) {
    let available = available.max(1.0);
    let min_cell_width = min_cell_width.max(1.0);
    let gap = gap.max(0.0);
    let fit = ((available + gap) / (min_cell_width + gap))
        .floor()
        .max(1.0) as usize;
    let columns = fit.clamp(1, max_columns.max(1));
    let cell_width = ((available - gap * (columns as f32 - 1.0)) / columns as f32).max(1.0);
    (columns, cell_width)
}

/// Size in px of the first pane of a split spanning `total` px, honouring both panes' minimum
/// sizes. When the two minimums do not fit, the first pane wins.
pub fn split_extent(total: f32, fraction: f32, min_first: f32, min_second: f32) -> f32 {
    let total = total.max(0.0);
    let low = min_first.max(0.0).min(total);
    let high = (total - min_second.max(0.0)).max(low);
    (total * fraction.clamp(0.0, 1.0)).clamp(low, high)
}

/// Number of pages a carousel needs to reach every item when `per_view` items are visible.
pub fn carousel_pages(count: usize, per_view: usize) -> usize {
    let per_view = per_view.max(1);
    let max_first = count.saturating_sub(per_view);
    max_first.div_ceil(per_view) + 1
}

// =========================================================================
// Split panels
// =========================================================================

/// Direction a [`SplitPanel`] divides its rect in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitAxis {
    /// Panes sit side by side (`first | second`); the divider is dragged left / right.
    Horizontal,
    /// Panes are stacked (`first` above `second`); the divider is dragged up / down.
    Vertical,
}

/// Which pane a [`SplitPanel`] callback is being asked to fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitPane {
    /// Left pane (horizontal split) or top pane (vertical split).
    First,
    /// Right pane (horizontal split) or bottom pane (vertical split).
    Second,
}

/// Geometry reported by [`SplitPanel::show`].
#[derive(Debug, Clone, Copy)]
pub struct SplitOutput {
    /// Whole area covered by the split (both panes + divider).
    pub rect: Rect,
    pub first_rect: Rect,
    pub second_rect: Rect,
    /// Share of the split given to the first pane (`0.0..=1.0`), after min-size clamping.
    pub fraction: f32,
    /// `true` while the user is dragging the divider.
    pub dragging: bool,
}

/// Two panes separated by a draggable divider.
///
/// Fills the available rect of the `Ui` it is shown in. Inside a vertical `ScrollArea` the
/// available height is unbounded, so either show the split outside the scroll area (and scroll
/// inside each pane instead) or give it an explicit [`height`](Self::height).
///
/// Double-click the divider to restore the default fraction.
#[derive(Debug, Clone, Copy)]
pub struct SplitPanel {
    id_salt: Id,
    axis: SplitAxis,
    default_fraction: f32,
    min_first: f32,
    min_second: f32,
    gap: f32,
    resizable: bool,
    framed: bool,
    height: Option<f32>,
}

impl SplitPanel {
    pub fn new(id_salt: impl std::hash::Hash, axis: SplitAxis) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            axis,
            default_fraction: 0.5,
            min_first: 120.0,
            min_second: 120.0,
            gap: 10.0,
            resizable: true,
            framed: false,
            height: None,
        }
    }

    /// Side-by-side panes (`first | second`).
    pub fn horizontal(id_salt: impl std::hash::Hash) -> Self {
        Self::new(id_salt, SplitAxis::Horizontal)
    }

    /// Stacked panes (`first` above `second`).
    pub fn vertical(id_salt: impl std::hash::Hash) -> Self {
        Self::new(id_salt, SplitAxis::Vertical)
    }

    /// Initial share of the first pane (`0.0..=1.0`). The user's dragged value is remembered for
    /// the session and takes precedence.
    pub fn fraction(mut self, fraction: f32) -> Self {
        self.default_fraction = fraction.clamp(0.0, 1.0);
        self
    }

    /// Minimum size in px of the first / second pane along the split axis.
    pub fn min_sizes(mut self, first: f32, second: f32) -> Self {
        self.min_first = first.max(0.0);
        self.min_second = second.max(0.0);
        self
    }

    /// Space between the panes (also the divider's grab width). Default `10.0`.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(1.0);
        self
    }

    /// Set to `false` for a fixed split without a draggable divider.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Paints a recessed card behind each pane and pads its contents.
    pub fn framed(mut self, framed: bool) -> Self {
        self.framed = framed;
        self
    }

    /// Fixed height. Required when the surrounding `Ui` has unbounded height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(1.0));
        self
    }

    /// Lays out both panes. `add_pane` is called once per visible pane; taking a single `FnMut`
    /// (instead of two closures) lets both panes borrow the same application state.
    pub fn show(
        self,
        ui: &mut Ui,
        palette: Palette,
        style: &StyleConfig,
        mut add_pane: impl FnMut(&mut Ui, SplitPane),
    ) -> SplitOutput {
        let id = ui.make_persistent_id(("dank_split", self.id_salt));
        let available = ui.available_rect_before_wrap();
        let width = finite_or(available.width(), FALLBACK_WIDTH).max(1.0);
        let height = match self.height {
            Some(h) => h,
            None => finite_or(available.height(), FALLBACK_SPLIT_HEIGHT),
        }
        .max(1.0);
        let rect = Rect::from_min_size(available.min, Vec2::new(width, height));

        let gap = self.gap.max(1.0);
        let axis_len = match self.axis {
            SplitAxis::Horizontal => rect.width(),
            SplitAxis::Vertical => rect.height(),
        };
        let total = (axis_len - gap).max(0.0);

        let stored = ui.ctx().data(|d| d.get_temp::<f32>(id));
        let mut fraction = stored.unwrap_or(self.default_fraction).clamp(0.0, 1.0);
        let first_extent = split_extent(total, fraction, self.min_first, self.min_second);

        let (first_rect, handle_rect, second_rect) = match self.axis {
            SplitAxis::Horizontal => {
                let x0 = rect.left() + first_extent;
                let x1 = x0 + gap;
                (
                    Rect::from_min_max(rect.min, Pos2::new(x0, rect.bottom())),
                    Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, rect.bottom())),
                    Rect::from_min_max(Pos2::new(x1, rect.top()), rect.max),
                )
            }
            SplitAxis::Vertical => {
                let y0 = rect.top() + first_extent;
                let y1 = y0 + gap;
                (
                    Rect::from_min_max(rect.min, Pos2::new(rect.right(), y0)),
                    Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1)),
                    Rect::from_min_max(Pos2::new(rect.left(), y1), rect.max),
                )
            }
        };

        // Panes go first so the divider registered afterwards wins the hit-test where they meet.
        let outer_clip = ui.clip_rect();
        for (pane, pane_rect) in [
            (SplitPane::First, first_rect),
            (SplitPane::Second, second_rect),
        ] {
            if pane_rect.width() < 2.0 || pane_rect.height() < 2.0 {
                continue;
            }
            let content_rect = if self.framed {
                let cr = style.rounding.card_cr();
                ui.painter()
                    .rect_filled(pane_rect, cr, with_alpha(palette.bg, 0.72));
                ui.painter().rect_stroke(
                    pane_rect,
                    cr,
                    Stroke::new(1.0_f32, palette.line),
                    StrokeKind::Inside,
                );
                pane_rect.shrink2(Vec2::new(10.0, 8.0))
            } else {
                pane_rect
            };
            if content_rect.width() < 1.0 || content_rect.height() < 1.0 {
                continue;
            }
            let mut pane_ui = ui.new_child(
                UiBuilder::new()
                    .id_salt(("dank_split_pane", self.id_salt, pane))
                    .max_rect(content_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            pane_ui.set_clip_rect(pane_rect.intersect(outer_clip));
            add_pane(&mut pane_ui, pane);
        }

        let mut dragging = false;
        let mut hover_t = 0.0_f32;
        if self.resizable {
            let (grab, cursor) = match self.axis {
                SplitAxis::Horizontal => (Vec2::new(2.0, 0.0), CursorIcon::ResizeHorizontal),
                SplitAxis::Vertical => (Vec2::new(0.0, 2.0), CursorIcon::ResizeVertical),
            };
            let resp = ui
                .interact(
                    handle_rect.expand2(grab),
                    id.with("handle"),
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(cursor);
            dragging = resp.dragged();

            let mut next = None;
            if resp.double_clicked() {
                next = Some(self.default_fraction);
            } else if dragging && total > 0.0 {
                if let Some(pointer) = resp.interact_pointer_pos() {
                    let along = match self.axis {
                        SplitAxis::Horizontal => pointer.x - rect.left(),
                        SplitAxis::Vertical => pointer.y - rect.top(),
                    } - gap * 0.5;
                    let extent =
                        split_extent(total, along / total, self.min_first, self.min_second);
                    next = Some(extent / total);
                }
            }
            if let Some(value) = next {
                if (value - fraction).abs() > f32::EPSILON || stored.is_none() {
                    fraction = value;
                    ui.ctx().data_mut(|d| d.insert_temp(id, fraction));
                    ui.ctx().request_repaint();
                }
            }

            hover_t = ui
                .ctx()
                .animate_bool_responsive(id.with("handle_hover"), resp.hovered() || dragging);
        }

        if ui.is_rect_visible(handle_rect) && (self.resizable || !self.framed) {
            let line_col = mix(palette.line, palette.kush, hover_t);
            let c = handle_rect.center();
            let inset = 4.0;
            let (a, b, grip) = match self.axis {
                SplitAxis::Horizontal => (
                    Pos2::new(c.x, rect.top() + inset),
                    Pos2::new(c.x, rect.bottom() - inset),
                    Vec2::new(3.0, 26.0),
                ),
                SplitAxis::Vertical => (
                    Pos2::new(rect.left() + inset, c.y),
                    Pos2::new(rect.right() - inset, c.y),
                    Vec2::new(26.0, 3.0),
                ),
            };
            if !self.framed {
                ui.painter().line_segment(
                    [a, b],
                    Stroke::new(1.0_f32, with_alpha(line_col, 0.55 + 0.45 * hover_t)),
                );
            }
            if self.resizable {
                // Centre grip: the affordance that the divider can be dragged.
                let grip_rect = Rect::from_center_size(c, grip + Vec2::splat(hover_t));
                ui.painter().rect_filled(
                    grip_rect,
                    style.rounding.control_cr(3.0),
                    mix(palette.scroll_thumb(), palette.kush, hover_t),
                );
            }
        }

        ui.allocate_rect(rect, Sense::hover());

        SplitOutput {
            rect,
            first_rect,
            second_rect,
            fraction: if total > 0.0 {
                first_extent / total
            } else {
                fraction
            },
            dragging,
        }
    }
}

/// How a tab arranges its panes. Lets a tab switch between a single column and a split at runtime
/// without restructuring its code: with [`PaneArrangement::Single`] only [`SplitPane::First`] is
/// requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PaneArrangement {
    /// One pane using the whole area.
    #[default]
    Single,
    /// Two panes side by side (master | detail).
    SideBySide,
    /// Two panes stacked (content above, detail below).
    Stacked,
}

impl PaneArrangement {
    pub const ALL: [PaneArrangement; 3] = [
        PaneArrangement::Single,
        PaneArrangement::SideBySide,
        PaneArrangement::Stacked,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            PaneArrangement::Single => "Single",
            PaneArrangement::SideBySide => "Side by Side",
            PaneArrangement::Stacked => "Stacked",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            PaneArrangement::Single => "single",
            PaneArrangement::SideBySide => "side_by_side",
            PaneArrangement::Stacked => "stacked",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "side_by_side" => PaneArrangement::SideBySide,
            "stacked" => PaneArrangement::Stacked,
            _ => PaneArrangement::Single,
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            PaneArrangement::Single => Icon::Square,
            PaneArrangement::SideBySide => Icon::Columns,
            PaneArrangement::Stacked => Icon::Rows,
        }
    }

    /// Default split used for this arrangement (`None` for [`PaneArrangement::Single`]).
    pub fn split(self, id_salt: impl std::hash::Hash) -> Option<SplitPanel> {
        match self {
            PaneArrangement::Single => None,
            PaneArrangement::SideBySide => Some(
                SplitPanel::horizontal(id_salt)
                    .fraction(0.60)
                    .min_sizes(200.0, 170.0),
            ),
            PaneArrangement::Stacked => Some(
                SplitPanel::vertical(id_salt)
                    .fraction(0.60)
                    .min_sizes(120.0, 96.0),
            ),
        }
    }

    /// Shows the panes for this arrangement inside the remaining area of `ui`.
    pub fn show(
        self,
        ui: &mut Ui,
        palette: Palette,
        style: &StyleConfig,
        id_salt: impl std::hash::Hash,
        mut add_pane: impl FnMut(&mut Ui, SplitPane),
    ) {
        match self.split(id_salt) {
            Some(split) => {
                split.show(ui, palette, style, add_pane);
            }
            None => add_pane(ui, SplitPane::First),
        }
    }
}

/// Segmented control for choosing a [`PaneArrangement`]. Returns `true` when it changed.
pub fn pane_switcher(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    arrangement: &mut PaneArrangement,
) -> bool {
    let segments = PaneArrangement::ALL.map(|a| Segment {
        value: a,
        label: a.label(),
        icon: Some(a.icon()),
    });
    segmented_control(
        ui,
        palette,
        style,
        "dank_pane_switcher",
        arrangement,
        &segments,
    )
}

// =========================================================================
// Responsive grid
// =========================================================================

/// Result of [`GridLayout::show`].
#[derive(Debug, Clone, Copy, Default)]
pub struct GridOutput {
    pub columns: usize,
    pub rows: usize,
    pub cell_width: f32,
}

/// Responsive grid: as many equal-width columns as fit `min_cell_width`, reflowing as the
/// available width changes. Each row is as tall as its tallest cell.
#[derive(Debug, Clone, Copy)]
pub struct GridLayout {
    id_salt: Id,
    min_cell_width: f32,
    max_columns: usize,
    gap: Vec2,
}

impl GridLayout {
    pub fn new(min_cell_width: f32) -> Self {
        Self {
            id_salt: Id::new("dank_grid"),
            min_cell_width: min_cell_width.max(1.0),
            max_columns: usize::MAX,
            gap: Vec2::splat(tokens::CARD_GAP),
        }
    }

    /// Distinguishes this grid from other grids shown in the same parent `Ui`.
    pub fn id_salt(mut self, id_salt: impl std::hash::Hash) -> Self {
        self.id_salt = Id::new(id_salt);
        self
    }

    /// Upper bound on the number of columns (default: unlimited).
    pub fn max_columns(mut self, max_columns: usize) -> Self {
        self.max_columns = max_columns.max(1);
        self
    }

    /// Horizontal / vertical spacing between cells.
    pub fn gap(mut self, x: f32, y: f32) -> Self {
        self.gap = Vec2::new(x.max(0.0), y.max(0.0));
        self
    }

    /// Calls `add_cell(ui, index)` for every `index in 0..count`. The cell `ui` is exactly one
    /// column wide, so widgets that fill `ui.available_width()` size themselves to the cell.
    pub fn show(
        self,
        ui: &mut Ui,
        count: usize,
        mut add_cell: impl FnMut(&mut Ui, usize),
    ) -> GridOutput {
        let available = ui.available_rect_before_wrap();
        let width = finite_or(available.width(), FALLBACK_WIDTH).max(1.0);
        let (columns, cell_width) =
            grid_columns(width, self.min_cell_width, self.gap.x, self.max_columns);

        let left = available.left();
        let mut y = available.top();
        let mut index = 0usize;
        let mut rows = 0usize;

        while index < count {
            let row_end = (index + columns).min(count);
            let mut row_height = 0.0_f32;
            for (column, cell_index) in (index..row_end).enumerate() {
                let x = left + column as f32 * (cell_width + self.gap.x);
                let cell_rect = Rect::from_min_max(
                    Pos2::new(x, y),
                    Pos2::new(x + cell_width, available.bottom().max(y + 1.0)),
                );
                let mut cell_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("dank_grid_cell", self.id_salt, cell_index))
                        .max_rect(cell_rect)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                add_cell(&mut cell_ui, cell_index);
                row_height = row_height.max(cell_ui.min_rect().height());
            }
            y += row_height;
            rows += 1;
            index = row_end;
            if index < count {
                y += self.gap.y;
            }
        }

        ui.allocate_rect(
            Rect::from_min_max(available.min, Pos2::new(left + width, y)),
            Sense::hover(),
        );

        GridOutput {
            columns,
            rows,
            cell_width,
        }
    }
}

// =========================================================================
// Carousel
// =========================================================================

/// Result of [`Carousel::show`].
#[derive(Debug, Clone, Copy, Default)]
pub struct CarouselOutput {
    /// Index of the left-most item the carousel is settled on (or heading to).
    pub first_visible: usize,
    /// Number of items that fit side by side.
    pub per_view: usize,
    pub pages: usize,
    pub page: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct CarouselState {
    /// Item index the carousel is settled on / animating towards.
    first: usize,
    /// Current scroll position in item units (animated, follows the pointer while dragging).
    pos: f32,
    dragged: bool,
    wheel_accum: f32,
    /// Row height measured last frame (used for the drag surface, which is registered before the items).
    last_height: f32,
}

/// One horizontally paged row of equally sized items.
///
/// Navigation: arrow buttons (shown on hover), page dots, drag-to-swipe on empty space, and
/// horizontal wheel / Shift+wheel. Only the items currently in view are built each frame, so the
/// cost is independent of `count`.
#[derive(Debug, Clone, Copy)]
pub struct Carousel {
    id_salt: Id,
    item_width: f32,
    gap: f32,
    show_arrows: bool,
    show_dots: bool,
}

impl Carousel {
    pub fn new(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            item_width: 280.0,
            gap: tokens::CARD_GAP,
            show_arrows: true,
            show_dots: true,
        }
    }

    /// Preferred item width. As many items as fit are shown, stretched to fill the row exactly.
    pub fn item_width(mut self, item_width: f32) -> Self {
        self.item_width = item_width.max(1.0);
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }

    pub fn show_arrows(mut self, show: bool) -> Self {
        self.show_arrows = show;
        self
    }

    pub fn show_dots(mut self, show: bool) -> Self {
        self.show_dots = show;
        self
    }

    /// Calls `add_item(ui, index)` for every item currently in view.
    pub fn show(
        self,
        ui: &mut Ui,
        palette: Palette,
        style: &StyleConfig,
        count: usize,
        mut add_item: impl FnMut(&mut Ui, usize),
    ) -> CarouselOutput {
        let id = ui.make_persistent_id(("dank_carousel", self.id_salt));
        let available = ui.available_rect_before_wrap();
        let width = finite_or(available.width(), FALLBACK_WIDTH).max(1.0);
        let (per_view, item_width) = grid_columns(width, self.item_width, self.gap, usize::MAX);
        let step = item_width + self.gap;
        let max_first = count.saturating_sub(per_view);
        let pages = carousel_pages(count, per_view);

        let mut state = ui
            .ctx()
            .data(|d| d.get_temp::<CarouselState>(id))
            .unwrap_or_default();
        state.first = state.first.min(max_first);

        let left = available.left();
        let top = available.top();
        let drag_rect =
            Rect::from_min_size(available.min, Vec2::new(width, state.last_height.max(1.0)));

        // 1. Drag surface, registered before the items so their own widgets stay on top of it.
        //    Only present when there is somewhere to scroll to, so a single-page row never
        //    swallows drags meant for whatever it sits in.
        let drag_dx = if max_first > 0 {
            let drag = ui.interact(drag_rect, id.with("drag"), Sense::drag());
            drag.dragged().then(|| drag.drag_delta().x)
        } else {
            None
        };
        let dragging = drag_dx.is_some();
        if let Some(dx) = drag_dx {
            state.pos = (state.pos - dx / step).clamp(-0.3, max_first as f32 + 0.3);
            state.dragged = true;
        } else {
            if state.dragged {
                state.first = state.pos.round().clamp(0.0, max_first as f32) as usize;
                state.dragged = false;
            }

            // Horizontal wheel / trackpad swipe / Shift+wheel while hovering the row.
            if max_first > 0 && ui.rect_contains_pointer(drag_rect) {
                let dx = ui.input(|i| i.smooth_scroll_delta.x);
                if dx != 0.0 {
                    state.wheel_accum += dx;
                    if state.wheel_accum <= -36.0 {
                        state.first = (state.first + 1).min(max_first);
                        state.wheel_accum = 0.0;
                    } else if state.wheel_accum >= 36.0 {
                        state.first = state.first.saturating_sub(1);
                        state.wheel_accum = 0.0;
                    }
                }
            } else {
                state.wheel_accum = 0.0;
            }
        }

        // 2. Items: only those intersecting the row are built.
        let mut clip = ui.clip_rect();
        clip.min.x = clip.min.x.max(left);
        clip.max.x = clip.max.x.min(left + width);

        let first_built = state.pos.floor().max(0.0) as usize;
        let last_built = ((state.pos + per_view as f32).ceil().max(0.0) as usize).min(count);
        let mut row_height = 0.0_f32;
        // The number of items built varies while the row is scrolling. Building them from one
        // container child keeps that from shifting the auto-ids of whatever follows the carousel
        // in the caller's `Ui` (the caller sees exactly one child per frame).
        let mut row_ui = ui.new_child(
            UiBuilder::new()
                .id_salt(("dank_carousel_row", self.id_salt))
                .max_rect(Rect::from_min_max(
                    available.min,
                    Pos2::new(left + width, available.bottom().max(top + 1.0)),
                ))
                .layout(Layout::top_down(Align::LEFT)),
        );
        for index in first_built..last_built {
            let x = left + (index as f32 - state.pos) * step;
            let item_rect = Rect::from_min_max(
                Pos2::new(x, top),
                Pos2::new(x + item_width, available.bottom().max(top + 1.0)),
            );
            let mut item_ui = row_ui.new_child(
                UiBuilder::new()
                    .id_salt(("dank_carousel_item", self.id_salt, index))
                    .max_rect(item_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            item_ui.set_clip_rect(clip);
            add_item(&mut item_ui, index);
            row_height = row_height.max(item_ui.min_rect().height());
        }
        state.last_height = row_height;
        let row_rect = Rect::from_min_size(available.min, Vec2::new(width, row_height));
        let mut bottom = top + row_height;

        // 3. Arrow buttons, overlaid on the row edges (registered after the items: on top).
        if self.show_arrows && max_first > 0 && row_height > 0.0 {
            let reveal_t = ui.ctx().animate_bool_responsive(
                id.with("arrows"),
                ui.rect_contains_pointer(row_rect) || dragging,
            );
            let size = 26.0;
            for (forward, enabled) in [(false, state.first > 0), (true, state.first < max_first)] {
                if !enabled {
                    continue;
                }
                let cx = if forward {
                    row_rect.right() - size * 0.5 - 6.0
                } else {
                    row_rect.left() + size * 0.5 + 6.0
                };
                let button =
                    Rect::from_center_size(Pos2::new(cx, row_rect.center().y), Vec2::splat(size));
                let resp = ui
                    .interact(button, id.with(("arrow", forward)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.clicked() {
                    state.first = if forward {
                        (state.first + per_view).min(max_first)
                    } else {
                        state.first.saturating_sub(per_view)
                    };
                }
                let hover_t = ui
                    .ctx()
                    .animate_bool_responsive(resp.id.with("hover"), resp.hovered());
                let alpha = 0.40 + 0.60 * reveal_t.max(hover_t);
                let cr = style.rounding.control_cr(size);
                ui.painter()
                    .rect_filled(button, cr, with_alpha(palette.panel_2, 0.94 * alpha));
                ui.painter().rect_stroke(
                    button,
                    cr,
                    Stroke::new(
                        1.0_f32,
                        with_alpha(mix(palette.line, palette.kush, hover_t), alpha),
                    ),
                    StrokeKind::Inside,
                );
                paint_rotated_chevron(
                    ui.painter(),
                    button.center(),
                    5.0,
                    if forward { 0.0 } else { std::f32::consts::PI },
                    Stroke::new(
                        1.7_f32,
                        with_alpha(mix(palette.frost, palette.kush, hover_t), alpha),
                    ),
                );
            }
        }

        // 4. Page indicator.
        let page = state.first.div_ceil(per_view).min(pages.saturating_sub(1));
        if self.show_dots && pages > 1 {
            bottom += 7.0;
            let dots_height = 10.0;
            let cy = bottom + dots_height * 0.5;
            if pages <= 14 {
                let dot_step = 16.0;
                let start_x = row_rect.center().x - (pages as f32 - 1.0) * dot_step * 0.5;
                for dot in 0..pages {
                    let center = Pos2::new(start_x + dot as f32 * dot_step, cy);
                    let resp = ui
                        .interact(
                            Rect::from_center_size(center, Vec2::new(dot_step, dots_height + 4.0)),
                            id.with(("dot", dot)),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if resp.clicked() {
                        state.first = (dot * per_view).min(max_first);
                    }
                    let active_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("active"), dot == page);
                    let hover_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("hover"), resp.hovered());
                    let dot_size = Vec2::new(5.0 + 7.0 * active_t, 5.0);
                    let color = mix(
                        mix(palette.scroll_thumb(), palette.soft, hover_t),
                        palette.kush,
                        active_t,
                    );
                    ui.painter().rect_filled(
                        Rect::from_center_size(center, dot_size),
                        style.rounding.control_cr(dot_size.y),
                        color,
                    );
                }
            } else {
                // Too many pages for dots to stay readable.
                ui.painter().text(
                    Pos2::new(row_rect.center().x, cy),
                    Align2::CENTER_CENTER,
                    format!("{} / {}", page + 1, pages),
                    data_font(11.0),
                    palette.mute,
                );
            }
            bottom += dots_height;
        }

        // 5. Ease the scroll position towards its target (the drag itself tracks the pointer 1:1).
        if !dragging {
            let target = state.first as f32;
            let diff = target - state.pos;
            if diff.abs() > 0.002 {
                let dt = ui.input(|i| i.unstable_dt).clamp(0.001, 0.05);
                let rate = 4.2 / style.anim_speed.clamp(0.04, 0.40);
                state.pos += diff * (1.0 - (-dt * rate).exp());
                ui.ctx().request_repaint();
            } else {
                state.pos = target;
            }
        }

        ui.ctx().data_mut(|d| d.insert_temp(id, state));
        ui.allocate_rect(
            Rect::from_min_max(available.min, Pos2::new(left + width, bottom)),
            Sense::hover(),
        );

        CarouselOutput {
            first_visible: state.first,
            per_view,
            pages,
            page,
        }
    }
}

// =========================================================================
// One item list, three layouts
// =========================================================================

/// How a homogeneous list of items (cards, tiles, rows) is arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ContentLayout {
    /// Full-width items stacked vertically.
    #[default]
    List,
    /// Responsive columns ([`GridLayout`]).
    Grid,
    /// One paged row ([`Carousel`]).
    Carousel,
}

impl ContentLayout {
    pub const ALL: [ContentLayout; 3] = [
        ContentLayout::List,
        ContentLayout::Grid,
        ContentLayout::Carousel,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            ContentLayout::List => "List",
            ContentLayout::Grid => "Grid",
            ContentLayout::Carousel => "Carousel",
        }
    }

    /// Stable identifier for config files.
    pub const fn id(self) -> &'static str {
        match self {
            ContentLayout::List => "list",
            ContentLayout::Grid => "grid",
            ContentLayout::Carousel => "carousel",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "grid" => ContentLayout::Grid,
            "carousel" => ContentLayout::Carousel,
            _ => ContentLayout::List,
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            ContentLayout::List => Icon::List,
            ContentLayout::Grid => Icon::TableCells,
            ContentLayout::Carousel => Icon::Images,
        }
    }
}

/// Sizing shared by all [`ContentLayout`] modes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContentLayoutOptions {
    /// Minimum grid column width / preferred carousel item width.
    pub min_item_width: f32,
    /// Maximum number of grid columns.
    pub max_columns: usize,
    /// Spacing between items.
    pub gap: f32,
}

impl Default for ContentLayoutOptions {
    fn default() -> Self {
        Self {
            min_item_width: 290.0,
            max_columns: 4,
            gap: tokens::CARD_GAP,
        }
    }
}

/// Renders `count` items as a stack, grid or carousel depending on `mode`.
///
/// `add_item(ui, index)` is the same closure for every mode, so switching layout never changes
/// how an item is drawn — only where.
#[allow(clippy::too_many_arguments)]
pub fn content_layout(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    id_salt: impl std::hash::Hash,
    mode: ContentLayout,
    options: ContentLayoutOptions,
    count: usize,
    mut add_item: impl FnMut(&mut Ui, usize),
) {
    match mode {
        ContentLayout::List => {
            for index in 0..count {
                if index > 0 {
                    ui.add_space(options.gap);
                }
                add_item(ui, index);
            }
        }
        ContentLayout::Grid => {
            GridLayout::new(options.min_item_width)
                .id_salt(id_salt)
                .max_columns(options.max_columns)
                .gap(options.gap, options.gap)
                .show(ui, count, add_item);
        }
        ContentLayout::Carousel => {
            Carousel::new(id_salt)
                .item_width(options.min_item_width)
                .gap(options.gap)
                .show(ui, palette, style, count, add_item);
        }
    }
}

/// Segmented control for choosing a [`ContentLayout`]. Returns `true` when it changed.
pub fn layout_switcher(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    mode: &mut ContentLayout,
) -> bool {
    let segments = ContentLayout::ALL.map(|m| Segment {
        value: m,
        label: m.label(),
        icon: Some(m.icon()),
    });
    segmented_control(ui, palette, style, "dank_layout_switcher", mode, &segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_columns_fill_the_row_exactly() {
        // 3 columns of 200 + 2 gaps of 10 = 620.
        let (cols, cell) = grid_columns(620.0, 200.0, 10.0, usize::MAX);
        assert_eq!(cols, 3);
        assert!((cell - 200.0).abs() < 0.01);

        // A little narrower: drops to 2 columns that stretch to fill.
        let (cols, cell) = grid_columns(600.0, 200.0, 10.0, usize::MAX);
        assert_eq!(cols, 2);
        assert!((cell * 2.0 + 10.0 - 600.0).abs() < 0.01);
    }

    #[test]
    fn grid_columns_never_returns_zero_and_respects_the_cap() {
        assert_eq!(grid_columns(50.0, 300.0, 6.0, usize::MAX).0, 1);
        assert_eq!(grid_columns(0.0, 300.0, 6.0, usize::MAX).0, 1);
        assert_eq!(grid_columns(5000.0, 100.0, 6.0, 4).0, 4);
        assert_eq!(grid_columns(5000.0, 100.0, 6.0, 0).0, 1);
    }

    #[test]
    fn split_extent_honours_minimums() {
        assert_eq!(split_extent(400.0, 0.5, 100.0, 100.0), 200.0);
        // Fraction pushed past the limits is clamped to the pane minimums.
        assert_eq!(split_extent(400.0, 0.0, 100.0, 100.0), 100.0);
        assert_eq!(split_extent(400.0, 1.0, 100.0, 100.0), 300.0);
        // Minimums that cannot both fit: the first pane wins, nothing panics.
        assert_eq!(split_extent(150.0, 0.5, 100.0, 100.0), 100.0);
        assert_eq!(split_extent(60.0, 0.5, 100.0, 100.0), 60.0);
        assert_eq!(split_extent(-5.0, 0.5, 100.0, 100.0), 0.0);
    }

    #[test]
    fn carousel_pages_reach_every_item() {
        assert_eq!(carousel_pages(0, 3), 1);
        assert_eq!(carousel_pages(3, 3), 1);
        assert_eq!(carousel_pages(4, 3), 2);
        assert_eq!(carousel_pages(6, 3), 2);
        assert_eq!(carousel_pages(7, 3), 3);
        assert_eq!(carousel_pages(5, 1), 5);
        // `per_view == 0` is treated as 1 rather than dividing by zero.
        assert_eq!(carousel_pages(3, 0), 3);
    }

    #[test]
    fn layout_ids_roundtrip() {
        for mode in ContentLayout::ALL {
            assert_eq!(ContentLayout::from_id(mode.id()), mode);
        }
        for arrangement in PaneArrangement::ALL {
            assert_eq!(PaneArrangement::from_id(arrangement.id()), arrangement);
        }
        assert_eq!(ContentLayout::from_id("nonsense"), ContentLayout::List);
    }
}
