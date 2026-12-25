use std::io;

use quick_xml::{
    Writer,
    events::{
        BytesDecl,
        Event,
    },
};

use super::{
    XlsxError,
    driver::{
        write_end_tag,
        write_new_line,
        write_start_tag,
    },
};
use crate::{
    helper::const_str::{
        IMAGE_NS,
        PKG_MEDIA,
        PKG_VML_DRAWING_RELS,
        REL_NS,
    },
    structs::{
        DrawingRelationship,
        MediaPart,
        Worksheet,
        WriterManager,
    },
};

pub(crate) fn write<W: io::Seek + io::Write>(
    _worksheet: &Worksheet,
    vml_drawing_no: &str,
    rel_list: &[DrawingRelationship<'_>],
    writer_mng: &mut WriterManager<W>,
) -> Result<(), XlsxError> {
    let mut is_write = false;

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

    for (r_id, relationship) in (1..).zip(rel_list.iter()) {
        if let DrawingRelationship::Image { part, bytes } = relationship {
            let name = writer_mng.add_media_part(part, bytes)?;
            is_write = write_relationship(
                &mut writer,
                r_id,
                IMAGE_NS,
                format!("../media/{name}").as_str(),
                "",
            );
        }
    }

    write_end_tag(&mut writer, "Relationships");

    if is_write {
        let file_path = format!("{PKG_VML_DRAWING_RELS}{vml_drawing_no}.vml.rels");
        return writer_mng.add_writer(&file_path, writer);
    }
    Ok(())
}

/// Writes the relationships of the header and footer drawing. The drawing is
/// written as it was read, so the ids must stay.
pub(crate) fn write_header_footer<W: io::Seek + io::Write>(
    worksheet: &Worksheet,
    vml_drawing_hf_no: &str,
    writer_mng: &mut WriterManager<W>,
) -> Result<(), XlsxError> {
    if !worksheet.header_footer().has_vml_drawing() {
        return Ok(());
    }

    let mut relationships = worksheet.header_footer().vml_drawing_rels().clone();
    for relationship in relationships.relationship_list_mut() {
        if relationship.target_mode() == "External" {
            continue;
        }
        let file = relationship.raw_file_mut();
        let part = MediaPart::new(file.file_name(), file.file_data());
        let name = writer_mng.add_media_part(&part, file.file_data())?;
        file.set_file_target(format!("{PKG_MEDIA}/{name}"));
        relationship.set_target(format!("../media/{name}"));
    }

    let file_path = format!("{PKG_VML_DRAWING_RELS}{vml_drawing_hf_no}.vml.rels");
    relationships.write_to(writer_mng, Some(&file_path))
}

fn write_relationship(
    writer: &mut Writer<io::Cursor<Vec<u8>>>,
    r_id: i32,
    p_type: &str,
    p_target: &str,
    p_target_mode: &str,
) -> bool {
    let tag_name = "Relationship";
    let r_id_str = format!("rId{r_id}");
    let mut attributes: crate::structs::AttrCollection = Vec::new();
    attributes.push(("Id", &r_id_str).into());
    attributes.push(("Type", p_type).into());
    attributes.push(("Target", p_target).into());
    if !p_target_mode.is_empty() {
        attributes.push(("TargetMode", p_target_mode).into());
    }
    write_start_tag(writer, tag_name, attributes, true);
    true
}
