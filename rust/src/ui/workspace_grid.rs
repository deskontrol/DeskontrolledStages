use crate::types::WorkspaceWidget;

pub const GRID_COLS: i32 = 12;
pub const MIN_COL_SPAN: i32 = 2;
pub const MIN_ROW_SPAN: i32 = 1;
pub const MAX_ROW_SPAN: i32 = 6;
pub const MAX_ROWS: i32 = 30;
pub const DOCKED_FADER_WIDGET_TYPE: &str = "ma3-faders";

/// Returns true for module types that are permanently docked outside the grid.
pub fn is_docked_module_type(widget_type: &str) -> bool {
    widget_type == DOCKED_FADER_WIDGET_TYPE
}

/// Checks whether two 1-indexed grid widgets overlap.
pub fn widgets_overlap(a: &WorkspaceWidget, b: &WorkspaceWidget) -> bool {
    if a.id == b.id {
        return false;
    }
    let a_col_end = a.col + a.col_span - 1;
    let b_col_end = b.col + b.col_span - 1;
    let a_row_end = a.row + a.row_span - 1;
    let b_row_end = b.row + b.row_span - 1;

    !(a_col_end < b.col || b_col_end < a.col || a_row_end < b.row || b_row_end < a.row)
}

/// Clamps widget coordinates and spans to valid 1-indexed 12-column grid bounds.
pub fn clamp_widget(w: &mut WorkspaceWidget) {
    w.col_span = w.col_span.clamp(MIN_COL_SPAN, GRID_COLS);
    w.row_span = w.row_span.clamp(MIN_ROW_SPAN, MAX_ROW_SPAN);
    let max_col = (GRID_COLS - w.col_span + 1).max(1);
    w.col = w.col.clamp(1, max_col);
    w.row = w.row.clamp(1, MAX_ROWS);
}

/// Finds the first unoccupied `(col, row)` slot that fits `(col_span, row_span)`.
pub fn find_first_free_slot(
    existing: &[WorkspaceWidget],
    col_span: i32,
    row_span: i32,
    preferred_row: i32,
) -> (i32, i32) {
    let cs = col_span.clamp(MIN_COL_SPAN, GRID_COLS);
    let rs = row_span.clamp(MIN_ROW_SPAN, MAX_ROW_SPAN);
    let start_row = preferred_row.clamp(1, MAX_ROWS);
    let max_col = (GRID_COLS - cs + 1).max(1);

    for row in start_row..=MAX_ROWS {
        for col in 1..=max_col {
            let probe = WorkspaceWidget {
                id: "__probe__".to_string(),
                widget_type: "probe".to_string(),
                title: String::new(),
                col,
                row,
                col_span: cs,
                row_span: rs,
            };
            if !existing.iter().any(|w| widgets_overlap(&probe, w)) {
                return (col, row);
            }
        }
    }

    let bottom = existing
        .iter()
        .map(|w| w.row + w.row_span)
        .max()
        .unwrap_or(1)
        .clamp(1, MAX_ROWS);
    (1, bottom)
}

