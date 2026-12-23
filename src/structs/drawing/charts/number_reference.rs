use std::io::Cursor;

use quick_xml::{
    Reader,
    Writer,
    events::{
        BytesStart,
        Event,
    },
};

// c:numRef
use super::Formula;
use super::NumberingCache;
use crate::{
    reader::driver::xml_read_loop,
    structs::Workbook,
    writer::driver::{
        write_end_tag,
        write_start_tag,
    },
};

#[derive(Clone, Default, Debug)]
pub struct NumberReference {
    formula:         Formula,
    numbering_cache: NumberingCache,
}

impl NumberReference {
    #[must_use]
    pub fn formula(&self) -> &Formula {
        &self.formula
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use formula()")]
    pub fn get_formula(&self) -> &Formula {
        self.formula()
    }

    pub fn formula_mut(&mut self) -> &mut Formula {
        &mut self.formula
    }

    #[deprecated(since = "3.0.0", note = "Use formula_mut()")]
    pub fn get_formula_mut(&mut self) -> &mut Formula {
        self.formula_mut()
    }

    pub fn set_formula(&mut self, value: Formula) -> &mut NumberReference {
        self.formula = value;
        self
    }

    #[must_use]
    pub fn numbering_cache(&self) -> &NumberingCache {
        &self.numbering_cache
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use numbering_cache()")]
    pub fn get_numbering_cache(&self) -> &NumberingCache {
        self.numbering_cache()
    }

    pub fn numbering_cache_mut(&mut self) -> &mut NumberingCache {
        &mut self.numbering_cache
    }

    #[deprecated(since = "3.0.0", note = "Use numbering_cache_mut()")]
    pub fn get_numbering_cache_mut(&mut self) -> &mut NumberingCache {
        self.numbering_cache_mut()
    }

    pub fn set_numbering_cache(&mut self, value: NumberingCache) -> &mut NumberReference {
        self.numbering_cache = value;
        self
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        _e: &BytesStart,
    ) -> crate::Result<()> {
        xml_read_loop!(
            reader,
            Event::Start(ref e) => match e.name().0 {
                b"c:f" => {
                    self.formula.set_attributes(reader, e)?;
                }
                b"c:numCache" => {
                    self.numbering_cache.set_attributes(reader, e)?;
                }
                _ => (),
            },
            Event::End(ref e) => {
                if e.name().0 == b"c:numRef" {
                    return Ok(());
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "c:numRef"),
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>, wb: &Workbook) {
        // c:numRef
        write_start_tag(writer, "c:numRef", vec![], false);

        // c:f
        self.formula.write_to(writer);

        // c:numCache
        self.numbering_cache
            .write_to(writer, self.formula().address(), wb);

        write_end_tag(writer, "c:numRef");
    }
}
