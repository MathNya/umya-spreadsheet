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