/// Deterministically pushes non-anchor overlapping widgets downward until no overlaps remain.
pub fn resolve_collisions(widgets: &mut [WorkspaceWidget], anchor_id: &str) {
    for w in widgets.iter_mut() {
        clamp_widget(w);
    }

    // Limit iterations to avoid infinite loops on extreme bounds
    let max_passes = (widgets.len() * 4).max(12);
    for _ in 0..max_passes {
        let mut changed = false;
        let len = widgets.len();
        for i in 0..len {
            for j in (i + 1)..len {
                if !widgets_overlap(&widgets[i], &widgets[j]) {
                    continue;
                }
                let a_is_anchor = widgets[i].id == anchor_id;
                let b_is_anchor = widgets[j].id == anchor_id;

                let move_idx = if a_is_anchor {
                    j
                } else if b_is_anchor {
                    i
                } else if widgets[i].row < widgets[j].row
                    || (widgets[i].row == widgets[j].row && widgets[i].col <= widgets[j].col)
                {
                    j
                } else {
                    i
                };
                let fixed_idx = if move_idx == i { j } else { i };
                let target_row = (widgets[fixed_idx].row + widgets[fixed_idx].row_span).min(MAX_ROWS);
                if widgets[move_idx].row != target_row {
                    widgets[move_idx].row = target_row;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Removes docked-only widgets (`ma3-faders`), clamps coordinates, and resolves overlaps.
pub fn sanitize_workspace_widgets(widgets: &[WorkspaceWidget]) -> Vec<WorkspaceWidget> {
    let mut cleaned: Vec<WorkspaceWidget> = widgets
        .iter()
        .filter(|w| !is_docked_module_type(&w.widget_type))
        .cloned()
        .collect();
    resolve_collisions(&mut cleaned, "");
    cleaned
}

/// Moves a widget to an explicit `(col, row)` position and pushes colliding siblings downward.
pub fn move_widget_to(
    widgets: &[WorkspaceWidget],
    id: &str,
    col: i32,
    row: i32,
) -> Vec<WorkspaceWidget> {
    let mut next = sanitize_workspace_widgets(widgets);
    if let Some(w) = next.iter_mut().find(|w| w.id == id) {
        w.col = col;
        w.row = row;
        clamp_widget(w);
    }
    resolve_collisions(&mut next, id);
    next
}

/// Moves a widget relative to its current position by `(d_col, d_row)`.
pub fn move_widget_by_delta(
    widgets: &[WorkspaceWidget],
    id: &str,
    d_col: i32,
    d_row: i32,
) -> Vec<WorkspaceWidget> {
    let Some(cur) = widgets.iter().find(|w| w.id == id) else {
        return sanitize_workspace_widgets(widgets);
    };
    move_widget_to(widgets, id, cur.col + d_col, cur.row + d_row)
}

/// Resizes a widget to `(col_span, row_span)` clamped within grid boundaries.
pub fn resize_widget_to(
    widgets: &[WorkspaceWidget],
    id: &str,
    col_span: i32,
    row_span: i32,
) -> Vec<WorkspaceWidget> {
    let mut next = sanitize_workspace_widgets(widgets);
    if let Some(w) = next.iter_mut().find(|w| w.id == id) {
        w.col_span = col_span;
        w.row_span = row_span;
        clamp_widget(w);
    }
    resolve_collisions(&mut next, id);
    next
}

/// Resizes a widget relative to its current size by `(d_col_span, d_row_span)`.
pub fn resize_widget_by_delta(
    widgets: &[WorkspaceWidget],
    id: &str,
    d_col_span: i32,
    d_row_span: i32,
) -> Vec<WorkspaceWidget> {
    let Some(cur) = widgets.iter().find(|w| w.id == id) else {
        return sanitize_workspace_widgets(widgets);
    };
    resize_widget_to(widgets, id, cur.col_span + d_col_span, cur.row_span + d_row_span)
}

/// Tightly repacks all widgets in reading order without changing their spans.
pub fn auto_pack_widgets(widgets: &[WorkspaceWidget]) -> Vec<WorkspaceWidget> {
    let mut ordered = sanitize_workspace_widgets(widgets);
    ordered.sort_by_key(|w| (w.row, w.col));

    let mut placed: Vec<WorkspaceWidget> = Vec::with_capacity(ordered.len());
    for mut w in ordered {
        let (col, row) = find_first_free_slot(&placed, w.col_span, w.row_span, 1);
        w.col = col;
        w.row = row;
        clamp_widget(&mut w);
        placed.push(w);
    }
    placed
}

/// Returns total visible grid row count (includes one extra drop row in edit mode).
pub fn compute_grid_row_count(widgets: &[WorkspaceWidget], edit_mode: bool, min_rows: i32) -> i32 {
    let max_occupied = widgets
        .iter()
        .map(|w| w.row + w.row_span - 1)
        .max()
        .unwrap_or(0);
    let extra = if edit_mode { 1 } else { 0 };
    (max_occupied + extra).max(min_rows).min(MAX_ROWS)
}

/// Returns all unoccupied 1-indexed `(col, row)` cells across `1..=total_rows`.
pub fn empty_cells(widgets: &[WorkspaceWidget], total_rows: i32) -> Vec<(i32, i32)> {
    let rows = total_rows.clamp(1, MAX_ROWS);
    let mut cells = Vec::new();
    for row in 1..=rows {
        for col in 1..=GRID_COLS {
            let occupied = widgets.iter().any(|w| {
                col >= w.col
                    && col < w.col + w.col_span
                    && row >= w.row
                    && row < w.row + w.row_span
            });
            if !occupied {
                cells.push((col, row));
            }
        }
    }
    cells
}

/// Creates a new widget positioned at an explicit slot (or the first free slot).
pub fn build_widget_at_slot(
    id: String,
    widget_type: &str,
    title: &str,
    default_col_span: i32,
    default_row_span: i32,
    slot: Option<(i32, i32)>,
    existing: &[WorkspaceWidget],
) -> WorkspaceWidget {
    let cs = default_col_span.clamp(MIN_COL_SPAN, GRID_COLS);
    let rs = default_row_span.clamp(MIN_ROW_SPAN, MAX_ROW_SPAN);
    let (col, row) = match slot {
        Some((sc, sr)) => {
            let max_col = (GRID_COLS - cs + 1).max(1);
            (sc.clamp(1, max_col), sr.clamp(1, MAX_ROWS))
        }
        None => find_first_free_slot(existing, cs, rs, 1),
    };
    let mut w = WorkspaceWidget {
        id,
        widget_type: widget_type.to_string(),
        title: title.to_string(),
        col,
        row,
        col_span: cs,
        row_span: rs,
    };
    clamp_widget(&mut w);
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(id: &str, t: &str, col: i32, row: i32, cs: i32, rs: i32) -> WorkspaceWidget {
        WorkspaceWidget {
            id: id.to_string(),
            widget_type: t.to_string(),
            title: id.to_string(),
            col,
            row,
            col_span: cs,
            row_span: rs,
        }
    }

    #[test]
    fn filters_docked_faders_and_clamps_bounds() {
        let input = vec![
            mk("f1", "ma3-faders", 1, 1, 6, 3),
            mk("m1", "master", 11, 1, 5, 10),
        ];
        let out = sanitize_workspace_widgets(&input);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "m1");
        assert_eq!(out[0].col_span, 5);
        assert_eq!(out[0].row_span, MAX_ROW_SPAN);
        assert_eq!(out[0].col, 8);
    }

    #[test]
    fn detects_overlap_accurately() {
        let a = mk("a", "master", 1, 1, 4, 2);
        let b = mk("b", "scenes", 4, 2, 3, 2);
        let c = mk("c", "stage", 5, 1, 4, 2);
        assert!(widgets_overlap(&a, &b));
        assert!(!widgets_overlap(&a, &c));
        assert!(!widgets_overlap(&a, &a));
    }

    #[test]
    fn finds_first_free_slot_in_partial_row() {
        let existing = vec![mk("a", "master", 1, 1, 4, 2)];
        assert_eq!(find_first_free_slot(&existing, 4, 2, 1), (5, 1));
        assert_eq!(find_first_free_slot(&existing, 9, 2, 1), (1, 3));
    }

    #[test]
    fn move_pushes_colliding_sibling_down_keeping_anchor_fixed() {
        let widgets = vec![
            mk("a", "master", 1, 1, 4, 2),
            mk("b", "scenes", 5, 1, 4, 2),
        ];
        let moved = move_widget_to(&widgets, "b", 2, 1);
        let a = moved.iter().find(|w| w.id == "a").unwrap();
        let b = moved.iter().find(|w| w.id == "b").unwrap();
        assert_eq!((b.col, b.row), (2, 1));
        assert!(a.row >= b.row + b.row_span);
        assert!(!widgets_overlap(a, b));
    }

    #[test]
    fn resize_delta_clamps_and_resolves_overlaps() {
        let widgets = vec![
            mk("a", "master", 1, 1, 3, 2),
            mk("b", "fx", 4, 1, 4, 2),
        ];
        let resized = resize_widget_by_delta(&widgets, "a", 2, 0);
        let a = resized.iter().find(|w| w.id == "a").unwrap();
        let b = resized.iter().find(|w| w.id == "b").unwrap();
        assert_eq!(a.col_span, 5);
        assert!(!widgets_overlap(a, b));
    }

    #[test]
    fn auto_pack_removes_vertical_gaps() {
        let widgets = vec![
            mk("a", "master", 1, 4, 6, 1),
            mk("b", "stage", 7, 6, 6, 2),
        ];
        let packed = auto_pack_widgets(&widgets);
        assert_eq!((packed[0].col, packed[0].row), (1, 1));
        assert_eq!((packed[1].col, packed[1].row), (7, 1));
    }

    #[test]
    fn empty_cells_matches_unoccupied_coords() {
        let widgets = vec![mk("a", "master", 1, 1, 10, 1)];
        let empties = empty_cells(&widgets, 1);
        assert_eq!(empties, vec![(11, 1), (12, 1)]);
    }
}
