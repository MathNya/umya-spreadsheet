use std::io::{
    Cursor,
    Read,
};

use umya_spreadsheet::{
    Workbook,
    custom_properties::CustomDocumentProperty,
    reader,
    writer,
};
use zip::ZipArchive;

fn write(book: &Workbook) -> Vec<u8> {
    let mut out = Vec::new();
    writer::xlsx::write_writer(book, &mut out).unwrap();
    out
}

fn custom_xml(bytes: &[u8]) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("docProps/custom.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn workbook_with_double(value: &str) -> Vec<u8> {
    let mut book = umya_spreadsheet::new_file();
    let mut property = CustomDocumentProperty::default();
    property.set_name("Reference").set_value_number(1);
    book.properties_mut()
        .custom_properties_mut()
        .add_custom_document_property_list(property);

    // there is no setter for `vt:r8`, so rewrite an integer property
    let mut archive = ZipArchive::new(Cursor::new(write(&book))).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().unwrap().to_string();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "docProps/custom.xml" {
            data = String::from_utf8(data)
                .unwrap()
                .replace("<vt:i4>1</vt:i4>", &format!("<vt:r8>{value}</vt:r8>"))
                .into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn double_custom_property_survives_read_and_write() {
    for value in ["1.2345", "0", "1E+22"] {
        let bytes = workbook_with_double(value);
        let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
        let property = &book
            .properties()
            .custom_properties()
            .custom_document_property_list()[0];
        assert_eq!(property.value(), value);
        assert!(custom_xml(&write(&book)).contains(&format!("<vt:r8>{value}</vt:r8>")));
    }
}
