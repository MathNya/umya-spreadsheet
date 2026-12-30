//! A quote in the text of a formula is written twice. Formulas are parsed and
//! written back when rows or columns move, which used to write it once.

use umya_spreadsheet::Workbook;

fn book_with(formula: &str) -> Workbook {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0)
        .unwrap()
        .cell_mut("C1")
        .set_formula(formula);
    book
}

#[test]
fn quotes_are_kept_when_rows_and_columns_move() {
    for (formula, after_insert, after_remove) in [
        (
            r#"A5&" 5"" pipe""#,
            r#"A7&" 5"" pipe""#,
            r#"A4&" 5"" pipe""#,
        ),
        (r#"A5&"""""#, r#"A7&"""""#, r#"A4&"""""#),
        (
            r#"IF(A5="""a""","",A5)"#,
            r#"IF(A7="""a""","",A7)"#,
            r#"IF(A4="""a""","",A4)"#,
        ),
        (r#"A5&"it's""#, r#"A7&"it's""#, r#"A4&"it's""#),
    ] {
        let mut book = book_with(formula);
        book.insert_new_row("Sheet1", 3, 2).unwrap();
        assert_eq!(
            book.sheet(0).unwrap().cell("C1").unwrap().formula(),
            after_insert
        );

        let mut book = book_with(formula);
        book.remove_row("Sheet1", 3, 1).unwrap();
        assert_eq!(
            book.sheet(0).unwrap().cell("C1").unwrap().formula(),
            after_remove
        );
    }
}
