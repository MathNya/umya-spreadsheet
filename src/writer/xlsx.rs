use std::{
    collections::HashSet,
    fs,
    fs::File,
    io,
    io::Read,
    path::{
        Path,
        PathBuf,
    },
    sync::Arc,
};

use super::driver;
use crate::{
    XlsxError,
    helper::crypt::encrypt,
    structs::{
        Workbook,
        WriterManager,
    },
};

pub(crate) mod chart;
pub(crate) mod comment;
pub(crate) mod content_types;
pub(crate) mod doc_props_app;
pub(crate) mod doc_props_core;
pub(crate) mod doc_props_custom;
pub(crate) mod drawing;
pub(crate) mod drawing_rels;
pub(crate) mod embeddings;
pub(crate) mod jsa_project_bin;
pub(crate) mod person;
pub(crate) mod pivot_cache;
pub(crate) mod pivot_table;
pub(crate) mod printer_settings;
pub(crate) mod rels;
pub(crate) mod shared_strings;
pub(crate) mod sheet_metadata;
pub(crate) mod styles;
pub(crate) mod table;
pub(crate) mod theme;
pub(crate) mod threaded_comment;
pub(crate) mod vba_project_bin;
pub(crate) mod vml_drawing;
pub(crate) mod vml_drawing_rels;
pub(crate) mod workbook;
pub(crate) mod workbook_rels;
pub(crate) mod worksheet;
pub(crate) mod worksheet_rels;

fn write_zip_to_writer<W: io::Write + io::Seek>(
    wb: &Workbook,
    writer: W,
    is_light: bool,
) -> Result<(), XlsxError> {
    let arv = zip::ZipWriter::new(writer);
    let mut writer_manager = WriterManager::new(arv);
    {
        writer_manager.set_is_light(is_light);

        // Add docProps
        doc_props_app::write(wb, &mut writer_manager)?;
        doc_props_core::write(wb, &mut writer_manager)?;
        doc_props_custom::write(wb, &mut writer_manager)?;
        vba_project_bin::write(wb, &mut writer_manager)?;
        jsa_project_bin::write(wb, &mut writer_manager)?;
        sheet_metadata::write(wb, &mut writer_manager)?;
        rels::write(wb, &mut writer_manager)?;
        theme::write(wb.theme(), &mut writer_manager)?;
        person::write(wb, &mut writer_manager)?;

        let shared_string_table = wb.shared_string_table();
        let mut stylesheet = wb.stylesheet().clone();

        // Copied sheets can share part names across workbooks or retain the
        // original relationship ID within one workbook, even after loading.
        let source = Arc::downgrade(&shared_string_table);
        let mut sheet_ids = HashSet::new();
        let can_renumber = wb.sheet_collection_no_check().iter().all(|sheet| {
            (sheet.r_id().is_empty() || sheet_ids.insert(sheet.r_id()))
                && (sheet.is_deserialized() || sheet.raw_data_of_worksheet().belongs_to(&source))
        });

        // Process each worksheet
        wb.sheet_collection_no_check()
            .iter()
            .enumerate()
            .try_for_each(|(index, worksheet)| {
                let worksheet_no = index + 1;
                if worksheet.is_deserialized() {
                    worksheet::write(
                        worksheet_no.try_into().unwrap(),
                        worksheet,
                        &shared_string_table,
                        &mut stylesheet,
                        wb.has_macros(),
                        wb.has_sheet_metadata(),
                        &mut writer_manager,
                    )
                } else {
                    worksheet.raw_data_of_worksheet().write(
                        worksheet_no.try_into().unwrap(),
                        can_renumber,
                        &mut writer_manager,
                    )
                }
            })?;

        // Process objects associated with worksheets
        wb.sheet_collection_no_check()
            .iter()
            .enumerate()
            .try_for_each(|(index, worksheet)| {
                let worksheet_no = index + 1;
                if !worksheet.is_deserialized() {
                    return Ok(());
                }

                // Add charts
                let chart_no_list: Result<Vec<String>, XlsxError> = worksheet
                    .worksheet_drawing()
                    .chart_collection()
                    .iter()
                    .map(|chart| chart::write(chart.chart_space()?, wb, &mut writer_manager))
                    .collect();

                let chart_no_list = chart_no_list?;

                // Add drawing and its relationships
                let (drawing_no, rel_list) = drawing::write(worksheet, &mut writer_manager)?;
                drawing_rels::write(
                    worksheet,
                    &drawing_no,
                    &chart_no_list,
                    &rel_list,
                    &mut writer_manager,
                )?;

                // Add vml drawing and its relationships
                let (vml_drawing_no, rel_list) =
                    vml_drawing::write(worksheet, &mut writer_manager)?;
                vml_drawing_rels::write(
                    worksheet,
                    &vml_drawing_no,
                    &rel_list,
                    &mut writer_manager,
                )?;

                // Add vml drawing of the header and footer
                let vml_drawing_hf_no =
                    vml_drawing::write_header_footer(worksheet, &mut writer_manager)?;
                vml_drawing_rels::write_header_footer(
                    worksheet,
                    &vml_drawing_hf_no,
                    &mut writer_manager,
                )?;

                // Add comments
                let comment_no = comment::write(worksheet, &mut writer_manager)?;

                // Add threaded_comment
                let threaded_comment_no = threaded_comment::write(worksheet, &mut writer_manager)?;

                // Add ole_object and excel
                let (ole_object_no_list, excel_no_list) =
                    embeddings::write(worksheet, &mut writer_manager)?;

                // Add printer settings
                let printer_settings_no = worksheet
                    .page_setup()
                    .object_data()
                    .map_or_else(String::new, |_| {
                        printer_settings::write(worksheet, &mut writer_manager).unwrap_or_default()
                    });

                // Add tables
                let table_no_list = table::write(worksheet, &mut writer_manager)?;

                // Add pivot tables and caches
                let pivot_table_no_list = pivot_table::write(worksheet, &mut writer_manager)?;
                let pivot_cache_no_list = pivot_cache::write(worksheet, &mut writer_manager)?;

                // Add worksheet relationships
                worksheet_rels::write(
                    worksheet,
                    &worksheet_no.to_string(),
                    &drawing_no,
                    &vml_drawing_no,
                    &vml_drawing_hf_no,
                    &comment_no,
                    &threaded_comment_no,
                    &ole_object_no_list,
                    &excel_no_list,
                    &printer_settings_no,
                    &table_no_list,
                    &pivot_table_no_list,
                    &pivot_cache_no_list,
                    &mut writer_manager,
                )
            })?;

        // Finalize file list and add remaining components
        writer_manager.file_list_sort();
        shared_strings::write(&shared_string_table, &mut writer_manager)?;
        styles::write(&stylesheet, &mut writer_manager)?;
        workbook::write(wb, &mut writer_manager)?;

        let has_shared_string_table = shared_string_table.read().unwrap().has_value();
        workbook_rels::write(wb, has_shared_string_table, &mut writer_manager)?;
        content_types::write(wb, &mut writer_manager)?;
    }

    writer_manager.finish()?;
    Ok(())
}

