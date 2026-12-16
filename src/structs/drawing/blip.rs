// a:blip
use std::io::Cursor;

use quick_xml::{
    Reader,
    Writer,
    events::{
        BytesStart,
        Event,
    },
};

use crate::{
    helper::const_str::{
        DRAWING_MAIN_NS,
        REL_OFC_NS,
    },
    reader::driver::{
        get_attribute,
        xml_read_loop,
    },
    structs::{
        DrawingRelationship,
        MediaObject,
        raw::RawRelationships,
    },
    writer::driver::{
        write_end_tag,
        write_start_tag,
    },
};

#[derive(Clone, Default, Debug)]
pub struct Blip {
    image:  Option<MediaObject>,
    cstate: Box<str>,
}

impl Blip {
    #[inline]
    #[must_use]
    pub fn image(&self) -> Option<&MediaObject> {
        self.image.as_ref()
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use image()")]
    pub fn get_image(&self) -> Option<&MediaObject> {
        self.image()
    }

    #[inline]
    pub fn image_mut(&mut self) -> Option<&mut MediaObject> {
        self.image.as_mut()
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use image_mut()")]
    pub fn get_image_mut(&mut self) -> Option<&mut MediaObject> {
        self.image_mut()
    }

    #[inline]
    pub fn set_image(&mut self, value: MediaObject) -> &mut Self {
        self.image = Some(value);
        self
    }

    #[inline]
    #[must_use]
    pub fn cstate(&self) -> &str {
        &self.cstate
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use cstate()")]
    pub fn get_cstate(&self) -> &str {
        self.cstate()
    }

    #[inline]
    pub fn set_cstate<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cstate = value.into().into_boxed_str();
        self
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        drawing_relationships: Option<&RawRelationships>,
        empty_flag: bool,
    ) {
        if let Some(v) = get_attribute(e, b"cstate") {
            self.set_cstate(v);
        }

        if let (Some(picture_id), Some(drawing_relationships)) =
            (get_attribute(e, b"r:embed"), drawing_relationships)
            && let Some(relationship) = drawing_relationships.find_relationship_by_rid(&picture_id)
        {
            let mut image = MediaObject::default();
            image.set_image_name(relationship.raw_file().file_name());
            image.set_image_data(relationship.raw_file().file_data());
            self.image = Some(image);
        }

        if empty_flag {
            return;
        }

        xml_read_loop!(
            reader,
            Event::End(ref e) => {
                if e.name().into_inner() == b"a:blip" {
                    return
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "a:blip")
        );
    }

    pub(crate) fn write_to<'a>(
        &'a self,
        writer: &mut Writer<Cursor<Vec<u8>>>,
        rel_list: &mut Vec<DrawingRelationship<'a>>,
    ) {
        // a:blip
        let mut attributes: crate::structs::AttrCollection = Vec::new();
        attributes.push(("xmlns:r", REL_OFC_NS).into());
        if let Some(image) = &self.image {
            let r_id = image.rid(rel_list);
            let r_id_str = format!("rId{r_id}");
            attributes.push(("r:embed", &r_id_str).into());
        }
        if !&self.cstate.is_empty() {
            attributes.push(("cstate", &self.cstate).into());
        }
        write_start_tag(writer, "a:blip", attributes, false);

        // a:extLst
        write_start_tag(writer, "a:extLst", vec![], false);

        // a:ext
        write_start_tag(
            writer,
            "a:ext",
            vec![("uri", "{28A0092B-C50C-407E-A947-70E740481C1C}").into()],
            false,
        );

        // a14:useLocalDpi
        write_start_tag(
            writer,
            "a14:useLocalDpi",
            vec![("xmlns:a14", DRAWING_MAIN_NS).into(), ("val", "0").into()],
            true,
        );
        write_end_tag(writer, "a:ext");
        write_end_tag(writer, "a:extLst");
        write_end_tag(writer, "a:blip");
    }
}
