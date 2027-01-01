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

const SHEET: &str = "xl/worksheets/sheet1.xml";

fn save(book: &Workbook) -> Vec<u8> {
    let mut bytes = Vec::new();
    writer::xlsx::write_writer(book, &mut bytes).unwrap();
    bytes
}

fn sheet_xml(bytes: &[u8]) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(SHEET)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn read_with_columns(columns: &str) -> Workbook {
    let mut book = umya_spreadsheet::new_file();
    let sheet = book.sheet_mut(0).unwrap();
    sheet.set_auto_filter("B1:D4");
    for (cell, value) in [
        ("B1", "Region"),
        ("B2", "East"),
        ("B3", "West"),
        ("B4", "South"),
    ] {
        sheet.cell_mut(cell).set_value(value);
    }
    sheet.row_dimension_mut(3).set_hidden(true);

    let bytes = save(&book);
    let xml = sheet_xml(&bytes);
    let patched = xml.replace(
        r#"<autoFilter ref="B1:D4"/>"#,
        &format!(r#"<autoFilter ref="B1:D4">{columns}</autoFilter>"#),
    );
    assert_ne!(xml, patched);
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let entry = archive.by_index(i).unwrap();
        if entry.name().unwrap() == SHEET {
            out.start_file(SHEET, SimpleFileOptions::default()).unwrap();
            out.write_all(patched.as_bytes()).unwrap();
        } else {
            out.raw_copy_file(entry).unwrap();
        }
    }
    reader::xlsx::read_reader(Cursor::new(out.finish().unwrap().into_inner()), true).unwrap()
}

#[test]
fn keeps_selected_values_after_editing_a_cell() {
    let columns = concat!(
        r#"<filterColumn colId="0"><filters><filter val="East"/>"#,
        r#"<filter val="South"/></filters></filterColumn>"#,
    );
    let mut book = read_with_columns(columns);
    book.sheet_mut(0).unwrap().cell_mut("A1").set_value("Sales");
    let bytes = save(&book);
    assert!(sheet_xml(&bytes).contains(columns));
    let saved = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    assert!(saved.sheet(0).unwrap().row_dimension(3).unwrap().hidden());
}

#[test]
fn criteria_follow_their_columns_on_insert_and_remove() {
    let choices = concat!(
        r#"<filters blank="1"><filter val="A&amp;B&#10;&#13;&#9;West"/>"#,
        r#"<dateGroupItem year="2026" dateTimeGrouping="year"/></filters>"#,
    );
    let comparisons = concat!(
        r#"<customFilters and="1"><customFilter operator="greaterThan" val="3000"/>"#,
        r#"<customFilter operator="lessThan" val="8000"/></customFilters>"#,
    );
    let mut book = read_with_columns(&format!(
        r#"<filterColumn colId="0">{choices}</filterColumn>
           <filterColumn colId="1" hiddenButton="1"/>
           <filterColumn colId="2">{comparisons}</filterColumn>"#,
    ));
    let sheet = book.sheet_mut(0).unwrap();
    sheet.auto_filter_mut().unwrap().filter_columns_mut()[0].set_hidden_button(true);
    sheet.insert_new_column("C", 1);
    let xml = sheet_xml(&save(&book));
    assert!(xml.contains(&format!(
        r#"<filterColumn colId="0" hiddenButton="1">{choices}"#
    )));
    assert!(xml.contains(r#"<filterColumn colId="2" hiddenButton="1"/>"#));
    assert!(xml.contains(&format!(r#"<filterColumn colId="3">{comparisons}"#)));

    let sheet = book.sheet_mut(0).unwrap();
    sheet.remove_column("D", 1);
    sheet.remove_column("B", 1);
    let xml = sheet_xml(&save(&book));
    assert!(!xml.contains("hiddenButton"));
    assert!(!xml.contains("<filters"));
    assert!(xml.contains(&format!(r#"<filterColumn colId="1">{comparisons}"#)));
}

#[test]
fn blank_only_filter_preserves_values_in_the_next_column() {
    let blank = r#"<filterColumn colId="0"><filters blank="1"/></filterColumn>"#;
    let book = read_with_columns(&format!(
        r#"{blank}<filterColumn colId="1"><filters><filter val="East"></filter>
           <filter val="South"/></filters></filterColumn>"#,
    ));
    let xml = sheet_xml(&save(&book));
    assert!(xml.contains(blank));
    assert!(xml.contains(concat!(
        r#"<filterColumn colId="1"><filters><filter val="East"/>"#,
        r#"<filter val="South"/></filters></filterColumn>"#,
    )));
}