fn make_buffer(wb: &Workbook, is_light: bool) -> Result<Vec<u8>, XlsxError> {
    let mut cursor = io::Cursor::new(Vec::new());
    write_zip_to_writer(wb, &mut cursor, is_light)?;
    Ok(cursor.into_inner())
}

/// write spreadsheet file to arbitrary writer.
/// # Arguments
/// * `wb` - Workbook structs object.
/// * `writer` - writer to write to.
/// # Return value
/// * `Result` - OK is void. Err is error message.
#[inline]
pub fn write_writer<W: io::Write>(wb: &Workbook, mut writer: W) -> Result<(), XlsxError> {
    let buffer = make_buffer(wb, false)?;
    writer.write_all(&buffer)?;
    Ok(())
}

/// write spreadsheet file to arbitrary writer.
/// # Arguments
/// * `wb` - Workbook structs object.
/// * `writer` - writer to write to.
/// # Return value
/// * `Result` - OK is void. Err is error message.
#[inline]
pub fn write_writer_light<W: io::Write>(wb: &Workbook, mut writer: W) -> Result<(), XlsxError> {
    let buffer = make_buffer(wb, true)?;
    writer.write_all(&buffer)?;
    Ok(())
}

/// write spreadsheet file.
/// # Arguments
/// * `wb` - Workbook structs object.
/// * `path` - file path to save.
/// # Return value
/// * `Result` - OK is void. Err is error message.
/// # Examples
/// ```
/// let mut book = umya_spreadsheet::new_file();
/// let path = std::path::Path::new("./tests/result_files/zzz.xlsx");
/// let _unused = umya_spreadsheet::writer::xlsx::write(&book, path);
/// ```
pub fn write<P: AsRef<Path>>(wb: &Workbook, path: P) -> Result<(), XlsxError> {
    let path_tmp = make_tmp_path(path.as_ref());
    if let Err(v) = write_zip_to_writer(wb, io::BufWriter::new(File::create(&path_tmp)?), false) {
        fs::remove_file(path_tmp)?;
        return Err(v);
    }
    fs::rename(path_tmp, path)?;
    Ok(())
}

