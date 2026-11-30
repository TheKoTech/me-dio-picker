//! Where cards go and how the arrow keys move between them: columns that fill the window,
//! masonry placement, and the remembered line for sideways moves. Pure geometry, no drawing.
//! Spec: docs/spec/gallery.md#layout, #keyboard.

use crate::{pixel, theme};
use eframe::egui::{Key, Rect, pos2, vec2};
use mdp_core::library::Item;

pub(super) const GAP: f32 = 6.0;
/// Space between a card's border and its content.
pub(super) const INSET: f32 = 4.0;

/// Media height in a card whose media is `width` points wide.
pub(super) fn image_height(item: &Item, width: f32) -> f32 {
    let [w, h] = item.size.unwrap_or([1, 1]);
    (width * h as f32 / w as f32).round().max(8.0)
}

/// Spec: media on top, the name under it, then the tags when there are any.
pub(super) fn card_height(item: &Item, image_width: f32) -> f32 {
    let tags = if item.tags.is_empty() {
        0.0
    } else {
        2.0 + pixel::line_height(theme::S)
    };
    INSET + image_height(item, image_width) + 3.0 + pixel::line_height(theme::M) + tags + INSET
}

pub(super) fn image_rect(item: &Item, card: Rect) -> Rect {
    let width = card.width() - 2.0 * INSET;
    Rect::from_min_size(
        card.min + vec2(INSET, INSET),
        vec2(width, image_height(item, width)),
    )
}

/// Spec: as many columns of at least `min_col` points (a setting) as fit in `width`, widened to
/// fill it; one narrower column when even that doesn't fit. Returns the count and the width, in
/// whole points.
pub(super) fn columns(width: f32, min_col: f32) -> (usize, f32) {
    let cols = ((width + GAP) / (min_col + GAP)).floor().max(1.0);
    let col = ((width + GAP) / cols - GAP).floor();
    (cols as usize, col.max(2.0 * INSET + 1.0))
}

/// Masonry: each card goes into the currently shortest column (the leftmost on a tie).
/// Takes card heights; returns card rects and the content height. Sizes are whole points.
pub(super) fn masonry(
    card_heights: impl Iterator<Item = f32>,
    cols: usize,
    col: f32,
) -> (Vec<Rect>, f32) {
    let mut heights = vec![0.0f32; cols];
    let layout = card_heights
        .map(|height| {
            let c = (0..cols)
                .min_by(|a, b| heights[*a].total_cmp(&heights[*b]))
                .unwrap_or(0);
            let r =
                Rect::from_min_size(pos2(c as f32 * (col + GAP), heights[c]), vec2(col, height));
            heights[c] += height + GAP;
            r
        })
        .collect();
    (layout, heights.iter().copied().fold(0.0, f32::max))
}

/// A horizontal line (content y) that left/right moves follow, and the tile it was last used on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Line {
    tile: usize,
    y: f32,
}

