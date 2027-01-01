// autoFilter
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
    ColumnReference,
    Range,
};
use crate::{
    FilterColumn,
    XlsxError,
    XlsxErrorKind,
    helper::coordinate,
    reader::driver::{
        get_attribute,
        try_xml_read_loop,
    },
    traits::AdjustmentCoordinate,
    writer::driver::{
        write_end_tag,
        write_start_tag,
    },
};

#[derive(Clone, Default, Debug)]
pub struct AutoFilter {
    range:          Range,
    filter_columns: Vec<FilterColumn>,
}

impl AutoFilter {
    #[inline]
    #[must_use]
    pub fn range(&self) -> &Range {
        &self.range
    }

    #[inline]
    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use range()")]
    pub fn get_range(&self) -> &Range {
        self.range()
    }

    #[inline]
    pub fn range_mut(&mut self) -> &mut Range {
        &mut self.range
    }

    #[inline]
    #[deprecated(since = "3.0.0", note = "Use range_mut()")]
    pub fn get_range_mut(&mut self) -> &mut Range {
        self.range_mut()
    }

    #[inline]
    pub fn set_range<S: Into<String>>(&mut self, value: S) {
        let mut range = Range::default();
        range.set_range(value.into());
        self.range = range;
    }

    #[inline]
    #[must_use]
    pub fn filter_columns(&self) -> &[FilterColumn] {
        &self.filter_columns
    }

    #[inline]
    pub fn filter_columns_mut(&mut self) -> &mut Vec<FilterColumn> {
        &mut self.filter_columns
    }

    #[inline]
    pub fn add_filter_column(&mut self, value: FilterColumn) -> &mut Self {
        self.filter_columns.push(value);
        self
    }

    #[inline]
    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        empty_flg: bool,
    ) -> crate::Result<()> {
        if let Some(v) = get_attribute(e, b"ref") {
            self.range.set_range(v);
        }

        if empty_flg {
            return Ok(());
        }

        try_xml_read_loop!(
            reader,
            ref n @ (Event::Empty(ref e) | Event::Start(ref e)) => {
                let is_empty = matches!(n, Event::Empty(_));
                if e.name().into_inner() == b"filterColumn" {
                    let mut obj = FilterColumn::default();
                    obj.set_attributes(reader, e, is_empty)?;
                    self.add_filter_column(obj);
                } else if !is_empty {
                    reader.read_to_end_into(e.name(), &mut Vec::new())?;
                }
            },
            Event::End(_) => return Ok(()),
            Event::Eof => return Err(XlsxError::new(XlsxErrorKind::Xml))
        );
    }

    fn adjust_columns(&mut self, start: Option<u32>, adjust: impl Fn(u32) -> Option<u32>) {
        let (Some(start), Some(new_start)) = (start, self.range.coordinate_start_col()) else {
            return;
        };
        // colId is relative to the first column of the filter range.
        self.filter_columns.retain_mut(|column| {
            let id = start
                .checked_add(column.column_id())
                .and_then(&adjust)
                .and_then(|n| n.checked_sub(new_start.num()));
            if let Some(id) = id {
                column.set_font(id);
                true
            } else {
                false
            }
        });
    }

    #[inline]
    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        let empty_flg = self.filter_columns.is_empty();

        // autoFilter
        let attributes: crate::structs::AttrCollection = vec![("ref", self.range.range()).into()];
        write_start_tag(writer, "autoFilter", attributes, empty_flg);
        if empty_flg {
            return;
        }

        for obj in &self.filter_columns {
            obj.write_to(writer);
        }

        write_end_tag(writer, "autoFilter");
    }
}
impl AdjustmentCoordinate for AutoFilter {
    #[inline]
    fn adjustment_insert_coordinate(
        &mut self,
        root_col_num: u32,
        offset_col_num: u32,
        root_row_num: u32,
        offset_row_num: u32,
    ) {
        let start = self.range.coordinate_start_col().map(ColumnReference::num);
        self.range.adjustment_insert_coordinate(
            root_col_num,
            offset_col_num,
            root_row_num,
            offset_row_num,
        );
        if offset_col_num != 0 {
            self.adjust_columns(start, |n| {
                Some(coordinate::adjustment_insert_coordinate(
                    n,
                    root_col_num,
                    offset_col_num,
                ))
            });
        }
    }

    #[inline]
    fn adjustment_remove_coordinate(
        &mut self,
        root_col_num: u32,
        offset_col_num: u32,
        root_row_num: u32,
        offset_row_num: u32,
    ) {
        let start = self.range.coordinate_start_col().map(ColumnReference::num);
        self.range.adjustment_remove_coordinate(
            root_col_num,
            offset_col_num,
            root_row_num,
            offset_row_num,
        );
        if offset_col_num != 0 {
            self.adjust_columns(start, |n| {
                if coordinate::is_remove_coordinate(n, root_col_num, offset_col_num) {
                    return None;
                }
                Some(coordinate::adjustment_remove_coordinate(
                    n,
                    root_col_num,
                    offset_col_num,
                ))
            });
        }
    }
}
