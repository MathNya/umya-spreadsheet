use std::{
    collections::{
        HashMap,
        HashSet,
    },
    fs::File,
    io,
    io::Cursor,
    path::Path,
};

use quick_xml::Writer;
use zip::result::ZipResult;

use crate::{
    helper::const_str::{
        CHART_TYPE,
        COMMENTS_TYPE,
        CORE_PROPS_TYPE,
        CUSTOM_PROPS_TYPE,
        DRAWING_TYPE,
        OLE_OBJECT_TYPE,
        PIVOT_CACHE_DEF_TYPE,
        PIVOT_CACHE_REC_TYPE,
        PIVOT_TABLE_TYPE,
        PKG_CHARTS,
        PKG_DRAWINGS,
        PKG_EMBEDDINGS,
        PKG_MEDIA,
        PKG_PRNTR_SETTINGS,
        PKG_TABLES,
        SHARED_STRINGS_TYPE,
        SHEET_METADATA_TYPE,
        SHEET_TYPE,
        STYLES_TYPE,
        TABLE_TYPE,
        THEME_TYPE,
        VBA_TYPE,
        WORKBOOK_MACRO_TYPE,
        WORKBOOK_TYPE,
        XPROPS_TYPE,
    },
    reader::driver::zip_by_name,
    structs::{
        MediaPart,
        Workbook,
        XlsxError,
    },
    writer::driver::{
        make_file_from_bin,
        make_file_from_writer,
    },
};
pub struct WriterManager<W: io::Seek + io::Write> {
    files:                 Vec<String>,
    arv:                   zip::ZipWriter<W>,
    is_light:              bool,
    table_no:              i32,
    pivot_table_no:        i32,
    pivot_cache_hash_list: Vec<String>,
    media_parts:           HashMap<MediaPart, String>,
    media_part_names:      HashSet<String>,
    next_media_part:       usize,
}

impl<W: io::Seek + io::Write> WriterManager<W> {
    #[inline]
    pub fn new(arv: zip::ZipWriter<W>) -> Self {
        WriterManager {
            files: Vec::new(),
            arv,
            is_light: false,
            table_no: 0,
            pivot_table_no: 0,
            pivot_cache_hash_list: Vec::new(),
            media_parts: HashMap::new(),
            media_part_names: HashSet::new(),
            next_media_part: 0,
        }
    }

    #[inline]
    pub fn finish(self) -> ZipResult<W> {
        self.arv.finish()
    }

    #[inline]
    pub fn set_is_light(&mut self, value: bool) -> &mut Self {
        self.is_light = value;
        self
    }

    #[inline]
    #[must_use]
    pub fn get_is_light(&self) -> bool {
        self.is_light
    }

    #[inline]
    #[must_use]
    pub fn get_num_tables(&self) -> i32 {
        self.table_no
    }

    #[inline]
    pub fn next_table_no(&mut self) -> i32 {
        loop {
            self.table_no += 1;
            let file_path = format!("{PKG_TABLES}/table{}.xml", self.table_no);
            if !self.check_file_exist(&file_path) {
                return self.table_no;
            }
        }
    }

    #[inline]
    pub fn next_pivot_table_no(&mut self) -> i32 {
        self.pivot_table_no += 1;
        self.pivot_table_no
    }

    #[inline]
    pub fn get_pivot_cache_no(&mut self, hash: &str) -> (bool, i32) {
        if let Some(v) = self.pivot_cache_hash_list.iter().position(|x| x == hash) {
            (true, i32::try_from(v + 1).unwrap())
        } else {
            self.pivot_cache_hash_list.push(hash.to_string());
            (
                false,
                i32::try_from(self.pivot_cache_hash_list.len()).unwrap(),
            )
        }
    }

    #[inline]
    pub(crate) fn add_writer(
        &mut self,
        target: &str,
        writer: Writer<Cursor<Vec<u8>>>,
    ) -> Result<(), XlsxError> {
        if !self.check_file_exist(target) {
            make_file_from_writer(target, &mut self.arv, writer, None, self.is_light)?;
            self.files.push(target.to_string());
        }
        Ok(())
    }

    #[inline]
    pub(crate) fn add_bin(&mut self, target: &str, data: &[u8]) -> Result<(), XlsxError> {
        if !self.check_file_exist(target) {
            make_file_from_bin(target, &mut self.arv, data, None, self.is_light)?;
            self.files.push(target.to_string());
        }
        Ok(())
    }

