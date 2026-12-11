// a:prstDash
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
    super::EnumValue,
    PresetLineDashValues,
};
use crate::{
    reader::driver::{
        get_attribute,
        xml_read_loop,
    },
    writer::driver::write_start_tag,
};

#[derive(Clone, Default, Debug)]
pub struct PresetDash {
    val: EnumValue<PresetLineDashValues>,
}

impl PresetDash {
    #[inline]
    #[must_use]
    pub fn val(&self) -> &PresetLineDashValues {
        self.val.value()
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use val()")]
    pub fn get_val(&self) -> &PresetLineDashValues {
        self.val()
    }

    #[inline]
    pub fn set_val(&mut self, value: PresetLineDashValues) -> &mut PresetDash {
        self.val.set_value(value);
        self
    }

    #[inline]
    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        empty_flag: bool,
    ) {
        if let Some(value) = get_attribute(e, b"val") {
            self.val.set_value_string(value);
        }

        if empty_flag {
            return;
        }

        xml_read_loop!(
            reader,
            Event::End(ref e) => {
                if e.name().into_inner() == b"a:prstDash" {
                    return;
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "a:prstDash")
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        // a:prstDash
        write_start_tag(
            writer,
            "a:prstDash",
            vec![("val", self.val.value_string()).into()],
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_preset_dash_value_round_trips() {
        for xml in ["<a:prstDash/>", "<a:prstDash></a:prstDash>"] {
            let mut reader = Reader::from_str(xml);
            let event = reader.read_event().unwrap();
            let (element, empty) = match event {
                Event::Empty(element) => (element, true),
                Event::Start(element) => (element, false),
                _ => panic!("expected preset dash"),
            };
            let mut dash = PresetDash::default();
            dash.set_attributes(&mut reader, &element, empty);
            assert!(matches!(dash.val(), PresetLineDashValues::Solid));
            assert!(matches!(reader.read_event().unwrap(), Event::Eof));

            let mut writer = Writer::new(Cursor::new(Vec::new()));
            dash.write_to(&mut writer);
            assert_eq!(
                String::from_utf8(writer.into_inner().into_inner()).unwrap(),
                r#"<a:prstDash val="solid"/>"#
            );
        }
    }

    #[test]
    fn explicit_preset_dash_value_is_preserved() {
        let mut reader = Reader::from_str(r#"<a:prstDash val="dash"/>"#);
        let Event::Empty(element) = reader.read_event().unwrap() else {
            panic!("expected preset dash");
        };
        let mut dash = PresetDash::default();
        dash.set_attributes(&mut reader, &element, true);
        assert!(matches!(dash.val(), PresetLineDashValues::Dash));
    }
}
