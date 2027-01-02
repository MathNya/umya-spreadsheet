use std::{
    borrow::Cow,
    io::Cursor,
};

use quick_xml::{
    Reader,
    Writer,
    events::{
        BytesStart,
        Event,
    },
};

use crate::{
    XlsxErrorContext as _,
    reader::driver::{
        get_attribute,
        xml_read_loop,
    },
    structs::{
        StringValue,
        custom_properties::CustomDocumentPropertyValue,
    },
    writer::driver::{
        write_end_tag,
        write_start_tag,
        write_text_node,
    },
};

#[derive(Default, Debug, Clone)]
pub struct CustomDocumentProperty {
    name:                           StringValue,
    link_target:                    StringValue,
    custom_document_property_value: CustomDocumentPropertyValue,
}

impl CustomDocumentProperty {
    #[inline]
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.value_str()
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use name()")]
    pub fn get_name(&self) -> &str {
        self.name()
    }

    #[inline]
    pub fn set_name<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.name.set_value(value);
        self
    }

    #[inline]
    #[must_use]
    pub fn link_target(&self) -> &str {
        self.link_target.value_str()
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use link_target()")]
    pub fn get_link_target(&self) -> &str {
        self.link_target()
    }

    #[inline]
    pub fn set_link_target<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.link_target.set_value(value);
        self
    }

    #[inline]
    #[must_use]
    pub fn value(&self) -> Cow<'static, str> {
        self.custom_document_property_value.to_string().into()
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use value()")]
    pub fn get_value(&self) -> Cow<'static, str> {
        self.value()
    }

    /// Returns the value of an integer property (`vt:i4`).
    ///
    /// Decimal properties (`vt:r8`) give `None`, also when they hold a whole
    /// number. Use [`Self::value`] to read them.
    #[inline]
    #[must_use]
    pub fn value_number(&self) -> Option<i32> {
        self.custom_document_property_value.number()
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use value_number()")]
    pub fn get_value_number(&self) -> Option<i32> {
        self.value_number()
    }

    #[inline]
    #[must_use]
    pub fn value_bool(&self) -> Option<bool> {
        self.custom_document_property_value.bool()
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use value_bool()")]
    pub fn get_value_bool(&self) -> Option<bool> {
        self.value_bool()
    }

    #[inline]
    pub fn set_value_string<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.custom_document_property_value =
            CustomDocumentPropertyValue::String(value.into().into_boxed_str());
        self
    }

    #[inline]
    pub fn set_value_number<T>(&mut self, value: T) -> &mut Self
    where
        T: Into<i32>,
    {
        self.custom_document_property_value = CustomDocumentPropertyValue::Numeric(value.into());
        self
    }

    #[inline]
    pub fn set_value_date(&mut self, year: i32, month: i32, day: i32) -> &mut Self {
        let value = format!("{year:>04}-{month:>02}-{day:>02}T10:00:00Z");
        self.custom_document_property_value =
            CustomDocumentPropertyValue::Date(value.into_boxed_str());
        self
    }

    #[inline]
    pub fn set_value_date_manual<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.custom_document_property_value =
            CustomDocumentPropertyValue::Date(value.into().into_boxed_str());
        self
    }

    #[inline]
    pub fn set_value_bool(&mut self, value: bool) -> &mut Self {
        self.custom_document_property_value = CustomDocumentPropertyValue::Bool(value);
        self
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        empty_flag: bool,
    ) -> crate::Result<()> {
        for (attr, field) in [
            ("name", &mut self.name),
            ("linkTarget", &mut self.link_target),
        ] {
            if let Some(value) = get_attribute(e, attr.as_bytes()) {
                field.set_value_string(value);
            }
        }

        if empty_flag {
            return Ok(());
        }

        xml_read_loop!(
            reader,
            Event::Start(ref e) => {
                match e.name().into_inner(){
                    b"vt:lpwstr" =>{
                        let mut buf = Vec::new();
                        let text = crate::helper::utils::unescape_xml_text(
                            &reader.read_text_into(e.name(), &mut buf).unwrap()
                        ).context("failed to unescape `vt:lpwstr`")?;
                        self.set_value_string(text);
                    }
                    b"vt:filetime" =>{
                        let mut buf = Vec::new();
                        let text = crate::helper::utils::unescape_xml_text(
                            &reader.read_text_into(e.name(), &mut buf).unwrap()
                        ).context("failed to unescape `vt:filetime`")?;
                        self.set_value_date_manual(text);
                    }
                    b"vt:i4"=> {
                        let mut buf = Vec::new();
                        let text = crate::helper::utils::unescape_xml_text(
                            &reader.read_text_into(e.name(), &mut buf).unwrap()
                        ).context("failed to unescape `vt:i4`")?;
                        self.set_value_number(text.parse::<i32>().unwrap());
                    }
                    b"vt:r8" => {
                        let mut buf = Vec::new();
                        let text = crate::helper::utils::unescape_xml_text(
                            &reader.read_text_into(e.name(), &mut buf)?
                        ).context("failed to unescape `vt:r8`")?;
                        self.custom_document_property_value =
                            CustomDocumentPropertyValue::Double(text.into_boxed_str());
                    }
                    b"vt:bool"=> {
                        let mut buf = Vec::new();
                        let text = crate::helper::utils::unescape_xml_text(
                            &reader.read_text_into(e.name(), &mut buf).unwrap()
                        ).context("failed to unescape `vt:bool`")?;
                        self.set_value_bool(matches!(text.as_str(), "true" | "1"));
                    }
                    _=>{}
                }
            },
            Event::End(ref e) => {
                if e.name().into_inner() == b"property" {return Ok(())}
            },
            Event::Eof => panic!("Error: Could not find {} end element", "property")
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>, pid: i32) {
        let is_inner = self.custom_document_property_value.tag().is_some();

        // property
        let mut attributes: crate::structs::AttrCollection = Vec::new();

        attributes.push(("fmtid", r"{D5CDD505-2E9C-101B-9397-08002B2CF9AE}").into());

        let pid_str = pid.to_string();
        attributes.push(("pid", &pid_str).into());

        if self.name.has_value() {
            attributes.push(("name", self.name.value_str()).into());
        }

        if self.link_target.has_value() {
            attributes.push(("linkTarget", self.link_target.value_str()).into());
        }

        write_start_tag(writer, "property", attributes, !is_inner);

        if is_inner {
            let tag = self.custom_document_property_value.tag().unwrap();
            let value_str = self.custom_document_property_value.to_string();
            write_start_tag(writer, tag, vec![], !is_inner);
            write_text_node(writer, &value_str);
            write_end_tag(writer, tag);

            write_end_tag(writer, "property");
        }
    }
}
