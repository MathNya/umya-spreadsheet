use std::{
    io,
    path::Path,
    sync::{
        RwLock,
        Weak,
    },
};

use crate::{
    helper::const_str::{
        PKG_DRAWINGS_RELS,
        PKG_PIVOT_CACHE_RELS,
        PKG_PIVOT_TABLE_RELS,
        PKG_SHEET,
        PKG_SHEET_RELS,
    },
    reader::driver::join_paths,
    structs::{
        SharedStringTable,
        WriterManager,
        XlsxError,
        raw::{
            RawFile,
            RawRelationships,
        },
    },
};

#[derive(Clone, Debug, Default)]
pub(crate) struct RawWorksheet {
    source:             Weak<RwLock<SharedStringTable>>,
    worksheet_file:     RawFile,
    relationships_list: Vec<RawRelationships>,
}
impl RawWorksheet {
    pub(crate) fn new(source: Weak<RwLock<SharedStringTable>>) -> Self {
        Self {
            source,
            ..Self::default()
        }
    }

    pub(crate) fn belongs_to(&self, source: &Weak<RwLock<SharedStringTable>>) -> bool {
        self.source.ptr_eq(source)
    }

    #[inline]
    pub(crate) fn worksheet_file(&self) -> &RawFile {
        &self.worksheet_file
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use worksheet_file()")]
    pub(crate) fn get_worksheet_file(&self) -> &RawFile {
        self.worksheet_file()
    }

    #[inline]
    pub(crate) fn worksheet_file_mut(&mut self) -> &mut RawFile {
        &mut self.worksheet_file
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use worksheet_file_mut()")]
    pub(crate) fn get_worksheet_file_mut(&mut self) -> &mut RawFile {
        self.worksheet_file_mut()
    }

    #[inline]
    pub(crate) fn relationships_list(&self) -> &[RawRelationships] {
        &self.relationships_list
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use relationships_list()")]
    pub(crate) fn get_relationships_list(&self) -> &[RawRelationships] {
        self.relationships_list()
    }

    #[inline]
    pub(crate) fn relationships_list_mut(&mut self) -> &mut Vec<RawRelationships> {
        &mut self.relationships_list
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use relationships_list_mut()")]
    pub(crate) fn get_relationships_list_mut(&mut self) -> &mut Vec<RawRelationships> {
        self.relationships_list_mut()
    }

    #[inline]
    pub(crate) fn set_relationships(&mut self, value: RawRelationships) -> &mut Self {
        self.relationships_list.push(value);
        self
    }

    #[inline]
    pub(crate) fn worksheet_relationships(&self) -> Option<&RawRelationships> {
        self.relationships_list()
            .iter()
            .find(|&relationships| relationships.file_target().starts_with(PKG_SHEET_RELS))
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use worksheet_relationships()")]
    pub(crate) fn get_worksheet_relationships(&self) -> Option<&RawRelationships> {
        self.worksheet_relationships()
    }

    pub(crate) fn drawing_relationships(&self) -> Option<&RawRelationships> {
        self.relationships_list()
            .iter()
            .find(|&relationships| relationships.file_target().starts_with(PKG_DRAWINGS_RELS))
    }

    #[deprecated(since = "3.0.0", note = "Use drawing_relationships()")]
    pub(crate) fn get_drawing_relationships(&self) -> Option<&RawRelationships> {
        self.drawing_relationships()
    }

    /// A worksheet can have one VML drawing for comments and OLE objects and
    /// another one for the header and footer.
    pub(crate) fn vml_drawing_relationships(
        &self,
        vml_drawing: &RawFile,
    ) -> Option<&RawRelationships> {
        let target = join_paths(&vml_drawing.path(), &vml_drawing.make_rel_name());
        self.relationships_list()
            .iter()
            .find(|&relationships| relationships.file_target() == target)
    }

    #[deprecated(since = "3.0.0", note = "Use vml_drawing_relationships()")]
    pub(crate) fn get_vml_drawing_relationships(
        &self,
        vml_drawing: &RawFile,
    ) -> Option<&RawRelationships> {
        self.vml_drawing_relationships(vml_drawing)
    }

    pub(crate) fn pivot_table_relationships(&self) -> Option<&RawRelationships> {
        self.relationships_list().iter().find(|&relationships| {
            relationships
                .file_target()
                .starts_with(PKG_PIVOT_TABLE_RELS)
        })
    }

    pub(crate) fn pivot_cache_relationships(&self) -> Option<&RawRelationships> {
        self.relationships_list().iter().find(|&relationships| {
            relationships
                .file_target()
                .starts_with(PKG_PIVOT_CACHE_RELS)
        })
    }

    pub(crate) fn read<R: io::Read + io::Seek>(
        &mut self,
        arv: &mut zip::read::ZipArchive<R>,
        target: &str,
    ) -> Result<(), XlsxError> {
        self.worksheet_file_mut().set_attributes(arv, "xl", target);

        let base_path = self.worksheet_file().path();
        let target = self.worksheet_file().make_rel_name();
        self.read_rawrelationships(arv, &base_path, &target, None)
    }

    pub(crate) fn read_lazy<R: io::Read + io::Seek, P: AsRef<Path>>(
        &mut self,
        arv: &mut zip::read::ZipArchive<R>,
        target: &str,
        source_file: P,
    ) -> Result<(), XlsxError> {
        self.worksheet_file_mut().set_attributes_from_source(
            arv,
            "xl",
            target,
            source_file.as_ref(),
        );

        let base_path = self.worksheet_file().path();
        let target = self.worksheet_file().make_rel_name();
        self.read_rawrelationships(arv, &base_path, &target, Some(source_file.as_ref()))
    }

    pub(crate) fn read_rawrelationships<R: io::Read + io::Seek>(
        &mut self,
        arv: &mut zip::read::ZipArchive<R>,
        base_path: &str,
        target: &str,
        source_file: Option<&Path>,
    ) -> Result<(), XlsxError> {
        let mut obj = RawRelationships::default();
        if obj.set_attributes(arv, base_path, target, source_file)? {
            for relationship in obj.relationship_list() {
                let rels_base_path = relationship.raw_file().path();
                let rels_target = relationship.raw_file().make_rel_name();
                self.read_rawrelationships(arv, &rels_base_path, &rels_target, source_file)?;
            }
            self.set_relationships(obj);
        }
        Ok(())
    }

    pub(crate) fn load_file_data_from_source(&mut self) -> Result<(), XlsxError> {
        self.worksheet_file_mut().load_file_data_from_source()?;
        self.load_relationship_file_data_from_source()
    }

    pub(crate) fn load_relationship_file_data_from_source(&mut self) -> Result<(), XlsxError> {
        for relationships in self.relationships_list_mut() {
            for relationship in relationships.relationship_list_mut() {
                relationship.raw_file_mut().load_file_data_from_source()?;
            }
        }
        Ok(())
    }

    pub(crate) fn write<W: io::Seek + io::Write>(
        &self,
        sheet_no: i32,
        same_workbook: bool,
        writer_mng: &mut WriterManager<W>,
    ) -> Result<(), XlsxError> {
        // Add worksheet
        let target = format!("{PKG_SHEET}{sheet_no}.xml");
        self.worksheet_file().write_to_target(&target, writer_mng)?;

        // Add worksheet rels
        let file = self.worksheet_file();
        let path = file.path();
        let source = join_paths(&path, &file.make_rel_name());
        for relationships in self.relationships_list() {
            if same_workbook && path == "xl/worksheets" && relationships.file_target() == source {
                let target = format!("{PKG_SHEET_RELS}{sheet_no}.xml.rels");
                relationships.write_to(writer_mng, Some(&target))?;
            } else {
                relationships.write_to(writer_mng, None)?;
            }
        }

        Ok(())
    }
}
