//! A custom sheet view has its own `autoFilter`, separate from the
//! worksheet one. Reading a file that has both must keep the worksheet
//! range instead of the last custom view range.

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

/// Insert `customSheetViews` (with two views, as Excel writes them) at the
/// end of the first worksheet, after its own `autoFilter`.
fn add_custom_sheet_views(bytes: &[u8]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let mut patched = false;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().unwrap().to_string();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "xl/worksheets/sheet1.xml" {
            let xml = String::from_utf8(data).unwrap();
            let custom = concat!(
                "<customSheetViews>",
                "<customSheetView guid=\"{00000000-0000-0000-0000-000000000001}\" ",
                "scale=\"100\" workbookViewId=\"0\">",
                "<autoFilter ref=\"B1:DG1\"/>",
                "</customSheetView>",
                "<customSheetView guid=\"{00000000-0000-0000-0000-000000000002}\" ",
                "scale=\"100\" workbookViewId=\"0\">",
                "<autoFilter ref=\"B1:DG1\"/>",
                "</customSheetView>",
                "</customSheetViews>",
            );
            let patched_xml = xml.replace("</worksheet>", &format!("{custom}</worksheet>"));
            assert_ne!(xml, patched_xml, "the patch changed nothing in {name}");
            data = patched_xml.into_bytes();
            patched = true;
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    assert!(patched, "no worksheet entry matched");
    out.finish().unwrap().into_inner()
}

#[test]
fn custom_sheet_view_autofilter_does_not_replace_worksheet_autofilter() {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0).unwrap().set_auto_filter("A4:DH9");
    let mut out = Vec::new();
    writer::xlsx::write_writer(&book, &mut out).unwrap();

    let book = reader::xlsx::read_reader(Cursor::new(add_custom_sheet_views(&out)), true).unwrap();
    let auto_filter = book.sheet(0).unwrap().auto_filter().unwrap();
    assert_eq!(auto_filter.range().range(), "A4:DH9");
}

#[test]
fn worksheet_without_autofilter_stays_without_one() {
    let book = umya_spreadsheet::new_file();
    let mut out = Vec::new();
    writer::xlsx::write_writer(&book, &mut out).unwrap();

    let book = reader::xlsx::read_reader(Cursor::new(add_custom_sheet_views(&out)), true).unwrap();
    assert!(book.sheet(0).unwrap().auto_filter().is_none());
}
