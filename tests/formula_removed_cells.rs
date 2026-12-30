//! Removing the rows or columns a formula points at gives `#REF!`, as in Excel.
//! The reference used to move to another cell, or panic for column A.

use umya_spreadsheet::Workbook;

fn formula_after(formula: &str, remove: impl Fn(&mut Workbook)) -> String {
    let mut book = umya_spreadsheet::new_file();
    book.new_sheet("Report").unwrap();
    book.sheet_by_name_mut("Report")
        .unwrap()
        .cell_mut("H1")
        .set_formula(formula);
    remove(&mut book);
    book.sheet_by_name("Report")
        .unwrap()
        .cell("H1")
        .unwrap()
        .formula()
        .to_string()
}

#[test]
fn removed_rows() {
    for (formula, expected) in [
        ("Sheet1!A3", "Sheet1!A3"),
        ("Sheet1!A4", "#REF!"),
        ("Sheet1!$A$5*2", "#REF!*2"),
        ("Sheet1!A6", "Sheet1!A4"),
        ("SUM(Sheet1!A4:A5)", "SUM(#REF!)"),
        ("SUM(Sheet1!4:5)", "SUM(#REF!)"),
        ("SUM(Sheet1!A3:A4)", "SUM(Sheet1!A3:A3)"),
        ("SUM(Sheet1!A2:A5)", "SUM(Sheet1!A2:A3)"),
        ("SUM(Sheet1!$A$5:$A$8)", "SUM(Sheet1!$A$4:$A$6)"),
        ("SUM(Sheet1!A2:A9)", "SUM(Sheet1!A2:A7)"),
        ("SUM(Sheet1!A:B)", "SUM(Sheet1!A:B)"),
        ("Report!A4", "Report!A4"),
    ] {
        let actual = formula_after(formula, |book| book.remove_row("Sheet1", 4, 2).unwrap());
        assert_eq!(actual, expected, "{formula}");
    }
}

#[test]
fn removed_columns() {
    for (formula, expected) in [
        ("Sheet1!A4", "#REF!"),
        ("Sheet1!B4", "Sheet1!A4"),
        ("SUM(Sheet1!A:A)", "SUM(#REF!)"),
        ("SUM(Sheet1!A:C)", "SUM(Sheet1!A:B)"),
        ("SUM(Sheet1!$A$1:$C$3)", "SUM(Sheet1!$A$1:$B$3)"),
        ("SUM(Sheet1!1:3)", "SUM(Sheet1!1:3)"),
    ] {
        let actual = formula_after(formula, |book| {
            book.remove_column("Sheet1", "A", 1).unwrap();
        });
        assert_eq!(actual, expected, "{formula}");
    }
}