    pub(crate) fn add_media_part(
        &mut self,
        part: &MediaPart,
        bytes: &[u8],
    ) -> Result<String, XlsxError> {
        let name = self.media_part_name(part).to_owned();
        self.add_bin(&format!("{PKG_MEDIA}/{name}"), bytes)?;
        Ok(name)
    }

    fn media_part_name(&mut self, part: &MediaPart) -> &str {
        self.media_parts.entry(part.clone()).or_insert_with(|| {
            let mut reserve = |name: &str| {
                let target = format!("{PKG_MEDIA}/{name}");
                !self
                    .files
                    .iter()
                    .any(|file| file.eq_ignore_ascii_case(&target))
                    && self.media_part_names.insert(name.to_ascii_lowercase())
            };
            let image_name = part.name.as_ref();
            if !image_name.contains(' ') && reserve(image_name) {
                return image_name.to_owned();
            }

            // Picture names stay in the drawing. Package paths must be
            // valid part names and share a namespace with copied sheets.
            let extension = image_name.rfind('.').map_or("", |dot| &image_name[dot..]);
            loop {
                self.next_media_part += 1;
                let name = format!("image{}{extension}", self.next_media_part);
                if reserve(&name) {
                    break name;
                }
            }
        })
    }

    #[inline]
    pub(crate) fn add_raw_copy<P: AsRef<Path>>(
        &mut self,
        target: &str,
        source_path: P,
        source_target: &str,
    ) -> Result<(), XlsxError> {
        if !self.check_file_exist(target) {
            let file = File::open(source_path)?;
            let mut archive = zip::read::ZipArchive::new(file)?;
            let source = zip_by_name(&mut archive, source_target)?;
            self.arv.raw_copy_file_rename(source, target)?;
            self.files.push(target.to_string());
        }
        Ok(())
    }

    #[inline]
    pub(crate) fn get_arv_mut(&mut self) -> &mut zip::ZipWriter<W> {
        &mut self.arv
    }

    #[inline]
    pub(crate) fn file_list_sort(&mut self) -> &mut Self {
        self.files.sort();
        self
    }

    #[inline]
    pub(crate) fn check_file_exist(&mut self, file_path: &str) -> bool {
        self.file_list_sort();
        self.files.iter().any(|file| file == file_path)
    }

