// headerFooter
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
    helper::const_str::VML_DRAWING_NS,
    reader::driver::{
        get_attribute,
        set_string_from_xml,
        xml_read_loop,
    },
    structs::{
        BooleanValue,
        EvenFooter,
        EvenHeader,
        FirstFooter,
        FirstHeader,
        OddFooter,
        OddHeader,
        raw::{
            RawFile,
            RawRelationships,
            RawWorksheet,
        },
    },
    writer::driver::{
        write_end_tag,
        write_start_tag,
    },
};

#[derive(Clone, Default, Debug)]
pub struct HeaderFooter {
    different_odd_even: BooleanValue,
    different_first:    BooleanValue,
    scale_with_doc:     BooleanValue,
    align_with_margins: BooleanValue,
    odd_header:         OddHeader,
    odd_footer:         OddFooter,
    even_header:        EvenHeader,
    even_footer:        EvenFooter,
    first_header:       FirstHeader,
    first_footer:       FirstFooter,
    // The pictures behind the `&G` codes, kept as they were read.
    vml_drawing:        RawFile,
    vml_drawing_rels:   RawRelationships,
}

impl HeaderFooter {
    /// Whether even pages use `even_header` and `even_footer`
    /// (`differentOddEven`).
    #[inline]
    #[must_use]
    pub fn different_odd_even(&self) -> bool {
        self.different_odd_even.value()
    }

    #[inline]
    pub fn set_different_odd_even(&mut self, value: bool) -> &mut Self {
        self.different_odd_even.set_value(value);
        self
    }

    /// Whether the first page uses `first_header` and `first_footer`
    /// (`differentFirst`).
    #[inline]
    #[must_use]
    pub fn different_first(&self) -> bool {
        self.different_first.value()
    }

    #[inline]
    pub fn set_different_first(&mut self, value: bool) -> &mut Self {
        self.different_first.set_value(value);
        self
    }

    /// Whether the header and footer scale with the document
    /// (`scaleWithDoc`). Defaults to `true`.
    #[inline]
    #[must_use]
    pub fn scale_with_doc(&self) -> bool {
        if self.scale_with_doc.has_value() {
            self.scale_with_doc.value()
        } else {
            true
        }
    }

    #[inline]
    pub fn set_scale_with_doc(&mut self, value: bool) -> &mut Self {
        self.scale_with_doc.set_value(value);
        self
    }

    /// Whether the header and footer are aligned with the page margins
    /// (`alignWithMargins`). Defaults to `true`.
    #[inline]
    #[must_use]
    pub fn align_with_margins(&self) -> bool {
        if self.align_with_margins.has_value() {
            self.align_with_margins.value()
        } else {
            true
        }
    }

    #[inline]
    pub fn set_align_with_margins(&mut self, value: bool) -> &mut Self {
        self.align_with_margins.set_value(value);
        self
    }

