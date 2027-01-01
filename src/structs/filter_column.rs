// filterColumn
use std::io::Cursor;

use quick_xml::{
    Reader,
    Writer,
    events::{
        BytesStart,
        Event,
    },
};

use super::{
    BooleanValue,
    UInt32Value,
};
use crate::{
    XlsxError,
    XlsxErrorKind,
    reader::driver::{
        get_attribute,
        set_string_from_xml,
        try_xml_read_loop,
    },
    writer::driver::{
        write_end_tag,
        write_start_tag,
    },
};

/// Saving a workbook keeps list and custom filter criteria. Editing cells
/// does not reapply the criteria or change which rows are hidden.
#[derive(Clone, Default, Debug)]
pub struct FilterColumn {
    column_id:     UInt32Value,
    hidden_button: BooleanValue,
    criteria:      Option<FilterCriteria>,
}

impl FilterColumn {
    #[inline]
    #[must_use]
    pub fn column_id(&self) -> u32 {
        self.column_id.value()
    }

    #[inline]
    pub fn set_font(&mut self, value: u32) -> &mut Self {
        self.column_id.set_value(value);
        self
    }

    #[inline]
    #[must_use]
    pub fn hidden_button(&self) -> bool {
        self.hidden_button.value()
    }

    #[inline]
    pub fn set_hidden_button(&mut self, value: bool) -> &mut Self {
        self.hidden_button.set_value(value);
        self
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        empty: bool,
    ) -> crate::Result<()> {
        set_string_from_xml!(self, e, column_id, "colId");
        set_string_from_xml!(self, e, hidden_button, "hiddenButton");
        if empty {
            return Ok(());
        }

        try_xml_read_loop!(
            reader,
            ref n @ (Event::Empty(ref e) | Event::Start(ref e)) => {
                let empty = matches!(n, Event::Empty(_));
                if matches!(e.name().as_ref(), b"filters" | b"customFilters") {
                    self.criteria = FilterCriteria::read(reader, e, empty)?;
                } else if !empty {
                    reader.read_to_end_into(e.name(), &mut Vec::new())?;
                }
            },
            Event::End(_) => return Ok(()),
            Event::Eof => return Err(XlsxError::new(XlsxErrorKind::Xml))
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        let mut attributes: crate::structs::AttrCollection = Vec::new();
        if self.column_id.has_value() {
            attributes.push(("colId", self.column_id.value_string()).into());
        }
        if self.hidden_button.has_value() {
            attributes.push(("hiddenButton", self.hidden_button.value_string()).into());
        }

        // filterColumn
        write_start_tag(writer, "filterColumn", attributes, self.criteria.is_none());
        if let Some(criteria) = &self.criteria {
            criteria.write_to(writer);
            write_end_tag(writer, "filterColumn");
        }
    }
}

#[derive(Clone, Debug)]
struct FilterCriteria {
    group: BytesStart<'static>,
    items: Vec<BytesStart<'static>>,
}

impl FilterCriteria {
    fn read<R: std::io::BufRead>(
        reader: &mut Reader<R>,
        group: &BytesStart,
        empty: bool,
    ) -> crate::Result<Option<Self>> {
        let custom = group.name().as_ref() == b"customFilters";
        let group = if custom {
            Self::tag(group, "customFilters", &["and"])?
        } else {
            Self::tag(group, "filters", &["blank", "calendarType"])?
        };
        let mut criteria = Self {
            group,
            items: Vec::new(),
        };
        if empty {
            return Ok(Some(criteria));
        }

        try_xml_read_loop!(
            reader,
            ref n @ (Event::Empty(ref e) | Event::Start(ref e)) => {
                if matches!(n, Event::Start(_)) {
                    reader.read_to_end_into(e.name(), &mut Vec::new())?;
                }
                let item = match (custom, e.name().as_ref()) {
                    (false, b"filter") => Self::tag(e, "filter", &["val"])?,
                    (false, b"dateGroupItem") => Self::tag(e, "dateGroupItem", &[
                        "year", "month", "day", "hour", "minute", "second", "dateTimeGrouping"
                    ])?,
                    (true, b"customFilter") => Self::tag(e, "customFilter", &["operator", "val"])?,
                    _ => {
                        reader.read_to_end_into(criteria.group.name(), &mut Vec::new())?;
                        return Ok(None);
                    }
                };
                criteria.items.push(item);
            },
            Event::End(_) => return Ok(Some(criteria)),
            Event::Eof => return Err(XlsxError::new(XlsxErrorKind::Xml))
        );
    }

    fn tag(
        e: &BytesStart,
        name: &'static str,
        keys: &[&str],
    ) -> crate::Result<BytesStart<'static>> {
        let mut tag = BytesStart::new(name);
        for attr in e.attributes() {
            let attr = attr?;
            if keys.iter().any(|key| key.as_bytes() == attr.key.as_ref()) {
                let value = attr.decoded_and_normalized_value(
                    quick_xml::XmlVersion::Implicit1_0,
                    e.decoder(),
                )?;
                // Literal line breaks and tabs become spaces in XML attributes.
                let escaped = quick_xml::escape::escape(value)
                    .replace('\n', "&#10;")
                    .replace('\r', "&#13;")
                    .replace('\t', "&#9;");
                tag.push_attribute((attr.key.as_ref(), escaped.as_bytes()));
            }
        }
        Ok(tag)
    }

    fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        if self.items.is_empty() {
            writer
                .write_event(Event::Empty(self.group.borrow()))
                .unwrap();
            return;
        }
        writer
            .write_event(Event::Start(self.group.borrow()))
            .unwrap();
        for item in &self.items {
            writer.write_event(Event::Empty(item.borrow())).unwrap();
        }
        writer.write_event(Event::End(self.group.to_end())).unwrap();
    }
}