/// Where an arrow key moves from tile `from`, and the line to remember afterwards.
/// Spec: docs/spec/gallery.md#keyboard.
///
/// - Up/down: the next tile in the same column. This drops the line.
/// - Left/right: the tile in the next column that crosses the line, else the closest one.
///   The line is the vertical centre of the tile where the last up/down move, click or Tab
///   landed; it is kept across left/right moves only (it belongs to the tile it led to),
///   so going back and forth never drifts.
pub(super) fn step(
    layout: &[Rect],
    from: usize,
    key: Key,
    line: Option<Line>,
) -> Option<(usize, Option<Line>)> {
    let r = layout[from];
    // All columns are as wide as this card.
    let col = |o: &Rect| (o.min.x / (r.width() + GAP)).round() as i32;
    let others = layout.iter().enumerate().filter(|&(j, _)| j != from);
    let vertical = |down: bool| {
        others
            .clone()
            .filter(|(_, o)| col(o) == col(&r) && (o.min.y > r.min.y) == down)
            .min_by(|a, b| {
                let (a, b) = (a.1.min.y, b.1.min.y);
                if down {
                    a.total_cmp(&b)
                } else {
                    b.total_cmp(&a)
                }
            })
            .map(|(j, _)| (j, None))
    };
    match key {
        Key::ArrowDown => vertical(true),
        Key::ArrowUp => vertical(false),
        _ => {
            let y = line
                .filter(|l| l.tile == from)
                .map_or(r.center().y, |l| l.y);
            let target = col(&r) + if key == Key::ArrowLeft { -1 } else { 1 };
            // A line in the gap between two tiles belongs to the tile below.
            let distance = |o: &Rect| {
                if y < o.min.y - GAP {
                    o.min.y - GAP - y
                } else if y >= o.max.y {
                    y - o.max.y
                } else {
                    0.0
                }
            };
            others
                .filter(|(_, o)| col(o) == target)
                .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
                .map(|(j, _)| (j, Some(Line { tile: j, y })))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two columns: a tall tile 1 beside five short tiles 2-6, then 7 beside 8 (1-based, as drawn):
    /// ```text
    /// 1 2
    /// 1 3
    /// 1 4
    /// 1 5
    /// 1 6
    /// 7 8
    /// ```
    fn tall_beside_short() -> Vec<Rect> {
        grid(2, &[5, 1, 1, 1, 1, 1, 1, 1])
    }

    /// Two columns of staggered tiles:
    /// ```text
    /// 1 2
    /// 1 3
    /// 4 3
    /// 4 5
    /// 6 5
    /// ```
    fn staggered() -> Vec<Rect> {
        grid(2, &[2, 1, 2, 2, 2, 1])
    }

    /// A tall tile in the middle column beside three rows of short tiles:
    /// ```text
    /// 1 2 3
    /// 4 2 5
    /// 6 2 7
    /// ```
    fn tall_in_the_middle() -> Vec<Rect> {
        grid(3, &[1, 3, 1, 1, 1, 1, 1])
    }

    /// `columns` columns built by `masonry`; tile heights are given in short tiles.
    fn grid(columns: u32, short_tiles: &[u32]) -> Vec<Rect> {
        let heights = short_tiles
            .iter()
            .map(|&n| (n * 8 + (n - 1) * GAP as u32) as f32);
        masonry(heights, columns as usize, 140.0).0
    }

    /// Item number as drawn (1-based) after pressing `key` on item `from`, with no remembered line.
    fn press(layout: &[Rect], from: usize, key: Key) -> Option<usize> {
        step(layout, from - 1, key, None).map(|(i, _)| i + 1)
    }

    /// Item numbers (1-based) visited by pressing `keys` in turn from item `from`.
    fn walk(layout: &[Rect], from: usize, keys: &[Key]) -> Vec<usize> {
        let (mut at, mut line, mut visited) = (from - 1, None, vec![]);
        for &key in keys {
            if let Some((next, next_line)) = step(layout, at, key, line) {
                (at, line) = (next, next_line);
            }
            visited.push(at + 1);
        }
        visited
    }

    #[test]
    fn columns_fill_the_width_from_a_140_point_minimum() {
        // Exactly two minimum columns and a gap.
        assert_eq!(columns(286.0, 140.0), (2, 140.0));
        // One point short of a third column: the two widen to fill the row.
        assert_eq!(columns(431.0, 140.0), (2, 212.0));
        assert_eq!(columns(432.0, 140.0), (3, 140.0));
        // Whole points: 1000 + 6 over 6 columns leaves 167.67 - 6, so 161 and 4 points spare.
        assert_eq!(columns(1000.0, 140.0), (6, 161.0));
        // Narrower than the minimum: one column as wide as the window.
        assert_eq!(columns(100.0, 140.0), (1, 100.0));
        // A wider minimum (setting): 1000 points hold 4 columns of 200.
        assert_eq!(columns(1000.0, 200.0), (4, 245.0));
    }

    #[test]
    fn masonry_fills_the_shortest_column() {
        let layout = tall_beside_short();
        let column = |r: &Rect| if r.min.x == 0.0 { 1 } else { 2 };
        let columns: Vec<_> = layout.iter().map(column).collect();
        assert_eq!(
            columns,
            [1, 2, 2, 2, 2, 2, 1, 2],
            "items landed in the wrong columns"
        );
    }

    #[test]
    fn moving_sideways_from_a_tall_tile_goes_to_the_tile_beside_its_middle() {
        assert_eq!(
            press(&tall_beside_short(), 1, Key::ArrowRight),
            Some(4),
            "1 beside 2-6"
        );
        let layout = tall_in_the_middle();
        assert_eq!(
            press(&layout, 2, Key::ArrowLeft),
            Some(4),
            "left of the middle 2"
        );
        assert_eq!(
            press(&layout, 2, Key::ArrowRight),
            Some(5),
            "right of the middle 2"
        );
    }

    #[test]
    fn moving_left_from_any_tile_beside_a_tall_tile_goes_to_it() {
        let layout = tall_beside_short();
        for from in 2..=6 {
            assert_eq!(press(&layout, from, Key::ArrowLeft), Some(1), "from {from}");
        }
    }

    #[test]
    fn moving_sideways_below_a_tall_tile_stays_on_that_row() {
        let layout = tall_beside_short();
        assert_eq!(press(&layout, 7, Key::ArrowRight), Some(8), "right from 7");
        assert_eq!(press(&layout, 8, Key::ArrowLeft), Some(7), "left from 8");
    }

    #[test]
    fn moving_up_and_down_stays_in_the_column() {
        let layout = tall_beside_short();
        assert_eq!(press(&layout, 1, Key::ArrowDown), Some(7), "down from 1");
        assert_eq!(press(&layout, 6, Key::ArrowDown), Some(8), "down from 6");
        assert_eq!(press(&layout, 3, Key::ArrowUp), Some(2), "up from 3");
        assert_eq!(press(&layout, 2, Key::ArrowUp), None, "up from the top row");
    }

    #[test]
    fn masonry_staggers_tiles_of_two_rows() {
        let column = |r: &Rect| if r.min.x == 0.0 { 1 } else { 2 };
        let columns: Vec<_> = staggered().iter().map(column).collect();
        assert_eq!(
            columns,
            [1, 2, 2, 1, 2, 1],
            "items landed in the wrong columns"
        );
    }

    #[test]
    fn going_left_and_right_repeatedly_stays_in_place() {
        use Key::{ArrowLeft as L, ArrowRight as R};
        assert_eq!(
            walk(&staggered(), 6, &[R, L, R, L, R, L]),
            [5, 6, 5, 6, 5, 6]
        );
        assert_eq!(walk(&tall_beside_short(), 5, &[L, R, L, R]), [1, 5, 1, 5]);
    }

    #[test]
    fn moving_up_or_down_sets_a_new_line_for_sideways_moves() {
        use Key::{ArrowDown as D, ArrowLeft as L, ArrowRight as R};
        // From 5 the line is 5's centre: left goes to the tall 1. Down to 6 moves the line there.
        assert_eq!(walk(&tall_beside_short(), 5, &[L, R, D, L]), [1, 5, 6, 1]);
        // A row through the middle tile: 1 -> down 4 -> right crosses 2 -> right 5; up from 5 is 3.
        use Key::ArrowUp as U;
        assert_eq!(
            walk(&tall_in_the_middle(), 1, &[D, R, R, U, L]),
            [4, 2, 5, 3, 2]
        );
    }
}
