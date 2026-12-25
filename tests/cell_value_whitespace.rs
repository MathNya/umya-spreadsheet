use std::io::{
    Cursor,
    Read,
    Write,
};

use umya_spreadsheet::{
    reader,
    writer,
};
use zip::{
    ZipArchive,
    ZipWriter,
    write::SimpleFileOptions,
};

/// A workbook whose first worksheet holds `sheet_data` as its `<sheetData>`,
/// with `hello` as the first shared string.
fn workbook_with_sheet_data(sheet_data: &str) -> Vec<u8> {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0)
        .unwrap()
        .cell_mut("A1")
        .set_value_string("hello");
    let mut original = Vec::new();
    writer::xlsx::write_writer(&book, &mut original).unwrap();
    let mut source = ZipArchive::new(Cursor::new(original)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut part = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        if part.name().unwrap() == "xl/worksheets/sheet1.xml" {
            let xml = String::from_utf8(bytes).unwrap();
            let start = xml.find("<sheetData>").unwrap();
            let end = xml.find("</sheetData>").unwrap() + "</sheetData>".len();
            bytes = format!("{}{sheet_data}{}", &xml[..start], &xml[end..]).into_bytes();
        }
        output
            .start_file(part.name().unwrap(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn cell_values_surrounded_by_whitespace_are_read() {
    let bytes = workbook_with_sheet_data(concat!(
        "<sheetData><row r=\"1\">",
        "<c r=\"A1\" t=\"s\"><v>\n  0\n</v></c>",
        "<c r=\"B1\"><v> 42.5 </v></c>",
        "<c r=\"C1\" t=\"n\"><v>\t7\t</v></c>",
        "<c r=\"D1\" t=\"b\"><v> 1 </v></c>",
        "<c r=\"E1\" t=\"e\"><v> #DIV/0! </v></c>",
        "</row></sheetData>",
    ));

    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.sheet(0).unwrap();
    let read = |coordinate: &str| {
        let cell = sheet.cell(coordinate).unwrap();
        (cell.data_type().to_string(), cell.value().into_owned())
    };

    assert_eq!(read("A1"), ("s".to_string(), "hello".to_string()));
    assert_eq!(read("B1"), ("n".to_string(), "42.5".to_string()));
    assert_eq!(read("C1"), ("n".to_string(), "7".to_string()));
    assert_eq!(read("D1"), ("b".to_string(), "TRUE".to_string()));
    assert_eq!(read("E1"), ("e".to_string(), "#DIV/0!".to_string()));
}

#[test]
fn a_formula_string_result_keeps_its_whitespace() {
    let bytes = workbook_with_sheet_data(concat!(
        "<sheetData><row r=\"1\">",
        "<c r=\"A1\" t=\"str\"><f>\" padded \"</f><v> padded </v></c>",
        "</row></sheetData>",
    ));

    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let cell = book.sheet(0).unwrap().cell("A1").unwrap();

    assert_eq!(cell.value(), " padded ");
}
