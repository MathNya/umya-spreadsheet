use std::io::{
    Cursor,
    Read,
    Write,
};

use umya_spreadsheet::{
    Workbook,
    reader,
    writer,
};
use zip::{
    ZipArchive,
    ZipWriter,
    write::SimpleFileOptions,
};

/// Reads a workbook whose cell A1 of the first worksheet is `cell`.
fn read_with_cell(cell: &str) -> Workbook {
    let mut original = Vec::new();
    writer::xlsx::write_writer(&umya_spreadsheet::new_file(), &mut original).unwrap();
    let mut source = ZipArchive::new(Cursor::new(original)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut part = source.by_index(index).unwrap();
        let mut xml = String::new();
        part.read_to_string(&mut xml).unwrap();
        if part.name().unwrap() == "xl/worksheets/sheet1.xml" {
            let start = xml.find("<sheetData").unwrap();
            let end = xml[start..].find('>').unwrap() + start + 1;
            assert!(xml[start..end].ends_with("/>"));
            xml = format!(
                "{}<sheetData><row r=\"1\">{cell}</row></sheetData>{}",
                &xml[..start],
                &xml[end..]
            );
        }
        output
            .start_file(part.name().unwrap(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(xml.as_bytes()).unwrap();
    }
    let bytes = output.finish().unwrap().into_inner();
    reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap()
}

fn save_and_read(book: &Workbook) -> Workbook {
    let mut bytes = Vec::new();
    writer::xlsx::write_writer(book, &mut bytes).unwrap();
    reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap()
}

#[test]
fn every_run_of_an_inline_string_is_read() {
    // As openpyxl writes a CellRichText.
    let book = read_with_cell(concat!(
        "<c r=\"A1\" t=\"inlineStr\"><is>",
        "<r><t xml:space=\"preserve\">Total due: </t></r>",
        "<r><rPr><b val=\"1\"/></rPr><t>1,250.00</t></r>",
        "<r><t xml:space=\"preserve\"> EUR</t></r>",
        "</is></c>",
    ));

    for book in [&book, &save_and_read(&book)] {
        let cell = book.sheet(0).unwrap().cell("A1").unwrap();
        assert_eq!(cell.value(), "Total due: 1,250.00 EUR");

        let rich_text = cell.raw_value().rich_text().unwrap();
        let bold: Vec<bool> = rich_text
            .rich_text_elements()
            .iter()
            .map(|run| run.run_properties().is_some_and(|font| font.bold()))
            .collect();
        assert_eq!(bold, [false, true, false]);
    }
}

#[test]
fn phonetic_text_does_not_replace_an_inline_string() {
    let book = read_with_cell(concat!(
        "<c r=\"A1\" t=\"inlineStr\"><is>",
        "<t>東京</t><rPh sb=\"0\" eb=\"2\"><t>トウキョウ</t></rPh>",
        "</is></c>",
    ));

    assert_eq!(book.sheet(0).unwrap().value("A1"), "東京");
}

#[test]
fn plain_inline_strings_keep_their_text() {
    for (xml, expected) in [
        ("<t>0050</t>", "0050"),
        ("<t xml:space=\"preserve\"> padded </t>", " padded "),
        ("<t>a &amp; b</t>", "a & b"),
        ("<t>a_x0001_b</t>", "a\u{1}b"),
        ("<t>_x005F_x0041_</t>", "_x0041_"),
        ("<t/>", ""),
    ] {
        let book = read_with_cell(&format!("<c r=\"A1\" t=\"inlineStr\"><is>{xml}</is></c>"));
        assert_eq!(book.sheet(0).unwrap().value("A1"), expected, "{xml}");
    }
}
