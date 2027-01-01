use quick_xml::{
    Reader,
    events::Event,
};

use super::{
    XlsxError,
    driver::get_attribute_value,
};
use crate::{
    XlsxErrorContext as _,
    structs::{
        ShowColumn,
        ShowStripes,
        Table,
        TableColumn,
        TableStyleInfo,
        Worksheet,
        raw::RawFile,
    },
};

pub(crate) fn read(worksheet: &mut Worksheet, table_file: &RawFile) -> Result<(), XlsxError> {
    let data = std::io::Cursor::new(table_file.file_data());
    let mut reader = Reader::from_reader(data);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut table = Table::default();
    let mut table_column = TableColumn::default();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) => match e.name().into_inner() {
                b"tableColumn" => {
                    table_column = TableColumn::default();
                    for attr in e.attributes().with_checks(false).flatten() {
                        match attr.key.0 {
                            b"name" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_name(attr_val);
                            }
                            b"totalsRowLabel" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_label_str(&attr_val);
                            }
                            b"totalsRowFunction" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_function_str(&attr_val);
                            }
                            _ => {}
                        }
                    }
                    // add column to table (if it has a name)
                    if !table_column.name().is_empty() {
                        table.add_column(table_column);
                        table_column = TableColumn::default();
                    }
                }
                b"tableStyleInfo" => {
                    let mut name = String::new();
                    let mut show_first_col = ShowColumn::Hide;
                    let mut show_last_col = ShowColumn::Hide;
                    let mut show_row_stripes = ShowStripes::Hide;
                    let mut show_col_stripes = ShowStripes::Hide;
                    for attr in e.attributes().with_checks(false).flatten() {
                        let attr_val = get_attribute_value(&attr)?;
                        match attr.key.0 {
                            b"name" => {
                                name = attr_val;
                            }
                            b"showFirstColumn" => {
                                if attr_val == "1" {
                                    show_first_col = ShowColumn::Show;
                                }
                            }
                            b"showLastColumn" => {
                                if attr_val == "1" {
                                    show_last_col = ShowColumn::Show;
                                }
                            }
                            b"showRowStripes" => {
                                if attr_val == "1" {
                                    show_row_stripes = ShowStripes::Show;
                                }
                            }
                            b"showColumnStripes" => {
                                if attr_val == "1" {
                                    show_col_stripes = ShowStripes::Show;
                                }
                            }
                            _ => {}
                        }
                    }
                    table.set_style_info(Some(TableStyleInfo::new(
                        &name,
                        show_first_col,
                        show_last_col,
                        show_row_stripes,
                        show_col_stripes,
                    )));
                }
                b"autoFilter" => {
                    table
                        .auto_filter_mut()
                        .set_attributes(&mut reader, e, true)?;
                }
                _ => (),
            },
            Ok(Event::Start(ref e)) => match e.name().into_inner() {
                b"calculatedColumnFormula" => {
                    let mut buf = Vec::new();
                    let text = reader.read_text_into(e.name(), &mut buf).unwrap();
                    table_column.set_calculated_column_formula(
                        crate::helper::utils::unescape_xml_text(&text)
                            .context("failed to unescape `calculatedColumnFormula`")?,
                    );
                }
                b"table" => {
                    for attr in e.attributes().with_checks(false).flatten() {
                        let attr_val = get_attribute_value(&attr)?;
                        match attr.key.0 {
                            b"displayName" => {
                                table.set_display_name(&attr_val);
                            }
                            b"name" => {
                                table.set_name(&attr_val);
                            }
                            b"ref" => {
                                let area_coords: Vec<&str> = attr_val.split(':').collect();
                                if area_coords.len() == 2 {
                                    table.set_area((area_coords[0], area_coords[1]));
                                }
                            }
                            b"headerRowCount" => {
                                if let Ok(count) = attr_val.trim().parse() {
                                    table.set_header_row_count(count);
                                }
                            }
                            b"totalsRowShown" => {
                                table.set_totals_row_shown_str(&attr_val);
                            }
                            b"totalsRowCount" => {
                                table.set_totals_row_count_str(&attr_val);
                            }
                            _ => {}
                        }
                    }
                }
                b"tableColumn" => {
                    table_column = TableColumn::default();
                    for attr in e.attributes().with_checks(false).flatten() {
                        match attr.key.0 {
                            b"name" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_name(attr_val);
                            }
                            b"totalsRowLabel" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_label_str(&attr_val);
                            }
                            b"totalsRowFunction" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_function_str(&attr_val);
                            }
                            _ => {}
                        }
                    }
                }
                b"autoFilter" => {
                    table
                        .auto_filter_mut()
                        .set_attributes(&mut reader, e, false)?;
                }
                _ => (),
            },
            Ok(Event::End(ref e)) => {
                if e.name().into_inner() == b"tableColumn" {
                    // add column to table (if it has a name)
                    if !table_column.name().is_empty() {
                        table.add_column(table_column);
                        table_column = TableColumn::default();
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(e.into()),
            _ => (),
        }
        buf.clear();
    }
    // add the table to the sheet (if a few sanity checks pass)
    if table.is_ok() {
        worksheet.add_table(table);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{
        Cursor,
        Read,
    };

    use super::*;
    use crate::writer;

    #[test]
    fn headerless_table_stays_headerless() {
        let mut file = RawFile::default();
        file.set_file_data(
            br#"<table id="1" name="Fruit" displayName="Fruit" ref="B4:B7" headerRowCount="0">
                <tableColumns count="1"><tableColumn id="1" name="Column1"/></tableColumns>
            </table>"#,
        );
        let mut book = crate::new_file();
        read(book.sheet_mut(0).unwrap(), &file).unwrap();

        let mut out = Vec::new();
        writer::xlsx::write_writer(&book, &mut out).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(out)).unwrap();
        let mut xml = String::new();
        archive
            .by_name("xl/tables/table1.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert!(xml.contains(r#"headerRowCount="0""#), "{xml}");
    }
}
