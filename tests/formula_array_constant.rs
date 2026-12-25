//! Inserting a row parses the formulas of the sheet and writes them back.
//! Array constants used to come back as `ARRAY(ARRAYROW(...))`, and a `;`
//! outside of one rewrote the formula or panicked.

fn formula_after_inserting_a_row(formula: &str) -> String {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0)
        .unwrap()
        .cell_mut("C3")
        .set_formula(formula);
    book.insert_new_row("Sheet1", 2, 1).unwrap();
    book.sheet(0)
        .unwrap()
        .cell("C4")
        .unwrap()
        .formula()
        .to_string()
}

#[test]
fn inserting_a_row_keeps_array_constants() {
    assert_eq!(
        formula_after_inserting_a_row("SUM({1,2;3,4})+A5"),
        "SUM({1,2;3,4})+A6"
    );
}

#[test]
fn inserting_a_row_keeps_semicolons_outside_array_constants() {
    assert_eq!(
        formula_after_inserting_a_row("INDIRECT(ADDRESS(ROW();COLUMN()-1))"),
        "INDIRECT(ADDRESS(ROW();COLUMN()-1))"
    );
    assert_eq!(formula_after_inserting_a_row("A1;B5"), "A1;B6");
}
