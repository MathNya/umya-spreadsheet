//! A chart on a sheet whose name has an apostrophe used to panic on write, and
//! an `&` or `<` in the name was written to the chart part without escaping.

use std::io::{
    Cursor,
    Read,
};

use umya_spreadsheet::{
    Chart,
    ChartType,
    Workbook,
    drawing::spreadsheet::MarkerType,
    new_file,
    reader,
    writer,
};

/// Writes a book with a line chart on its only sheet and returns the bytes.
fn write_chart_on_sheet(sheet_name: &str, area: &str) -> Vec<u8> {
    let mut book = new_file();
    let sheet = book.sheet_mut(0).unwrap();
    sheet.set_name(sheet_name);
    sheet.cell_mut("A1").set_value_number(1);
    sheet.cell_mut("A2").set_value_number(2);

    let mut from_marker = MarkerType::default();
    let mut to_marker = MarkerType::default();
    from_marker.set_coordinate("C1");
    to_marker.set_coordinate("H10");
    let mut chart = Chart::default();
    chart.new_chart(&ChartType::LineChart, from_marker, to_marker, vec![area]);
    book.sheet_mut(0).unwrap().add_chart(chart);

    write(&book)
}

fn write(book: &Workbook) -> Vec<u8> {
    let mut out = Vec::new();
    writer::xlsx::write_writer(book, &mut out).unwrap();
    out
}

fn chart_xml(xlsx: Vec<u8>) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(xlsx)).unwrap();
    let mut xml = String::new();
    zip.by_name("xl/charts/chart1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn chart_on_sheet_with_apostrophe_writes() {
    write_chart_on_sheet("O'Brien", "'O''Brien'!$A$1:$A$2");
}

#[test]
fn chart_on_sheet_with_xml_characters_is_escaped() {
    let cases = [
        ("R&D", "'R&D'!$A$1:$A$2", "<c:f>'R&amp;D'!$A$1:$A$2</c:f>"),
        (
            "<2026>",
            "'<2026>'!$A$1:$A$2",
            "<c:f>'&lt;2026&gt;'!$A$1:$A$2</c:f>",
        ),
        (
            "Tom & O'Brien",
            "'Tom & O''Brien'!$A$1:$A$2",
            "<c:f>'Tom &amp; O''Brien'!$A$1:$A$2</c:f>",
        ),
    ];
    for (sheet_name, area, expected) in cases {
        let xlsx = write_chart_on_sheet(sheet_name, area);
        let xml = chart_xml(xlsx.clone());
        assert!(xml.contains(expected), "{xml}");

        // The same reference has to come out of a second save.
        let book = reader::xlsx::read_reader(Cursor::new(xlsx), true).unwrap();
        assert_eq!(chart_xml(write(&book)), xml);
    }
}
