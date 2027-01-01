use std::{
    io,
    io::Read,
    path::Path,
};

use quick_xml::{
    NsReader,
    Writer,
    events::{
        BytesDecl,
        Event,
    },
    name::{
        Namespace,
        ResolveResult,
    },
};

use crate::{
    helper::const_str::REL_NS,
    reader::driver::{
        join_paths,
        try_xml_read_loop,
        zip_by_name,
    },
    structs::{
        StringValue,
        WriterManager,
        XlsxError,
        raw::RawRelationship,
    },
    writer::driver::{
        write_end_tag,
        write_new_line,
        write_start_tag,
    },
};

#[derive(Clone, Debug, Default)]
pub(crate) struct RawRelationships {
    file_target:       StringValue,
    relationship_list: Vec<RawRelationship>,
}

impl RawRelationships {
    #[inline]
    pub(crate) fn file_name(&self) -> String {
        self.file_target()
            .split('/')
            .next_back()
            .unwrap()
            .to_string()
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use file_name()")]
    pub(crate) fn get_file_name(&self) -> String {
        self.file_name()
    }

    #[inline]
    pub(crate) fn file_target(&self) -> &str {
        self.file_target.value_str()
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use file_target()")]
    pub(crate) fn get_file_target(&self) -> &str {
        self.file_target()
    }

    #[inline]
    pub(crate) fn set_file_target<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.file_target.set_value(value);
        self
    }

    #[inline]
    pub(crate) fn relationship_list(&self) -> &[RawRelationship] {
        &self.relationship_list
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use relationship_list()")]
    pub(crate) fn get_relationship_list(&self) -> &[RawRelationship] {
        self.relationship_list()
    }

    #[inline]
    pub(crate) fn relationship_list_mut(&mut self) -> &mut Vec<RawRelationship> {
        &mut self.relationship_list
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use relationship_list_mut()")]
    pub(crate) fn get_relationship_list_mut(&mut self) -> &mut Vec<RawRelationship> {
        self.relationship_list_mut()
    }

    pub(crate) fn relationship_by_rid(&self, r_id: &str) -> &RawRelationship {
        self.find_relationship_by_rid(r_id)
            .unwrap_or_else(|| panic!("Not found relationship with ID: {r_id}."))
    }

    pub(crate) fn find_relationship_by_rid(&self, r_id: &str) -> Option<&RawRelationship> {
        self.relationship_list()
            .iter()
            .find(|relationship| relationship.id() == r_id)
    }

    #[deprecated(since = "3.0.0", note = "Use relationship_by_rid()")]
    pub(crate) fn get_relationship_by_rid(&self, r_id: &str) -> &RawRelationship {
        self.relationship_by_rid(r_id)
    }

    pub(crate) fn relationship_by_type(&self, rtype: &str) -> &RawRelationship {
        self.find_relationship_by_type(rtype)
            .unwrap_or_else(|| panic!("Not found relationship with Type: {rtype}."))
    }

    pub(crate) fn find_relationship_by_type(&self, rtype: &str) -> Option<&RawRelationship> {
        self.relationship_list()
            .iter()
            .find(|relationship| relationship.get_type() == rtype)
    }

    #[inline]
    pub(crate) fn add_relationship_list(&mut self, value: RawRelationship) -> &mut Self {
        self.relationship_list.push(value);
        self
    }

    pub(crate) fn set_attributes<R: Read + io::Seek>(
        &mut self,
        arv: &mut zip::read::ZipArchive<R>,
        base_path: &str,
        target: &str,
        source_file: Option<&Path>,
    ) -> Result<bool, XlsxError> {
        let data = {
            let path_str = join_paths(base_path, target);
            let Ok(file_path) = zip_by_name(arv, &path_str) else {
                return Ok(false);
            };
            self.set_file_target(path_str);
            let mut r = io::BufReader::new(file_path);
            let mut buf = Vec::new();
            r.read_to_end(&mut buf)?;
            io::Cursor::new(buf)
        };
        let mut reader = NsReader::from_reader(data);
        reader.config_mut().trim_text(true);

        try_xml_read_loop!(
            reader,
            Event::Start(ref e) | Event::Empty(ref e) => {
                let (namespace, local_name) = reader.resolver().resolve_element(e.name());
                if namespace == ResolveResult::Bound(Namespace(REL_NS.as_bytes()))
                    && local_name.as_ref() == b"Relationship"
                {
                    let mut obj = RawRelationship::default();
                    obj.set_attributes(e, arv, base_path, source_file);
                    self.add_relationship_list(obj);
                }
            },
            Event::Eof => break
        );

        Ok(true)
    }

    pub(crate) fn write_to<W: io::Seek + io::Write>(
        &self,
        writer_mng: &mut WriterManager<W>,
        other_target: Option<&str>,
    ) -> Result<(), XlsxError> {
        if self.relationship_list().is_empty() {
            return Ok(());
        }

        let mut writer = Writer::new(io::Cursor::new(Vec::new()));
        // XML header
        writer
            .write_event(Event::Decl(BytesDecl::new(
                "1.0",
                Some("UTF-8"),
                Some("yes"),
            )))
            .unwrap();
        write_new_line(&mut writer);

        // relationships
        write_start_tag(
            &mut writer,
            "Relationships",
            vec![("xmlns", REL_NS).into()],
            false,
        );

        for relationship in self.relationship_list() {
            relationship.write_to(&mut writer);
        }

        write_end_tag(&mut writer, "Relationships");

        let target = match other_target {
            Some(v) => v,
            None => self.file_target(),
        };
        writer_mng.add_writer(target, writer)?;

        for relationship in self.relationship_list() {
            relationship.write_to_bin(writer_mng)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{
        Cursor,
        Write,
    };

    use zip::{
        ZipArchive,
        ZipWriter,
        write::SimpleFileOptions,
    };

    use super::*;
    use crate::helper::const_str::HYPERLINK_NS;

    fn sheet_relationships(xml: &str) -> RawRelationships {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(
            "xl/worksheets/_rels/sheet1.xml.rels",
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        let mut archive = ZipArchive::new(zip.finish().unwrap()).unwrap();
        let mut relationships = RawRelationships::default();
        assert!(
            relationships
                .set_attributes(&mut archive, "xl/worksheets", "_rels/sheet1.xml.rels", None)
                .unwrap()
        );
        relationships
    }

    #[test]
    fn relationship_namespace_accepts_prefixed_and_paired_sheet_links() {
        let xml = format!(
            r#"<Relationships xmlns="{REL_NS}" xmlns:pkg="{REL_NS}">
            <pkg:Relationship Id="rId1" Type="{HYPERLINK_NS}" TargetMode="External" Target="https://example.org/a"/>
            <Relationship Id="rId2" Type="{HYPERLINK_NS}" TargetMode="External" Target="https://example.org/b"></Relationship>
            <pkg:Relationship Id="rId3" Type="{HYPERLINK_NS}" TargetMode="External" Target="https://example.org/c"></pkg:Relationship>
            </Relationships>"#
        );
        let rels = sheet_relationships(&xml);
        assert_eq!(rels.relationship_list().len(), 3);
        assert_eq!(
            rels.relationship_by_rid("rId1").target(),
            "https://example.org/a"
        );
        assert_eq!(
            rels.relationship_by_rid("rId2").target(),
            "https://example.org/b"
        );
        assert_eq!(
            rels.relationship_by_rid("rId3").target(),
            "https://example.org/c"
        );
    }

    #[test]
    fn relationship_namespace_obeys_sheet_link_scope() {
        let xml = format!(
            r#"<Relationships xmlns="{REL_NS}" xmlns:p="{REL_NS}">
            <Relationship xmlns="urn:other" Id="foreign" Type="{HYPERLINK_NS}" TargetMode="External" Target="a"/>
            <p:Relationship xmlns:p="urn:other" Id="shadow" Type="{HYPERLINK_NS}" TargetMode="External" Target="b"/>
            <p:Relationship Id="rId1" Type="{HYPERLINK_NS}" TargetMode="External" Target="https://example.org/"/>
            <Relationship Id="rId2" Type="{HYPERLINK_NS}" TargetMode="External" Target="https://example.org/"/>
            </Relationships>"#
        );
        let rels = sheet_relationships(&xml);
        let ids: Vec<_> = rels
            .relationship_list()
            .iter()
            .map(RawRelationship::id)
            .collect();
        assert_eq!(ids, ["rId1", "rId2"]);
    }
}
