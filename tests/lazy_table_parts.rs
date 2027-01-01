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

#[test]
fn lazy_sheet_keeps_its_tables_after_removing_the_first_sheet() {
    fn table_names(book: &umya_spreadsheet::Workbook) -> Vec<&str> {
        let mut names: Vec<_> = book
            .sheet_by_name("Sheet2")
            .unwrap()
            .tables()
            .iter()
            .map(Table::name)
            .collect();
        names.sort_unstable();
        names
    }

    let path = std::path::Path::new("tests/test_files/issue_215.xlsx");
    let original = reader::xlsx::read(path).unwrap();
    let expected = table_names(&original);
    assert_eq!(expected.len(), 2);

    let mut from_file = reader::xlsx::lazy_read(path).unwrap();
    from_file.remove_sheet(0).unwrap();
    let bytes = std::fs::read(path).unwrap();
    let mut from_memory = reader::xlsx::read_reader(Cursor::new(bytes), false).unwrap();
    from_memory.remove_sheet_by_name("Sheet1").unwrap();

    for book in [from_file, from_memory] {
        let mut saved = Vec::new();
        writer::xlsx::write_writer(&book, &mut saved).unwrap();
        let reread = reader::xlsx::read_reader(Cursor::new(saved), true).unwrap();
        assert_eq!(table_names(&reread), expected);
    }
}

#[test]
fn copied_lazy_sheet_does_not_pick_up_the_destination_table() {
    fn lazy_book(name: &str) -> umya_spreadsheet::Workbook {
        let mut book = umya_spreadsheet::new_file();
        let mut table = Table::new(name, ("A1", "A3"));
        table.add_column(TableColumn::new("Name"));
        book.sheet_mut(0).unwrap().add_table(table);
        let mut bytes = Vec::new();
        writer::xlsx::write_writer(&book, &mut bytes).unwrap();
        reader::xlsx::read_reader(Cursor::new(bytes), false).unwrap()
    }

    let mut book = lazy_book("Fruit");
    let mut copy = lazy_book("Vegetables").sheet_collection_no_check()[0].clone();
    copy.set_name("Copy");
    book.add_sheet(copy).unwrap();

    let mut saved = Vec::new();
    writer::xlsx::write_writer(&book, &mut saved).unwrap();
    let reread = reader::xlsx::read_reader(Cursor::new(saved), true).unwrap();
    assert_eq!(reread.sheet(0).unwrap().tables()[0].name(), "Fruit");
    for table in reread.sheet(1).unwrap().tables() {
        assert_ne!(table.name(), "Fruit");
    }
}

#[test]
fn copied_lazy_sheet_does_not_share_table_names_with_the_original() {
    let path = std::path::Path::new("tests/test_files/issue_215.xlsx");
    for load_original in [false, true] {
        let mut book = reader::xlsx::lazy_read(path).unwrap();
        let mut copy = book.sheet_collection_no_check()[1].clone();
        copy.set_name("Copy");
        book.add_sheet(copy).unwrap();
        if load_original {
            book.read_sheet(1).unwrap();
        }

        let mut saved = Vec::new();
        writer::xlsx::write_writer(&book, &mut saved).unwrap();
        let reread = reader::xlsx::read_reader(Cursor::new(saved), true).unwrap();
        let original = reread.sheet(1).unwrap().tables();
        assert_eq!(original.len(), 2);
        for table in reread.sheet(2).unwrap().tables() {
            assert!(!original.iter().any(|t| t.name() == table.name()));
        }
    }
}
