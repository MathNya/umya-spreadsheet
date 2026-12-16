//! Icon set conditional formats must be written as `iconSet` and survive
//! reading and saving a workbook.
use std::io::{
    Cursor,
    Read,
    Write,
};

use umya_spreadsheet::{
    ConditionalFormatValueObject,
    ConditionalFormatValueObjectValues,
    ConditionalFormatValues,
    ConditionalFormatting,
    ConditionalFormattingRule,
    IconSet,
    Workbook,
    reader,
    writer,
};

const SHEET_XML: &str = "xl/worksheets/sheet1.xml";

const CF_RULE: &str = concat!(
    r#"<cfRule type="iconSet" priority="1">"#,
    "<iconSet>",
    r#"<cfvo type="percent" val="0"/>"#,
    r#"<cfvo type="percent" val="33"/>"#,
    r#"<cfvo type="percent" val="67"/>"#,
    "</iconSet>",
    "</cfRule>",
);

fn write(book: &Workbook) -> Vec<u8> {
    let mut out = Vec::new();
    writer::xlsx::write_writer(book, &mut out).unwrap();
    out
}

fn read(bytes: Vec<u8>) -> Workbook {
    reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap()
}

fn sheet_xml(bytes: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(SHEET_XML)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn replace_sheet_xml(bytes: Vec<u8>, edit: impl Fn(&mut String)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut part = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        if part.name().unwrap() == SHEET_XML {
            let mut xml = String::from_utf8(bytes).unwrap();
            edit(&mut xml);
            bytes = xml.into_bytes();
        }
        output
            .start_file(
                part.name().unwrap(),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn assert_icon_set(book: &Workbook) {
    let sheet = book.sheet(0).unwrap();
    let rule = &sheet.conditional_formatting_collection()[0].conditional_collection()[0];
    assert!(rule.data_bar().is_none());
    let icon_set = rule.icon_set().unwrap();
    let values: Vec<&str> = icon_set
        .cfvo_collection()
        .iter()
        .map(ConditionalFormatValueObject::val)
        .collect();
    assert_eq!(values, ["0", "33", "67"]);
}

#[test]
fn icon_set_survives_round_trip() {
    let book = umya_spreadsheet::new_file();
    let bytes = replace_sheet_xml(write(&book), |xml| {
        let start = xml.find("<pageMargins ").unwrap();
        xml.insert_str(
            start,
            &format!(r#"<conditionalFormatting sqref="A1:A10">{CF_RULE}</conditionalFormatting>"#),
        );
    });

    let book = read(bytes);
    assert_icon_set(&book);

    let bytes = write(&book);
    let xml = sheet_xml(&bytes);
    assert!(xml.contains(CF_RULE), "{xml}");
    assert!(!xml.contains("<dataBar"), "{xml}");

    assert_icon_set(&read(bytes));
}

#[test]
fn icon_set_from_api_is_written_as_icon_set() {
    let mut icon_set = IconSet::default();
    for val in ["0", "33", "67"] {
        let mut cfvo = ConditionalFormatValueObject::default();
        cfvo.set_type(ConditionalFormatValueObjectValues::Percent)
            .set_val(val);
        icon_set.add_cfvo_collection(cfvo);
    }
    let mut rule = ConditionalFormattingRule::default();
    rule.set_type(ConditionalFormatValues::IconSet)
        .set_priority(1)
        .set_icon_set(icon_set);
    let mut group = ConditionalFormatting::default();
    group.sequence_of_references_mut().set_sqref("A1:A10");
    group.add_conditional_collection(rule);

    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0)
        .unwrap()
        .add_conditional_formatting_collection(group);

    let bytes = write(&book);
    let xml = sheet_xml(&bytes);
    assert!(xml.contains(CF_RULE), "{xml}");
    assert!(!xml.contains("<dataBar"), "{xml}");

    assert_icon_set(&read(bytes));
}