    #[inline]
    #[must_use]
    pub fn odd_header(&self) -> &OddHeader {
        &self.odd_header
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use odd_header()")]
    pub fn get_odd_header(&self) -> &OddHeader {
        self.odd_header()
    }

    #[inline]
    pub fn odd_header_mut(&mut self) -> &mut OddHeader {
        &mut self.odd_header
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use odd_header_mut()")]
    pub fn get_odd_header_mut(&mut self) -> &mut OddHeader {
        self.odd_header_mut()
    }

    #[inline]
    pub fn set_odd_header(&mut self, value: OddHeader) -> &mut Self {
        self.odd_header = value;
        self
    }

    #[inline]
    #[must_use]
    pub fn odd_footer(&self) -> &OddFooter {
        &self.odd_footer
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use odd_footer()")]
    pub fn get_odd_footer(&self) -> &OddFooter {
        self.odd_footer()
    }

    #[inline]
    pub fn odd_footer_mut(&mut self) -> &mut OddFooter {
        &mut self.odd_footer
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use odd_footer_mut()")]
    pub fn get_odd_footer_mut(&mut self) -> &mut OddFooter {
        self.odd_footer_mut()
    }

    #[inline]
    pub fn set_odd_footer(&mut self, value: OddFooter) -> &mut Self {
        self.odd_footer = value;
        self
    }

    #[inline]
    #[must_use]
    pub fn even_header(&self) -> &EvenHeader {
        &self.even_header
    }

    #[inline]
    pub fn even_header_mut(&mut self) -> &mut EvenHeader {
        &mut self.even_header
    }

    #[inline]
    pub fn set_even_header(&mut self, value: EvenHeader) -> &mut Self {
        self.even_header = value;
        self
    }

    #[inline]
    #[must_use]
    pub fn even_footer(&self) -> &EvenFooter {
        &self.even_footer
    }

    #[inline]
    pub fn even_footer_mut(&mut self) -> &mut EvenFooter {
        &mut self.even_footer
    }

    #[inline]
    pub fn set_even_footer(&mut self, value: EvenFooter) -> &mut Self {
        self.even_footer = value;
        self
    }

    #[inline]
    #[must_use]
    pub fn first_header(&self) -> &FirstHeader {
        &self.first_header
    }

    #[inline]
    pub fn first_header_mut(&mut self) -> &mut FirstHeader {
        &mut self.first_header
    }

    #[inline]
    pub fn set_first_header(&mut self, value: FirstHeader) -> &mut Self {
        self.first_header = value;
        self
    }

    #[inline]
    #[must_use]
    pub fn first_footer(&self) -> &FirstFooter {
        &self.first_footer
    }

    #[inline]
    pub fn first_footer_mut(&mut self) -> &mut FirstFooter {
        &mut self.first_footer
    }

    #[inline]
    pub fn set_first_footer(&mut self, value: FirstFooter) -> &mut Self {
        self.first_footer = value;
        self
    }

    #[inline]
    pub(crate) fn vml_drawing(&self) -> &RawFile {
        &self.vml_drawing
    }

    #[inline]
    pub(crate) fn vml_drawing_rels(&self) -> &RawRelationships {
        &self.vml_drawing_rels
    }

    /// Whether there are pictures and a header or footer that shows them.
    pub(crate) fn has_vml_drawing(&self) -> bool {
        self.vml_drawing.has_file_data()
            && !self.vml_drawing_rels.relationship_list().is_empty()
            && [
                self.odd_header.value(),
                self.odd_footer.value(),
                self.even_header.value(),
                self.even_footer.value(),
                self.first_header.value(),
                self.first_footer.value(),
            ]
            .iter()
            .any(|text| text.contains("&G"))
    }

    #[inline]
    pub(crate) fn has_param(&self) -> bool {
        self.different_odd_even.has_value()
            || self.different_first.has_value()
            || self.scale_with_doc.has_value()
            || self.align_with_margins.has_value()
            || self.has_header_or_footer()
    }

    #[inline]
    fn has_header_or_footer(&self) -> bool {
        self.odd_header.has_param()
            || self.odd_footer.has_param()
            || self.even_header.has_param()
            || self.even_footer.has_param()
            || self.first_header.has_param()
            || self.first_footer.has_param()
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        empty_flag: bool,
    ) -> crate::Result<()> {
        set_string_from_xml!(self, e, different_odd_even, "differentOddEven");
        set_string_from_xml!(self, e, different_first, "differentFirst");
        set_string_from_xml!(self, e, scale_with_doc, "scaleWithDoc");
        set_string_from_xml!(self, e, align_with_margins, "alignWithMargins");

        if empty_flag {
            return Ok(());
        }

        xml_read_loop!(
            reader,
            Event::Start(ref e) => {
                match e.name().into_inner() {
                b"oddHeader" => {
                    self.odd_header.set_attributes(reader, e)?;
                }
                b"oddFooter" => {
                    self.odd_footer.set_attributes(reader, e)?;
                }
                b"evenHeader" => {
                    self.even_header.set_attributes(reader, e)?;
                }
                b"evenFooter" => {
                    self.even_footer.set_attributes(reader, e)?;
                }
                b"firstHeader" => {
                    self.first_header.set_attributes(reader, e)?;
                }
                b"firstFooter" => {
                    self.first_footer.set_attributes(reader, e)?;
                }
                _ => (),
                }
            },
            Event::End(ref e) => {
                if e.name().into_inner() == b"headerFooter" {
                    return Ok(())
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "headerFooter")
        );
    }

    /// Reads the drawing that `legacyDrawingHF` refers to.
    pub(crate) fn set_vml_drawing(&mut self, r_id: &str, raw_worksheet: &RawWorksheet) {
        let relationship = raw_worksheet
            .worksheet_relationships()
            .and_then(|rels| rels.find_relationship_by_rid(r_id));
        // A drawing without relationships has no pictures.
        if let Some(relationship) = relationship
            && relationship.get_type() == VML_DRAWING_NS
            && let Some(rels) = raw_worksheet.vml_drawing_relationships(relationship.raw_file())
        {
            self.vml_drawing = relationship.raw_file().clone();
            self.vml_drawing_rels = rels.clone();
            // Pictures that are missing from the file cannot be written back.
            self.vml_drawing_rels
                .relationship_list_mut()
                .retain(|rel| rel.target_mode() == "External" || rel.raw_file().has_file_data());
        }
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        if self.has_param() {
            // headerFooter
            let mut attributes: crate::structs::AttrCollection = Vec::new();
            if self.different_odd_even.has_value() {
                attributes
                    .push(("differentOddEven", self.different_odd_even.value_string()).into());
            }
            if self.different_first.has_value() {
                attributes.push(("differentFirst", self.different_first.value_string()).into());
            }
            if self.scale_with_doc.has_value() {
                attributes.push(("scaleWithDoc", self.scale_with_doc.value_string()).into());
            }
            if self.align_with_margins.has_value() {
                attributes
                    .push(("alignWithMargins", self.align_with_margins.value_string()).into());
            }

            if !self.has_header_or_footer() {
                write_start_tag(writer, "headerFooter", attributes, true);
                return;
            }
            write_start_tag(writer, "headerFooter", attributes, false);

            // oddHeader
            self.odd_header().write_to(writer);

            // oddFooter
            self.odd_footer().write_to(writer);

            // evenHeader
            self.even_header().write_to(writer);

            // evenFooter
            self.even_footer().write_to(writer);

            // firstHeader
            self.first_header().write_to(writer);

            // firstFooter
            self.first_footer().write_to(writer);

            write_end_tag(writer, "headerFooter");
        }
    }
}
