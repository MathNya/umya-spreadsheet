//! The options and the even and first page headers and footers of
//! `headerFooter` must survive reading and saving a workbook.
use std::io::{
    Cursor,
    Read,
    Write,
};

use umya_spreadsheet::{
    HeaderFooter,
    Workbook,
    reader,
    writer,
};

const SHEET_XML: &str = "xl/worksheets/sheet1.xml";

fn write(book: &Workbook) -> Vec<u8> {
    let mut out = Vec::new();
    writer::xlsx::write_writer(book, &mut out).unwrap();
    out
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

fn header_footer_xml(xml: &str) -> Option<String> {
    let start = xml.find("<headerFooter")?;
    let rest = &xml[start..];
    let end = match (rest.find("/>"), rest.find("</headerFooter>")) {
        (Some(empty), Some(close)) if close < empty => close + "</headerFooter>".len(),
        (Some(empty), _) => empty + 2,
        (None, Some(close)) => close + "</headerFooter>".len(),
        (None, None) => panic!("{xml}"),
    };
    Some(rest[..end].to_string())
}

/// Saves a new workbook and puts `header_footer` in its first sheet, right
/// after `pageMargins`.
fn book_with_header_footer(header_footer: &str) -> Vec<u8> {
    let book = umya_spreadsheet::new_file();
    replace_sheet_xml(write(&book), |xml| {
        assert!(header_footer_xml(xml).is_none(), "{xml}");
        let start = xml.find("<pageMargins ").unwrap();
        let end = start + xml[start..].find("/>").unwrap() + 2;
        xml.insert_str(end, header_footer);
    })
}

fn first_header_footer(book: &Workbook) -> &HeaderFooter {
    book.sheet(0).unwrap().header_footer()
}

const HEADER_FOOTER: &str = concat!(
    r#"<headerFooter differentOddEven="1" differentFirst="1" scaleWithDoc="0" alignWithMargins="0">"#,
    "<oddHeader>&amp;COdd page</oddHeader>",
    "<oddFooter>&amp;RPage &amp;P</oddFooter>",
    "<evenHeader>&amp;CEven page</evenHeader>",
    "<evenFooter>&amp;LPage &amp;P</evenFooter>",
    "<firstHeader>&amp;CCover</firstHeader>",
    "<firstFooter>&amp;CConfidential</firstFooter>",
    "</headerFooter>",
);

fn assert_header_footer(header_footer: &HeaderFooter) {
    assert!(header_footer.different_odd_even());
    assert!(header_footer.different_first());
    assert!(!header_footer.scale_with_doc());
    assert!(!header_footer.align_with_margins());
    assert_eq!(header_footer.odd_header().value(), "&COdd page");
    assert_eq!(header_footer.odd_footer().value(), "&RPage &P");
    assert_eq!(header_footer.even_header().value(), "&CEven page");
    assert_eq!(header_footer.even_footer().value(), "&LPage &P");
    assert_eq!(header_footer.first_header().value(), "&CCover");
    assert_eq!(header_footer.first_footer().value(), "&CConfidential");
}

#[test]
fn header_footer_is_read() {
    let bytes = book_with_header_footer(HEADER_FOOTER);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    assert_header_footer(first_header_footer(&book));
}

#[test]
fn header_footer_is_written_back() {
    let bytes = book_with_header_footer(HEADER_FOOTER);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let header_footer = header_footer_xml(&sheet_xml(&write(&book)));
    assert_eq!(header_footer.as_deref(), Some(HEADER_FOOTER));

    let book = reader::xlsx::read_reader(Cursor::new(write(&book)), true).unwrap();
    assert_header_footer(first_header_footer(&book));
}

#[test]
fn missing_attributes_use_defaults() {
    let element = "<headerFooter><oddHeader>&amp;CTitle</oddHeader></headerFooter>";
    let bytes = book_with_header_footer(element);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let header_footer = first_header_footer(&book);
    assert!(!header_footer.different_odd_even());
    assert!(!header_footer.different_first());
    assert!(header_footer.scale_with_doc());
    assert!(header_footer.align_with_margins());
    assert_eq!(header_footer.even_header().value(), "");
    assert_eq!(header_footer.first_footer().value(), "");

    let header_footer = header_footer_xml(&sheet_xml(&write(&book)));
    assert_eq!(header_footer.as_deref(), Some(element));
}

#[test]
fn attributes_only_header_footer_is_written() {
    let element = r#"<headerFooter alignWithMargins="0"/>"#;
    let bytes = book_with_header_footer(element);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    assert!(!first_header_footer(&book).align_with_margins());
    let header_footer = header_footer_xml(&sheet_xml(&write(&book)));
    assert_eq!(header_footer.as_deref(), Some(element));
}

#[test]
fn header_footer_can_be_set() {
    let mut book = umya_spreadsheet::new_file();
    let header_footer = book.sheet_mut(0).unwrap().header_footer_mut();
    header_footer.set_different_first(true);
    header_footer.first_header_mut().set_value("&CCover");
    header_footer.odd_header_mut().set_value("&CReport");
    let header_footer = header_footer_xml(&sheet_xml(&write(&book)));
    assert_eq!(
        header_footer.as_deref(),
        Some(concat!(
            r#"<headerFooter differentFirst="1">"#,
            "<oddHeader>&amp;CReport</oddHeader>",
            "<firstHeader>&amp;CCover</firstHeader>",
            "</headerFooter>",
        ))
    );
}

#[test]
fn new_workbook_has_no_header_footer() {
    let header_footer = header_footer_xml(&sheet_xml(&write(&umya_spreadsheet::new_file())));
    assert_eq!(header_footer, None);
}
