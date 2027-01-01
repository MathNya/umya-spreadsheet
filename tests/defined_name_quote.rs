use std::io::Cursor;

use umya_spreadsheet::{
    DefinedName,
    new_file,
    reader,
    writer,
};

#[test]
fn defined_name_preserves_consecutive_apostrophes_in_sheet_name() {
    let mut book = new_file();
    book.new_sheet("O'Brien Sales").unwrap();
    book.new_sheet("O''Brien Sales").unwrap();
    let mut name = DefinedName::default();
    let target = "'O''''Brien Sales'!$A$1";
    name.set_name("Budget").set_address(target);
    name.set_local_sheet_id(0);
    book.sheet_mut(0).unwrap().add_defined_names(name);

    let mut bytes = Vec::new();
    writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    let saved = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let budget = &saved.sheet(0).unwrap().defined_names()[0];
    assert_eq!(budget.address(), target);
}

#[test]
fn defined_name_keeps_escaped_apostrophes_in_ranges() {
    for target in ["'O''Brien'!$A$1:$A$2", "'O''''Brien'!$A$1:$A$2"] {
        let mut name = DefinedName::default();
        name.add_address(target);
        assert_eq!(name.address(), target);
    }
}

#[test]
fn defined_name_preserves_quoted_text_on_round_trip() {
    let book = reader::xlsx::read("tests/test_files/issue_162.xlsx").unwrap();
    let mut bytes = Vec::new();
    writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    let saved = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let name = saved
        .defined_names()
        .iter()
        .find(|name| name.name() == "TEST3")
        .unwrap();
    assert_eq!(name.address(), r#""TEST1""#);
    assert!(!name.has_local_sheet_id());
}

#[test]
fn defined_name_preserves_formulas() {
    for target in [
        r#""""#,
        r#""O'Brien, ""Q1"" (""#,
        r#""Sheet1!$A$1""#,
        r#"IF(A1,")","(")"#,
        r#""Tax"&Sheet1!$C$4"#,
        "NOW()&Sheet1!$C$4",
    ] {
        let mut name = DefinedName::default();
        name.set_address(target);
        assert_eq!(name.address(), target);
    }
}

#[test]
fn defined_name_keeps_all_areas_in_a_union() {
    for target in [
        "Sheet1!$A$1,SalesTotal",
        r#"'Sheet"5'!$A:$B,'Sheet"5'!$D:$E"#,
        r#"'Sheet"5'!$A$1:$A$4,Sheet1!$C:$D"#,
    ] {
        let mut name = DefinedName::default();
        name.set_address(target);
        assert_eq!(name.address(), target);
    }
}

#[test]
fn defined_name_adjusts_ranges_after_a_quoted_sheet_name() {
    let mut book = new_file();
    book.new_sheet("Sheet,\"5").unwrap();
    book.sheet_mut(0)
        .unwrap()
        .add_defined_name("Budget", r#"'Sheet,"5'!$D$2,Sheet1!$A$1"#)
        .unwrap();
    book.insert_new_row("Sheet1", 1, 1).unwrap();
    let budget = &book.sheet(0).unwrap().defined_names()[0];
    assert_eq!(budget.address(), r#"'Sheet,"5'!$D$2,Sheet1!$A$2"#);
}

#[test]
fn defined_name_replaces_text_with_a_reference() {
    let mut book = new_file();
    let mut budget = DefinedName::default();
    let mut sales = DefinedName::default();
    let target = "Sheet1!$B$3";
    budget
        .set_name("Budget")
        .set_address(r#""""#)
        .set_address(target);
    sales.set_name("Sales").set_address("").add_address(target);
    book.add_defined_names(budget);
    book.add_defined_names(sales);

    let mut bytes = Vec::new();
    writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    let saved = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let names = saved.sheet(0).unwrap().defined_names();
    assert_eq!(names.len(), 2);
    for name in names {
        assert_eq!(name.address(), target);
    }
}