    pub(crate) fn add_file_at_drawing(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
    ) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("{PKG_DRAWINGS}/drawing{index}.xml");
            if !self.check_file_exist(&file_path) {
                self.add_writer(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    pub(crate) fn add_file_at_vml_drawing(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
    ) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("{PKG_DRAWINGS}/vmlDrawing{index}.vml");
            if !self.check_file_exist(&file_path) {
                self.add_writer(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    pub(crate) fn add_file_at_comment(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
    ) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("xl/comments{index}.xml");
            if !self.check_file_exist(&file_path) {
                self.add_writer(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    pub(crate) fn add_file_at_threaded_comment(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
    ) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("xl/threadedComments/threadedComment{index}.xml");
            if !self.check_file_exist(&file_path) {
                self.add_writer(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    pub(crate) fn add_file_at_chart(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
    ) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("{PKG_CHARTS}/chart{index}.xml");
            if !self.check_file_exist(&file_path) {
                self.add_writer(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    pub(crate) fn add_file_at_ole_object(&mut self, writer: &[u8]) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("{PKG_EMBEDDINGS}/oleObject{index}.bin");
            if !self.check_file_exist(&file_path) {
                self.add_bin(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    pub(crate) fn add_file_at_excel(&mut self, writer: &[u8]) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("{PKG_EMBEDDINGS}/Microsoft_Excel_Worksheet{index}.xlsx");
            if !self.check_file_exist(&file_path) {
                self.add_bin(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    pub(crate) fn add_file_at_printer_settings(&mut self, writer: &[u8]) -> Result<i32, XlsxError> {
        let mut index = 0;
        loop {
            index += 1;
            let file_path = format!("{PKG_PRNTR_SETTINGS}/printerSettings{index}.bin");
            if !self.check_file_exist(&file_path) {
                self.add_bin(&file_path, writer)?;
                return Ok(index);
            }
        }
    }

    #[inline]
    pub(crate) fn add_file_at_table(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
        table_no: i32,
    ) -> Result<i32, XlsxError> {
        let file_path = format!("{PKG_TABLES}/table{table_no}.xml");
        self.add_writer(&file_path, writer)?;
        Ok(table_no)
    }

    #[inline]
    pub(crate) fn add_file_at_pivot_table(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
        pivot_table_no: i32,
    ) -> Result<i32, XlsxError> {
        let file_path = format!("xl/pivotTables/pivotTable{pivot_table_no}.xml");
        self.add_writer(&file_path, writer)?;
        Ok(pivot_table_no)
    }

    #[inline]
    pub(crate) fn add_file_at_pivot_cache(
        &mut self,
        writer: Writer<Cursor<Vec<u8>>>,
        pivot_cache_no: i32,
    ) -> Result<i32, XlsxError> {
        let file_path = format!("xl/pivotCache/pivotCacheDefinition{pivot_cache_no}.xml");
        self.add_writer(&file_path, writer)?;
        Ok(pivot_cache_no)
    }

    #[inline]
    pub(crate) fn add_file_at_pivot_cache_records(
        &mut self,
        data: &[u8],
        pivot_cache_no: i32,
    ) -> Result<(), XlsxError> {
        let file_path = format!("xl/pivotCache/pivotCacheRecords{pivot_cache_no}.xml");
        if !self.check_file_exist(&file_path) {
            self.add_bin(&file_path, data)?;
        }
        Ok(())
    }

    #[inline]
    pub(crate) fn has_extension(&self, extension: &str) -> bool {
        self.files.iter().any(|file| {
            file.rsplit_once('.')
                .is_some_and(|(_, v)| v.eq_ignore_ascii_case(extension))
        })
    }

    pub(crate) fn make_context_type_override(&mut self, wb: &Workbook) -> Vec<(String, String)> {
        self.file_list_sort();

        let mut list: Vec<(String, String)> = Vec::new();
        for file in &self.files {
            let file = format!("/{file}");
            let mut content_type = "";

            // Override workbook
            if file.starts_with("/xl/workbook.xml") {
                content_type = if wb.has_macros() {
                    WORKBOOK_MACRO_TYPE
                } else {
                    WORKBOOK_TYPE
                };
            }

            // Override sheet
            if file.starts_with("/xl/worksheets/sheet") {
                content_type = SHEET_TYPE;
            }

            // Override table
            if file.starts_with("/xl/tables/table") {
                content_type = TABLE_TYPE;
            }

            // Override pivot table
            if file.starts_with("/xl/pivotTables/pivotTable") {
                content_type = PIVOT_TABLE_TYPE;
            }

            // Override pivot cache definition
            if file.starts_with("/xl/pivotCache/pivotCacheDefinition") {
                content_type = PIVOT_CACHE_DEF_TYPE;
            }

            // Override pivot cache records
            if file.starts_with("/xl/pivotCache/pivotCacheRecords") {
                content_type = PIVOT_CACHE_REC_TYPE;
            }

            // Override comments
            if file.starts_with("/xl/comments") {
                content_type = COMMENTS_TYPE;
            }

            // Override theme
            if file.starts_with("/xl/theme/theme") {
                content_type = THEME_TYPE;
            }

            // Override styles
            if file.starts_with("/xl/styles.xml") {
                content_type = STYLES_TYPE;
            }

            // Override sharedStrings
            if file.starts_with("/xl/sharedStrings.xml") {
                content_type = SHARED_STRINGS_TYPE;
            }

            // Override drawing
            if file.starts_with("/xl/drawings/drawing") {
                content_type = DRAWING_TYPE;
            }

            // Override chart
            if file.starts_with("/xl/charts/chart") {
                content_type = CHART_TYPE;
            }

            // Override embeddings
            if file.starts_with("/xl/embeddings/oleObject") {
                content_type = OLE_OBJECT_TYPE;
            }

            // Override xl/metadata.xml
            if file.starts_with("/xl/metadata.xml") {
                content_type = SHEET_METADATA_TYPE;
            }

            // Override xl/vbaProject.bin
            if file.starts_with("/xl/vbaProject.bin") {
                content_type = VBA_TYPE;
            }

            // Override docProps/core
            if file.starts_with("/docProps/core.xml") {
                content_type = CORE_PROPS_TYPE;
            }

            // Override docProps/app
            if file.starts_with("/docProps/app.xml") {
                content_type = XPROPS_TYPE;
            }

            // Override docProps/custom
            if file.starts_with("/docProps/custom.xml") {
                content_type = CUSTOM_PROPS_TYPE;
            }

            // Override Unsupported
            if content_type.is_empty() {
                for (old_part_name, old_content_type) in wb.backup_context_types() {
                    if **old_part_name == file {
                        content_type = old_content_type;
                    }
                }
            }

            if !content_type.is_empty() {
                list.push((file, content_type.to_string()));
            }
        }
        list
    }
}
