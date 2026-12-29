//! `move_range` with a negative number of rows or columns (up or left) used to
//! panic.

use umya_spreadsheet::{
    Workbook,
    new_file,
};

/// B3 to C4 hold values, and B2 and D3 lie outside the range that is moved.
fn book() -> Workbook {
    let mut book = new_file();
    let sheet = book.sheet_mut(0).unwrap();
    for (cell, value) in [
        ("B3", "b3"),
        ("C3", "c3"),
        ("B4", "b4"),
        ("C4", "c4"),
        ("B2", "above"),
        ("D3", "right"),
    ] {
        sheet.cell_mut(cell).set_value(value);
    }
    book
}

/// The cells of the sheet with their values, by row and then by column.
fn cells(book: &Workbook) -> Vec<(String, String)> {
    book.sheet(0)
        .unwrap()
        .cells_sorted()
        .iter()
        .map(|cell| (cell.coordinate().to_string(), cell.value().to_string()))
        .collect()
}

fn assert_cells(book: &Workbook, expected: &[(&str, &str)]) {
    let cells = cells(book);
    let cells: Vec<(&str, &str)> = cells
        .iter()
        .map(|(cell, value)| (cell.as_str(), value.as_str()))
        .collect();
    assert_eq!(cells, expected);
}

#[test]
fn move_range_up_overwrites_the_cells_above() {
    let mut book = book();
    book.sheet_mut(0).unwrap().move_range("B3:C4", -1, 0);
    assert_cells(
        &book,
        &[
            ("B2", "b3"),
            ("C2", "c3"),
            ("B3", "b4"),
            ("C3", "c4"),
            ("D3", "right"),
        ],
    );
}

#[test]
fn move_range_left() {
    let mut book = book();
    book.sheet_mut(0).unwrap().move_range("B3:C4", 0, -1);
    assert_cells(
        &book,
        &[
            ("B2", "above"),
            ("A3", "b3"),
            ("B3", "c3"),
            ("D3", "right"),
            ("A4", "b4"),
            ("B4", "c4"),
        ],
    );
}

#[test]
fn move_range_up_and_right() {
    let mut book = book();
    book.sheet_mut(0).unwrap().move_range("B3:C4", -2, 3);
    assert_cells(
        &book,
        &[
            ("E1", "b3"),
            ("F1", "c3"),
            ("B2", "above"),
            ("E2", "b4"),
            ("F2", "c4"),
            ("D3", "right"),
        ],
    );
}

#[test]
fn move_range_down_and_right_still_works() {
    let mut book = book();
    book.sheet_mut(0).unwrap().move_range("B3:C4", 1, 1);
    assert_cells(
        &book,
        &[
            ("B2", "above"),
            ("D3", "right"),
            ("C4", "b3"),
            ("D4", "c3"),
            ("C5", "b4"),
            ("D5", "c4"),
        ],
    );
}
