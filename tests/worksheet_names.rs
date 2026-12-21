use std::io::Cursor;

use umya_spreadsheet::{
    Worksheet,
    XlsxErrorKind,
    new_file,
    reader,
    writer,
};

#[test]
fn invalid_sheet_names_leave_the_workbook_unchanged() {
    let mut book = new_file();
    for name in [
        "",
        "Q1/2026",
        "a\\b",
        "a:b",
        "a?b",
        "a*b",
        "a[b",
        "a]b",
        "'start",
        "end'",
        &"a".repeat(32),
        &"🚲".repeat(16),
    ] {
        let mut sheet = Worksheet::default();
        sheet.set_name(name);
        let invalid = XlsxErrorKind::InvalidArgument;
        assert_eq!(book.new_sheet(name).unwrap_err().kind(), invalid);
        assert_eq!(book.add_sheet(sheet).unwrap_err().kind(), invalid);
        assert_eq!(book.set_sheet_name(0, name).unwrap_err().kind(), invalid);
        assert_eq!(book.sheet_count(), 1);
        assert_eq!(book.sheet(0).unwrap().name(), "Sheet1");
    }
}

#[test]
fn valid_sheet_names_keep_the_existing_duplicate_checks() {
    let mut book = new_file();
    book.new_sheet("O'Brien").unwrap();
    book.set_sheet_name(1, "O'BRIEN").unwrap();
    assert_eq!(
        book.new_sheet("o'brien").unwrap_err().kind(),
        XlsxErrorKind::NameDuplicate
    );
    book.new_sheet("表".repeat(31)).unwrap();
    book.new_sheet(format!("{}x", "🚲".repeat(15))).unwrap();
}

#[test]
fn existing_workbooks_can_still_be_read_with_nonstandard_names() {
    let mut book = new_file();
    let name = "x".repeat(32);
    book.sheet_mut(0).unwrap().set_name(&name);
    let mut bytes = Vec::new();
    writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    let loaded = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    assert_eq!(loaded.sheet(0).unwrap().name(), name);
}
