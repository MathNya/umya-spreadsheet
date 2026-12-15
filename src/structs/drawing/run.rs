use std::io::Cursor;

use quick_xml::{
    Reader,
    Writer,
    events::{
        BytesStart,
        Event,
    },
};

use super::run_properties::RunProperties;
use crate::{
    XlsxErrorContext as _,
    reader::driver::xml_read_loop,
    writer::driver::{
        write_end_tag,
        write_start_tag,
        write_text_node,
    },
};

#[derive(Clone, Default, Debug)]
pub struct Run {
    text:           Box<str>,
    run_properties: RunProperties,
}

impl Run {
    #[inline]
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use text()")]
    pub fn get_text(&self) -> &str {
        self.text()
    }

    #[inline]
    pub fn set_text<S: Into<String>>(&mut self, value: S) {
        self.text = value.into().into_boxed_str();
    }

    #[inline]
    #[must_use]
    pub fn run_properties(&self) -> &RunProperties {
        &self.run_properties
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use run_properties()")]
    pub fn get_run_properties(&self) -> &RunProperties {
        self.run_properties()
    }

    #[inline]
    pub fn run_properties_mut(&mut self) -> &mut RunProperties {
        &mut self.run_properties
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use run_properties_mut()")]
    pub fn get_run_properties_mut(&mut self) -> &mut RunProperties {
        self.run_properties_mut()
    }

    #[inline]
    pub fn set_run_properties(&mut self, value: RunProperties) {
        self.run_properties = value;
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        _e: &BytesStart,
    ) -> crate::Result<()> {
        xml_read_loop!(
            reader,
            ref n @ (Event::Empty(ref e) | Event::Start(ref e)) => {
                let is_empty = matches!(n, Event::Empty(_));
                match e.name().into_inner(){
                    b"a:rPr"=> {
                        self.run_properties.set_attributes(reader, e, is_empty);
                    }
                    b"a:t"=> {
                        if !is_empty {
                            let mut buf = Vec::new();
                            let text = crate::helper::utils::unescape_xml_text(
                                &reader.read_text_into(e.name(), &mut buf).unwrap()
                            ).context("failed to unescape `t`")?;
                            self.set_text(text);
                        }
                    }
                    _=>{}
                }
            },
            Event::End(ref e) => {
                if e.name().0 == b"a:r" {
                    return Ok(());
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "a:r")
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        // a:r
        write_start_tag(writer, "a:r", vec![], false);

        // a:rPr
        self.run_properties.write_to_rpr(writer);

        // a:t
        write_start_tag(writer, "a:t", vec![], false);
        write_text_node(writer, &*self.text);
        write_end_tag(writer, "a:t");

        write_end_tag(writer, "a:r");
    }
}
