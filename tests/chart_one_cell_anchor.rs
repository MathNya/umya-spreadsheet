//! A chart in a oneCellAnchor (as openpyxl writes it) used to be dropped.

use std::io::{
    Cursor,
    Read,
};

use umya_spreadsheet::{
    reader,
    writer,
};
use zip::ZipArchive;

fn part(bytes: &[u8], name: &str) -> Option<String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(name)
        .ok()?
        .read_to_string(&mut xml)
        .unwrap();
    Some(xml)
}

#[test]
fn chart_in_one_cell_anchor_survives_roundtrip() {
    let book = reader::xlsx::read("./tests/test_files/issue_429.xlsx").unwrap();
    let charts = book.sheet(0).unwrap().chart_collection();
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0].coordinate(), "D2");
    assert!(charts[0].one_cell_anchor().is_some());

    let mut out = Vec::new();
    writer::xlsx::write_writer(&book, &mut out).unwrap();

    assert!(part(&out, "xl/charts/chart1.xml").is_some());
    let drawing = part(&out, "xl/drawings/drawing1.xml").unwrap();
    assert!(drawing.contains("<xdr:oneCellAnchor>"), "{drawing}");
    assert!(drawing.contains("<xdr:graphicFrame"), "{drawing}");
    assert!(!drawing.contains("<xdr:twoCellAnchor"), "{drawing}");

    let book = reader::xlsx::read_reader(Cursor::new(out), true).unwrap();
    let charts = book.sheet(0).unwrap().chart_collection();
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0].coordinate(), "D2");
}
