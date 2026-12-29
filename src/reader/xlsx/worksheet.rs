use std::{
    collections::HashMap,
    fs::File,
    io,
};

use quick_xml::{
    Reader,
    events::Event,
};

use super::{
    XlsxError,
    driver::{
        get_attribute,
        get_attribute_value,
        try_xml_read_loop,
        zip_by_name,
    },
};
use crate::{
    AutoFilter,
    XlsxErrorKind,
    helper::{
        coordinate::{
            CellCoordinates,
            index_from_coordinate,
        },
        formula::FormulaToken,
    },
    structs::{
        Cell,
        Cells,
        Columns,
        ConditionalFormatting,
        DataValidations,
        Hyperlink,
        OleObjects,
        Row,
        SharedStringTable,
        SheetProtection,
        Stylesheet,
        Worksheet,
        office2010::excel::DataValidations as DataValidations2010,
        raw::{
            RawRelationships,
            RawWorksheet,
        },
    },
};

/// Returns the relationship id of the drawing that only the header and footer
/// use.
pub(crate) fn read(
    worksheet: &mut Worksheet,
    raw_data_of_worksheet: &RawWorksheet,
    shared_string_table: &SharedStringTable,
    stylesheet: &Stylesheet,
) -> Result<Option<String>, XlsxError> {
    if let Some(source_file) = raw_data_of_worksheet.worksheet_file().source_file()
        && !raw_data_of_worksheet.worksheet_file().has_file_data()
    {
        let file = File::open(source_file)?;
        let mut archive = zip::read::ZipArchive::new(file)?;
        let source = zip_by_name(
            &mut archive,
            raw_data_of_worksheet.worksheet_file().file_target(),
        )?;
        let reader = io::BufReader::new(source);
        return read_from_reader(
            worksheet,
            reader,
            raw_data_of_worksheet,
            shared_string_table,
            stylesheet,
        );
    }

    let data = io::Cursor::new(raw_data_of_worksheet.worksheet_file().file_data());
    read_from_reader(
        worksheet,
        data,
        raw_data_of_worksheet,
        shared_string_table,
        stylesheet,
    )
}

