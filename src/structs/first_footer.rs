// firstFooter
use std::io::Cursor;

use quick_xml::{
    Reader,
    Writer,
    events::BytesStart,
};

use crate::{
    XlsxErrorContext as _,
    structs::StringValue,
    writer::driver::{
        write_end_tag,
        write_start_tag,
        write_text_node,
    },
};

#[derive(Clone, Default, Debug)]
pub struct FirstFooter {
    value: StringValue,
}

impl FirstFooter {
    #[inline]
    #[must_use]
    pub fn value(&self) -> &str {
        self.value.value_str()
    }

    #[inline]
    pub fn set_value<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.value.set_value(value);
        self
    }

    #[inline]
    pub(crate) fn has_param(&self) -> bool {
        self.value.has_value()
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
    ) -> crate::Result<()> {
        let mut buf = Vec::new();
        let text = reader.read_text_into(e.name(), &mut buf).unwrap();
        self.set_value(
            crate::helper::utils::unescape_xml_text(&text)
                .context("failed to unescape xml text")?,
        );
        Ok(())
    }

    #[inline]
    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        if self.has_param() {
            // firstFooter
            write_start_tag(writer, "firstFooter", vec![], false);
            write_text_node(writer, self.value.value_str());
            write_end_tag(writer, "firstFooter");
        }
    }
}
