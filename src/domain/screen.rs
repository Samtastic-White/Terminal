//! `DisplayMode` and the alternate-screen frame contract.
//!
//! The frame is a plain data snapshot owned by Presentation; Application fills
//! it through `TerminalSurfacePort::copy_frame_into`. No terminal-engine or
//! GPUI type crosses this module.

// T1 defines the contract ahead of its T4/T6 consumers.
#![cfg_attr(not(test), allow(dead_code))]

use crate::domain::output::Color;

/// Which surface the session is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayMode {
    #[default]
    Blocks,
    Alternate,
}

/// One complete alternate-screen snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenFrame {
    /// Monotonic surface revision; zero means "never refreshed".
    pub revision: u64,
    pub cols: u16,
    pub rows: u16,
    /// `None` when the application hid the cursor.
    pub cursor: Option<ScreenCursor>,
    pub lines: Vec<ScreenRow>,
}

/// Cursor position in zero-based grid coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenCursor {
    pub row: u16,
    pub col: u16,
}

/// One screen row; runs are ordered left to right.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenRow {
    pub runs: Vec<ScreenRun>,
}

/// A styled run of text: one shaping unit.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenRun {
    /// Head cells only; wide continuation cells are never stored.
    pub text: String,
    pub style: ScreenStyle,
    /// Display width: one per cell, two per wide head.
    pub cells: u16,
}

/// SGR attributes the canvas needs; colors reuse `domain::output::Color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScreenStyle {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

impl ScreenFrame {
    /// Starts a new snapshot at `revision`.
    ///
    /// Geometry and revision are replaced, the cursor is hidden, and logical
    /// content is cleared. Row, run and `String` storage stays in place so the
    /// builder can overwrite slots in order; it truncates each row's runs once
    /// the row is complete.
    pub fn begin(&mut self, cols: u16, rows: u16, revision: u64) {
        self.revision = revision;
        self.cols = cols;
        self.rows = rows;
        self.cursor = None;

        let rows = rows as usize;
        if self.lines.len() < rows {
            self.lines.resize_with(rows, ScreenRow::default);
        } else {
            self.lines.truncate(rows);
        }

        for line in &mut self.lines {
            for run in &mut line.runs {
                run.text.clear();
                run.style = ScreenStyle::default();
                run.cells = 0;
            }
        }
    }

    /// True when `revision` is the snapshot already held; zero never matches
    /// because zero means "never refreshed".
    pub fn is_current(&self, revision: u64) -> bool {
        revision != 0 && self.revision == revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled_frame() -> ScreenFrame {
        let mut frame = ScreenFrame::default();
        frame.begin(80, 24, 1);
        frame.cursor = Some(ScreenCursor { row: 3, col: 4 });
        for line in &mut frame.lines {
            line.runs.push(ScreenRun {
                text: "hello".into(),
                style: ScreenStyle {
                    fg: Color::Indexed(1),
                    bold: true,
                    ..ScreenStyle::default()
                },
                cells: 5,
            });
            line.runs.push(ScreenRun {
                text: "world".into(),
                style: ScreenStyle {
                    bg: Color::Rgb { r: 1, g: 2, b: 3 },
                    italic: true,
                    ..ScreenStyle::default()
                },
                cells: 5,
            });
        }
        frame
    }

    #[test]
    fn default_is_an_empty_blocks_frame() {
        let frame = ScreenFrame::default();
        assert_eq!(DisplayMode::default(), DisplayMode::Blocks);
        assert_ne!(DisplayMode::Alternate, DisplayMode::Blocks);
        assert_eq!(frame.revision, 0);
        assert_eq!((frame.cols, frame.rows), (0, 0));
        assert_eq!(frame.cursor, None);
        assert!(frame.lines.is_empty());
        assert!(!frame.is_current(0));
        assert!(!frame.is_current(1));
    }

    #[test]
    fn begin_sets_geometry_revision_and_clears_content() {
        let mut frame = filled_frame();
        frame.begin(120, 40, 7);

        assert_eq!(frame.revision, 7);
        assert_eq!((frame.cols, frame.rows), (120, 40));
        assert_eq!(frame.cursor, None);
        assert_eq!(frame.lines.len(), 40);
        for line in &frame.lines {
            for run in &line.runs {
                assert!(run.text.is_empty());
                assert_eq!(run.cells, 0);
                assert_eq!(run.style, ScreenStyle::default());
            }
        }

        assert!(frame.is_current(7));
        assert!(!frame.is_current(6));
        assert!(!frame.is_current(0));
    }

    #[test]
    fn begin_reuses_row_run_and_string_storage() {
        let mut frame = filled_frame();
        let rows_capacity = frame.lines.capacity();
        let runs_capacity = frame.lines[0].runs.capacity();
        let text_capacity = frame.lines[0].runs[0].text.capacity();
        assert!(text_capacity >= "hello".len());

        frame.begin(80, 24, 2);

        assert!(frame.lines.capacity() >= rows_capacity);
        assert!(frame.lines[0].runs.capacity() >= runs_capacity);
        assert!(frame.lines[0].runs[0].text.capacity() >= text_capacity);
        assert!(frame.lines[0].runs[0].text.is_empty());
    }

    #[test]
    fn begin_grows_and_shrinks_the_row_list() {
        let mut frame = ScreenFrame::default();

        frame.begin(80, 5, 1);
        assert_eq!(frame.lines.len(), 5);

        frame.begin(80, 2, 2);
        assert_eq!(frame.lines.len(), 2);
        assert_eq!((frame.cols, frame.rows), (80, 2));

        frame.begin(80, 5, 3);
        assert_eq!(frame.lines.len(), 5);
        assert_eq!((frame.cols, frame.rows), (80, 5));
    }

    #[test]
    fn begin_clears_a_preexisting_cursor() {
        let mut frame = filled_frame();
        assert!(frame.cursor.is_some());

        frame.begin(80, 24, 9);

        assert_eq!(frame.cursor, None);
    }
}
