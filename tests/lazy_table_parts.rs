use std::io::Cursor;

use umya_spreadsheet::{
    Table,
    TableColumn,
    reader,
    writer,
};

#[test]
fn loaded_sheet_keeps_its_table_when_another_sheet_is_still_lazy() {
    let mut book = umya_spreadsheet::new_file();
    book.new_sheet("Second").unwrap();
    for (index, name) in ["Fruit", "Vegetables"].iter().enumerate() {
        let mut table = Table::new(name, ("A1", "A3"));
        table.add_column(TableColumn::new("Name"));
        book.sheet_mut(index).unwrap().add_table(table);
    }

    let mut bytes = Vec::new();
    writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    let mut lazy = reader::xlsx::read_reader(Cursor::new(bytes), false).unwrap();
    lazy.read_sheet(1).unwrap();

    let mut saved = Vec::new();
    writer::xlsx::write_writer(&lazy, &mut saved).unwrap();
    let reread = reader::xlsx::read_reader(Cursor::new(saved), true).unwrap();
    assert_eq!(reread.sheet(0).unwrap().tables()[0].name(), "Fruit");
    assert_eq!(reread.sheet(1).unwrap().tables()[0].name(), "Vegetables");
}