/// write spreadsheet file.
/// # Arguments
/// * `wb` - Workbook structs object.
/// * `path` - file path to save.
/// # Return value
/// * `Result` - OK is void. Err is error message.
/// # Examples
/// ```
/// let mut book = umya_spreadsheet::new_file();
/// let path = std::path::Path::new("./tests/result_files/zzz.xlsx");
/// let _unused = umya_spreadsheet::writer::xlsx::write_light(&book, path);
/// ```
pub fn write_light<P: AsRef<Path>>(wb: &Workbook, path: P) -> Result<(), XlsxError> {
    let path_tmp = make_tmp_path(path.as_ref());
    if let Err(v) = write_zip_to_writer(wb, io::BufWriter::new(File::create(&path_tmp)?), true) {
        fs::remove_file(path_tmp)?;
        return Err(v);
    }
    fs::rename(path_tmp, path)?;
    Ok(())
}

/// write spreadsheet file with password.
/// # Arguments
/// * `wb` - Workbook structs object.
/// * `path` - file path to save.
/// * `password` - password.
/// # Return value
/// * `Result` - OK is void. Err is error message.
/// # Examples
/// ```
/// let mut book = umya_spreadsheet::new_file();
/// let path = std::path::Path::new("./tests/result_files/zzz_password.xlsx");
/// let _unused = umya_spreadsheet::writer::xlsx::write_with_password(&book, path, "password");
/// ```
pub fn write_with_password<P: AsRef<Path>>(
    wb: &Workbook,
    path: P,
    password: &str,
) -> Result<(), XlsxError> {
    let path_tmp = make_tmp_path(path.as_ref());
    let buffer = make_buffer(wb, false)?;

    // set password
    if let Err(v) = encrypt(&path_tmp, &buffer, password) {
        fs::remove_file(&path_tmp).ok();
        return Err(v);
    }

    fs::rename(path_tmp, path)?;
    Ok(())
}

/// write spreadsheet file with password.
/// # Arguments
/// * `wb` - Workbook structs object.
/// * `path` - file path to save.
/// * `password` - password.
/// # Return value
/// * `Result` - OK is void. Err is error message.
/// # Examples
/// ```
/// let mut book = umya_spreadsheet::new_file();
/// let path = std::path::Path::new("./tests/result_files/zzz_password.xlsx");
/// let _unused =
///     umya_spreadsheet::writer::xlsx::write_with_password_light(&book, path, "password");
/// ```
pub fn write_with_password_light<P: AsRef<Path>>(
    wb: &Workbook,
    path: P,
    password: &str,
) -> Result<(), XlsxError> {
    let path_tmp = make_tmp_path(path.as_ref());
    let buffer = make_buffer(wb, true)?;

    // set password
    if let Err(v) = encrypt(&path_tmp, &buffer, password) {
        fs::remove_file(&path_tmp).ok();
        return Err(v);
    }

    fs::rename(path_tmp, path)?;
    Ok(())
}

/// write spreadsheet file with password.
/// # Arguments
/// * `from_path` - file path from readfile.
/// * `to_path` - file path to save.
/// * `password` - password.
/// # Return value
/// * `Result` - OK is void. Err is error message.
/// # Examples
/// ```
/// let from_path = std::path::Path::new("./tests/test_files/aaa.xlsx");
/// let to_path = std::path::Path::new("./tests/result_files/zzz_password2.xlsx");
/// let _unused = umya_spreadsheet::writer::xlsx::set_password(&from_path, &to_path, "password");
/// ```
pub fn set_password<P: AsRef<Path>>(
    from_path: P,
    to_path: P,
    password: &str,
) -> Result<(), XlsxError> {
    let mut file = File::open(from_path)?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)?;

    // set password
    encrypt(&to_path, &buffer, password)
}

/// Returns the temporary path used while writing `path`.
/// Fix #328, add default extension
fn make_tmp_path(path: &Path) -> PathBuf {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("xlsx");
    path.with_extension(format!("{extension}tmp"))
}