fn read_from_reader<R: io::BufRead>(
    worksheet: &mut Worksheet,
    data: R,
    raw_data_of_worksheet: &RawWorksheet,
    shared_string_table: &SharedStringTable,
    stylesheet: &Stylesheet,
) -> Result<Option<String>, XlsxError> {
    let mut reader = Reader::from_reader(
        super::worksheet_namespace::WorksheetNamespaceReader::new(data),
    );
    reader.config_mut().trim_text(true);
    let mut formula_shared_list: HashMap<u32, (String, Vec<FormulaToken>)> = HashMap::new();
    let mut legacy_drawing = None;
    let mut legacy_drawing_hf = None;
    try_xml_read_loop!(
        reader,
        Event::Start(ref e) => match e.name().into_inner() {
            b"sheetPr" => {
                for a in e.attributes().with_checks(false) {
                    match a {
                        Ok(ref attr) if attr.key.0 == b"codeName" => {
                            worksheet.set_code_name(get_attribute_value(attr)?);
                        }
                        Ok(_) | Err(_) => {}
                    }
                }
            }
            b"sheetViews" => {
                worksheet
                    .sheet_views_mut()
                    .set_attributes(&mut reader, e);
            }
            b"sheetFormatPr" => {
                worksheet
                    .sheet_format_properties_mut()
                    .set_attributes(&mut reader, e);
            }
            b"selection" => {
                for a in e.attributes().with_checks(false) {
                    match a {
                        Ok(ref attr) if attr.key.0 == b"activeCell" => {
                            worksheet.set_active_cell(get_attribute_value(attr)?);
                        }
                        Ok(_) | Err(_) => {}
                    }
                }
            }
            b"row" => {
                let mut obj = Row::default();
                obj.set_attributes(
                    &mut reader,
                    e,
                    worksheet.cells_crate_mut(),
                    shared_string_table,
                    stylesheet,
                    &mut formula_shared_list,
                    false,
                )?;
                worksheet.set_row_dimension(obj);
            }
            b"autoFilter" => {
                let mut obj = AutoFilter::default();
                obj.set_attributes(&mut reader, e, false);
                worksheet.set_auto_filter_obj(obj);
            }
            b"customSheetViews" => {
                // A custom sheet view carries its own autoFilter (and
                // selection), which belongs to that view rather than to the
                // worksheet. Skip the whole subtree so it cannot replace
                // the worksheet autoFilter read above.
                let mut depth = 1usize;
                try_xml_read_loop!(
                    reader,
                    Event::Start(ref e) => {
                        if e.name().into_inner() == b"customSheetViews" {
                            depth += 1;
                        }
                    },
                    Event::End(ref e) => {
                        if e.name().into_inner() == b"customSheetViews" {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    },
                    Event::Eof => break
                );
            }
            b"cols" => {
                let mut obj = Columns::default();
                obj.set_attributes(&mut reader, e, stylesheet);
                worksheet.set_column_dimensions_crate(obj);
            }
            b"mergeCells" => {
                worksheet
                    .merge_cells_crate_mut()
                    .set_attributes(&mut reader, e);
            }
            b"conditionalFormatting" => {
                let mut obj = ConditionalFormatting::default();
                obj.set_attributes(&mut reader, e, stylesheet.differential_formats())?;
                worksheet.add_conditional_formatting_collection(obj);
            }
            b"dataValidations" => {
                let mut obj = DataValidations::default();
                obj.set_attributes(&mut reader, e)?;
                worksheet.set_data_validations(obj);
            }
            b"x14:dataValidations" => {
                let mut obj = DataValidations2010::default();
                obj.set_attributes(&mut reader, e)?;
                worksheet.set_data_validations_2010(obj);
            }
            b"oleObjects" => {
                let mut obj = OleObjects::default();
                let relationships = raw_data_of_worksheet.worksheet_relationships().ok_or_else(|| {
                    XlsxError::with_message(
                        XlsxErrorKind::NotFound,
                        "worksheet relationships for oleObjects",
                    )
                })?;
                obj.set_attributes(&mut reader, e, relationships)?;
                worksheet.set_ole_objects(obj);
            }
            b"headerFooter" => {
                worksheet
                    .header_footer_mut()
                    .set_attributes(&mut reader, e, false)?;
            }
            b"rowBreaks" => {
                worksheet
                    .row_breaks_mut()
                    .set_attributes(&mut reader, e);
            }
            b"colBreaks" => {
                worksheet
                    .column_breaks_mut()
                    .set_attributes(&mut reader, e);
            }
            b"legacyDrawing" => {
                legacy_drawing = get_relationship_id(e).or(legacy_drawing);
            }
            b"legacyDrawingHF" => {
                legacy_drawing_hf = get_relationship_id(e).or(legacy_drawing_hf);
            }
            _ => (),
        },
        Event::Empty(ref e) => match e.name().into_inner() {
            b"sheetPr" => {
                for a in e.attributes().with_checks(false) {
                    match a {
                        Ok(ref attr) if attr.key.0 == b"codeName" => {
                            worksheet.set_code_name(get_attribute_value(attr)?);
                        }
                        Ok(_) | Err(_) => {}
                    }
                }
            }
            b"tabColor" => {
                worksheet
                    .tab_color_mut()
                    .set_attributes(&mut reader, e, true);
            }
            b"pageSetUpPr" => {
                if let Some(v) = get_attribute(e, b"fitToPage") {
                    worksheet.page_setup_mut().set_fit_to_page_str(&v);
                }
            }
            b"sheetFormatPr" => {
                worksheet
                    .sheet_format_properties_mut()
                    .set_attributes(&mut reader, e);
            }
            b"selection" => {
                for a in e.attributes().with_checks(false) {
                    match a {
                        Ok(ref attr) if attr.key.0 == b"activeCell" => {
                            worksheet.set_active_cell(get_attribute_value(attr)?);
                        }
                        Ok(_) | Err(_) => {}
                    }
                }
            }
            b"row" => {
                let mut obj = Row::default();
                obj.set_attributes(
                    &mut reader,
                    e,
                    worksheet.cells_crate_mut(),
                    shared_string_table,
                    stylesheet,
                    &mut formula_shared_list,
                    true,
                )?;
                worksheet.set_row_dimension(obj);
            }
            b"autoFilter" => {
                let mut obj = AutoFilter::default();
                obj.set_attributes(&mut reader, e, true);
                worksheet.set_auto_filter_obj(obj);
            }
            b"pageMargins" => {
                worksheet
                    .page_margins_mut()
                    .set_attributes(&mut reader, e);
            }
            b"hyperlink" => {
                if let Some((coor, hyperlink)) = get_hyperlink(
                    e,
                    raw_data_of_worksheet.worksheet_relationships()
                ) {
                    worksheet.cell_mut(coor).set_hyperlink(hyperlink);
                }
            }
            b"printOptions" => {
                worksheet
                    .print_options_mut()
                    .set_attributes(&mut reader, e);
            }
            b"pageSetup" => {
                worksheet.page_setup_mut().set_attributes(
                    &mut reader,
                    e,
                    raw_data_of_worksheet.worksheet_relationships(),
                );
            }
            b"headerFooter" => {
                worksheet
                    .header_footer_mut()
                    .set_attributes(&mut reader, e, true)?;
            }
            b"legacyDrawing" => {
                legacy_drawing = get_relationship_id(e).or(legacy_drawing);
            }
            b"legacyDrawingHF" => {
                legacy_drawing_hf = get_relationship_id(e).or(legacy_drawing_hf);
            }
            b"sheetProtection" => {
                let mut obj = SheetProtection::default();
                obj.set_attributes(
                    &mut reader,
                    e,
                );
                worksheet.set_sheet_protection(obj);
            }
            _ => (),
        },
        Event::Eof => break,
    );

    if let Some(r_id) = &legacy_drawing_hf {
        worksheet
            .header_footer_mut()
            .set_vml_drawing(r_id, raw_data_of_worksheet);
    }

    Ok(legacy_drawing_hf.filter(|r_id| legacy_drawing.as_ref() != Some(r_id)))
}

/// Returns `r:id`, or `None` if it is missing or broken.
fn get_relationship_id(e: &quick_xml::events::BytesStart<'_>) -> Option<String> {
    e.attributes()
        .with_checks(false)
        .flatten()
        .find(|attr| attr.key.local_name().as_ref() == b"id")
        .and_then(|attr| get_attribute_value(&attr).ok())
}

pub(crate) fn read_lite(
    raw_data_of_worksheet: &RawWorksheet,
    shared_string_table: &SharedStringTable,
    stylesheet: &Stylesheet,
) -> Result<Cells, XlsxError> {
    if let Some(source_file) = raw_data_of_worksheet.worksheet_file().source_file()
        && !raw_data_of_worksheet.worksheet_file().has_file_data()
    {
        let file = File::open(source_file)?;
        let mut archive = zip::read::ZipArchive::new(file)?;
        let source = zip_by_name(
            &mut archive,
            raw_data_of_worksheet.worksheet_file().file_target(),
        )?;
        let reader = io::BufReader::new(source);
        return read_lite_from_reader(reader, shared_string_table, stylesheet);
    }

    let data = io::Cursor::new(raw_data_of_worksheet.worksheet_file().file_data());
    read_lite_from_reader(data, shared_string_table, stylesheet)
}

fn read_lite_from_reader<R: io::BufRead>(
    data: R,
    shared_string_table: &SharedStringTable,
    stylesheet: &Stylesheet,
) -> Result<Cells, XlsxError> {
    let mut reader = Reader::from_reader(
        super::worksheet_namespace::WorksheetNamespaceReader::new(data),
    );
    reader.config_mut().trim_text(true);

    let mut cells = Cells::default();
    let mut formula_shared_list: HashMap<u32, (String, Vec<FormulaToken>)> = HashMap::new();
    try_xml_read_loop!(
        reader,
        Event::Start(ref e) => {
            if e.name().into_inner() == b"row" {
                let mut obj = Row::default();
                obj.set_attributes(
                    &mut reader,
                    e,
                    &mut cells,
                    shared_string_table,
                    stylesheet,
                    &mut formula_shared_list,
                    false,
                )?;
            }
        },
        Event::Empty(ref e) => {
            if e.name().into_inner() == b"row" {
                let mut obj = Row::default();
                obj.set_attributes(
                    &mut reader,
                    e,
                    &mut cells,
                    shared_string_table,
                    stylesheet,
                    &mut formula_shared_list,
                    true,
                )?;
            }
        },
        Event::Eof => break,
    );

    Ok(cells)
}

pub(crate) fn read_cells_stream<F>(
    raw_data_of_worksheet: &RawWorksheet,
    shared_string_table: &SharedStringTable,
    stylesheet: &Stylesheet,
    callback: F,
) -> Result<(), XlsxError>
where
    F: FnMut(&Cell),
{
    if let Some(source_file) = raw_data_of_worksheet.worksheet_file().source_file()
        && !raw_data_of_worksheet.worksheet_file().has_file_data()
    {
        let file = File::open(source_file)?;
        let mut archive = zip::read::ZipArchive::new(file)?;
        let source = zip_by_name(
            &mut archive,
            raw_data_of_worksheet.worksheet_file().file_target(),
        )?;
        let reader = io::BufReader::new(source);
        return read_cells_stream_from_reader(reader, shared_string_table, stylesheet, callback);
    }

    let data = io::Cursor::new(raw_data_of_worksheet.worksheet_file().file_data());
    read_cells_stream_from_reader(data, shared_string_table, stylesheet, callback)
}

fn read_cells_stream_from_reader<R, F>(
    data: R,
    shared_string_table: &SharedStringTable,
    stylesheet: &Stylesheet,
    mut callback: F,
) -> Result<(), XlsxError>
where
    R: io::BufRead,
    F: FnMut(&Cell),
{
    let mut reader = Reader::from_reader(
        super::worksheet_namespace::WorksheetNamespaceReader::new(data),
    );
    reader.config_mut().trim_text(true);
    let mut formula_shared_list: HashMap<u32, (String, Vec<FormulaToken>)> = HashMap::new();

    try_xml_read_loop!(
        reader,
        Event::Start(ref e) => {
            if e.name().into_inner() == b"row" {
                read_row_cells_stream(
                    &mut reader,
                    shared_string_table,
                    stylesheet,
                    &mut formula_shared_list,
                    &mut callback,
                )?;
            }
        },
        Event::Eof => break,
    );

    Ok(())
}

fn read_row_cells_stream<R, F>(
    reader: &mut Reader<R>,
    shared_string_table: &SharedStringTable,
    stylesheet: &Stylesheet,
    formula_shared_list: &mut HashMap<u32, (String, Vec<FormulaToken>)>,
    callback: &mut F,
) -> Result<(), XlsxError>
where
    R: io::BufRead,
    F: FnMut(&Cell),
{
    try_xml_read_loop!(
        reader,
        Event::Empty(ref e) => {
            if e.name().into_inner() == b"c" {
                let mut obj = Cell::default();
                obj.set_attributes(
                    reader,
                    e,
                    shared_string_table,
                    stylesheet,
                    true,
                    formula_shared_list,
                )?;
                callback(&obj);
            }
        },
        Event::Start(ref e) => {
            if e.name().into_inner() == b"c" {
                let mut obj = Cell::default();
                obj.set_attributes(
                    reader,
                    e,
                    shared_string_table,
                    stylesheet,
                    false,
                    formula_shared_list,
                )?;
                callback(&obj);
            }
        },
        Event::End(ref e) => {
            if e.name().into_inner() == b"row" {
                return Ok(());
            }
        },
        Event::Eof => {
            return Err(XlsxError::with_message(
                XlsxErrorKind::Xml,
                "could not find row end element",
            ));
        }
    );
}

/// Reads a hyperlink and the cell it belongs to. `ref` can be a range, such as
/// the area of a merged cell, so the hyperlink is kept on its top-left cell. A
/// hyperlink without a cell reference is skipped.
fn get_hyperlink(
    e: &quick_xml::events::BytesStart<'_>,
    raw_relationships: Option<&RawRelationships>,
) -> Option<(CellCoordinates, Hyperlink)> {
    let mut hyperlink = Hyperlink::default();

    let reference = get_attribute(e, b"ref").unwrap_or_default().to_uppercase();
    let top_left = reference.split(':').next().unwrap_or_default();
    let (Some(col), Some(row), ..) = index_from_coordinate(top_left) else {
        return None;
    };
    if let Some(value) = get_attribute(e, b"location") {
        hyperlink.set_url(value);
        hyperlink.set_location(true);
    }
    if let Some(value) = get_attribute(e, b"tooltip") {
        hyperlink.set_tooltip(value);
    }
    if let Some(v) = get_attribute(e, b"r:id") {
        // A dangling r:id (no relationship, or no relationships part at all)
        // leaves the hyperlink without a URL instead of aborting the read.
        if let Some(relationship) =
            raw_relationships.and_then(|rels| rels.find_relationship_by_rid(&v))
        {
            let mut url = relationship.target().to_string();
            // `location` is the part after `#`. Some files repeat it here.
            let fragment = format!("#{}", hyperlink.url());
            if !hyperlink.url().is_empty() && !url.ends_with(&fragment) {
                url.push_str(&fragment);
            }
            hyperlink.set_url(url).set_location(false);
        }
    }
    Some(((col, row).into(), hyperlink))
}
