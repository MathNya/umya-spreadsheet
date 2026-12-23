use std::io::Cursor;

use quick_xml::{
    Reader,
    Writer,
    events::{
        BytesStart,
        Event,
    },
};

// c:catAx
use super::AutoLabeled;
use super::{
    AxisId,
    AxisPosition,
    Crosses,
    CrossingAxis,
    Delete,
    LabelAlignment,
    LabelOffset,
    MajorGridlines,
    MajorTickMark,
    MinorTickMark,
    NoMultiLevelLabels,
    Scaling,
    ShapeProperties,
    TextProperties,
    TickLabelPosition,
    Title,
};
use crate::{
    Workbook,
    reader::driver::xml_read_loop,
    writer::driver::{
        write_end_tag,
        write_start_tag,
    },
};

#[derive(Clone, Default, Debug)]
pub struct CategoryAxis {
    axis_id:               AxisId,
    scaling:               Scaling,
    delete:                Delete,
    axis_position:         AxisPosition,
    title:                 Option<Title>,
    major_gridlines:       Option<MajorGridlines>,
    major_tick_mark:       MajorTickMark,
    minor_tick_mark:       MinorTickMark,
    tick_label_position:   TickLabelPosition,
    crossing_axis:         CrossingAxis,
    crosses:               Crosses,
    auto_labeled:          AutoLabeled,
    label_alignment:       LabelAlignment,
    label_offset:          LabelOffset,
    no_multi_level_labels: NoMultiLevelLabels,
    shape_properties:      Option<ShapeProperties>,
    text_properties:       Option<TextProperties>,
}

impl CategoryAxis {
    #[must_use]
    pub fn axis_id(&self) -> &AxisId {
        &self.axis_id
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use axis_id()")]
    pub fn get_axis_id(&self) -> &AxisId {
        self.axis_id()
    }

    pub fn axis_id_mut(&mut self) -> &mut AxisId {
        &mut self.axis_id
    }

    #[deprecated(since = "3.0.0", note = "Use axis_id_mut()")]
    pub fn get_axis_id_mut(&mut self) -> &mut AxisId {
        self.axis_id_mut()
    }

    pub fn set_axis_id(&mut self, value: AxisId) -> &mut Self {
        self.axis_id = value;
        self
    }

    #[must_use]
    pub fn scaling(&self) -> &Scaling {
        &self.scaling
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use scaling()")]
    pub fn get_scaling(&self) -> &Scaling {
        self.scaling()
    }

    pub fn scaling_mut(&mut self) -> &mut Scaling {
        &mut self.scaling
    }

    #[deprecated(since = "3.0.0", note = "Use scaling_mut()")]
    pub fn get_scaling_mut(&mut self) -> &mut Scaling {
        self.scaling_mut()
    }

    pub fn set_scaling(&mut self, value: Scaling) -> &mut Self {
        self.scaling = value;
        self
    }

    #[must_use]
    pub fn delete(&self) -> &Delete {
        &self.delete
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use delete()")]
    pub fn get_delete(&self) -> &Delete {
        self.delete()
    }

    pub fn delete_mut(&mut self) -> &mut Delete {
        &mut self.delete
    }

    #[deprecated(since = "3.0.0", note = "Use delete_mut()")]
    pub fn get_delete_mut(&mut self) -> &mut Delete {
        self.delete_mut()
    }

    pub fn set_delete(&mut self, value: Delete) -> &mut Self {
        self.delete = value;
        self
    }

    #[must_use]
    pub fn axis_position(&self) -> &AxisPosition {
        &self.axis_position
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use axis_position()")]
    pub fn get_axis_position(&self) -> &AxisPosition {
        self.axis_position()
    }

    pub fn axis_position_mut(&mut self) -> &mut AxisPosition {
        &mut self.axis_position
    }

    #[deprecated(since = "3.0.0", note = "Use axis_position_mut()")]
    pub fn get_axis_position_mut(&mut self) -> &mut AxisPosition {
        self.axis_position_mut()
    }

    pub fn set_axis_position(&mut self, value: AxisPosition) -> &mut Self {
        self.axis_position = value;
        self
    }

    #[must_use]
    pub fn title(&self) -> Option<&Title> {
        self.title.as_ref()
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use title()")]
    pub fn get_title(&self) -> Option<&Title> {
        self.title()
    }

    pub fn title_mut(&mut self) -> Option<&mut Title> {
        self.title.as_mut()
    }

    #[deprecated(since = "3.0.0", note = "Use title_mut()")]
    pub fn get_title_mut(&mut self) -> Option<&mut Title> {
        self.title_mut()
    }

    pub fn set_title(&mut self, value: Title) -> &mut Self {
        self.title = Some(value);
        self
    }

    #[must_use]
    pub fn major_gridlines(&self) -> Option<&MajorGridlines> {
        self.major_gridlines.as_ref()
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use major_gridlines()")]
    pub fn get_major_gridlines(&self) -> Option<&MajorGridlines> {
        self.major_gridlines()
    }

    pub fn major_gridlines_mut(&mut self) -> Option<&mut MajorGridlines> {
        self.major_gridlines.as_mut()
    }

    #[deprecated(since = "3.0.0", note = "Use major_gridlines_mut()")]
    pub fn get_major_gridlines_mut(&mut self) -> Option<&mut MajorGridlines> {
        self.major_gridlines_mut()
    }

    pub fn set_major_gridlines(&mut self, value: MajorGridlines) -> &mut Self {
        self.major_gridlines = Some(value);
        self
    }

    #[must_use]
    pub fn major_tick_mark(&self) -> &MajorTickMark {
        &self.major_tick_mark
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use major_tick_mark()")]
    pub fn get_major_tick_mark(&self) -> &MajorTickMark {
        self.major_tick_mark()
    }

    pub fn major_tick_mark_mut(&mut self) -> &mut MajorTickMark {
        &mut self.major_tick_mark
    }

    #[deprecated(since = "3.0.0", note = "Use major_tick_mark_mut()")]
    pub fn get_major_tick_mark_mut(&mut self) -> &mut MajorTickMark {
        self.major_tick_mark_mut()
    }

    pub fn set_major_tick_mark(&mut self, value: MajorTickMark) -> &mut Self {
        self.major_tick_mark = value;
        self
    }

    #[must_use]
    pub fn minor_tick_mark(&self) -> &MinorTickMark {
        &self.minor_tick_mark
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use minor_tick_mark()")]
    pub fn get_minor_tick_mark(&self) -> &MinorTickMark {
        self.minor_tick_mark()
    }

    pub fn minor_tick_mark_mut(&mut self) -> &mut MinorTickMark {
        &mut self.minor_tick_mark
    }

    #[deprecated(since = "3.0.0", note = "Use minor_tick_mark_mut()")]
    pub fn get_minor_tick_mark_mut(&mut self) -> &mut MinorTickMark {
        self.minor_tick_mark_mut()
    }

    pub fn set_minor_tick_mark(&mut self, value: MinorTickMark) -> &mut Self {
        self.minor_tick_mark = value;
        self
    }

    #[must_use]
    pub fn tick_label_position(&self) -> &TickLabelPosition {
        &self.tick_label_position
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use tick_label_position()")]
    pub fn get_tick_label_position(&self) -> &TickLabelPosition {
        self.tick_label_position()
    }

    pub fn tick_label_position_mut(&mut self) -> &mut TickLabelPosition {
        &mut self.tick_label_position
    }

    #[deprecated(since = "3.0.0", note = "Use tick_label_position_mut()")]
    pub fn get_tick_label_position_mut(&mut self) -> &mut TickLabelPosition {
        self.tick_label_position_mut()
    }

    pub fn set_tick_label_position(&mut self, value: TickLabelPosition) -> &mut Self {
        self.tick_label_position = value;
        self
    }

    #[must_use]
    pub fn tick_crossing_axis(&self) -> &CrossingAxis {
        &self.crossing_axis
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use tick_crossing_axis()")]
    pub fn get_tick_crossing_axis(&self) -> &CrossingAxis {
        self.tick_crossing_axis()
    }

    pub fn tick_crossing_axis_mut(&mut self) -> &mut CrossingAxis {
        &mut self.crossing_axis
    }

    #[deprecated(since = "3.0.0", note = "Use tick_crossing_axis_mut()")]
    pub fn get_tick_crossing_axis_mut(&mut self) -> &mut CrossingAxis {
        self.tick_crossing_axis_mut()
    }

    pub fn set_tick_crossing_axis(&mut self, value: CrossingAxis) -> &mut Self {
        self.crossing_axis = value;
        self
    }

    #[must_use]
    pub fn crosses(&self) -> &Crosses {
        &self.crosses
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use crosses()")]
    pub fn get_crosses(&self) -> &Crosses {
        self.crosses()
    }

    pub fn crosses_mut(&mut self) -> &mut Crosses {
        &mut self.crosses
    }

    #[deprecated(since = "3.0.0", note = "Use crosses_mut()")]
    pub fn get_crosses_mut(&mut self) -> &mut Crosses {
        self.crosses_mut()
    }

    pub fn set_crosses(&mut self, value: Crosses) -> &mut Self {
        self.crosses = value;
        self
    }

    #[must_use]
    pub fn auto_labeled(&self) -> &AutoLabeled {
        &self.auto_labeled
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use auto_labeled()")]
    pub fn get_auto_labeled(&self) -> &AutoLabeled {
        self.auto_labeled()
    }

    pub fn auto_labeled_mut(&mut self) -> &mut AutoLabeled {
        &mut self.auto_labeled
    }

    #[deprecated(since = "3.0.0", note = "Use auto_labeled_mut()")]
    pub fn get_auto_labeled_mut(&mut self) -> &mut AutoLabeled {
        self.auto_labeled_mut()
    }

    pub fn set_auto_labeled(&mut self, value: AutoLabeled) -> &mut Self {
        self.auto_labeled = value;
        self
    }

    #[must_use]
    pub fn label_alignment(&self) -> &LabelAlignment {
        &self.label_alignment
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use label_alignment()")]
    pub fn get_label_alignment(&self) -> &LabelAlignment {
        self.label_alignment()
    }

    pub fn label_alignment_mut(&mut self) -> &mut LabelAlignment {
        &mut self.label_alignment
    }

    #[deprecated(since = "3.0.0", note = "Use label_alignment_mut()")]
    pub fn get_label_alignment_mut(&mut self) -> &mut LabelAlignment {
        self.label_alignment_mut()
    }

    pub fn set_label_alignment(&mut self, value: LabelAlignment) -> &mut Self {
        self.label_alignment = value;
        self
    }

    #[must_use]
    pub fn label_offset(&self) -> &LabelOffset {
        &self.label_offset
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use label_offset()")]
    pub fn get_label_offset(&self) -> &LabelOffset {
        self.label_offset()
    }

    pub fn label_offset_mut(&mut self) -> &mut LabelOffset {
        &mut self.label_offset
    }

    #[deprecated(since = "3.0.0", note = "Use label_offset_mut()")]
    pub fn get_label_offset_mut(&mut self) -> &mut LabelOffset {
        self.label_offset_mut()
    }

    pub fn set_label_offset(&mut self, value: LabelOffset) -> &mut Self {
        self.label_offset = value;
        self
    }

    #[must_use]
    pub fn no_multi_level_labels(&self) -> &NoMultiLevelLabels {
        &self.no_multi_level_labels
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use no_multi_level_labels()")]
    pub fn get_no_multi_level_labels(&self) -> &NoMultiLevelLabels {
        self.no_multi_level_labels()
    }

    pub fn no_multi_level_labels_mut(&mut self) -> &mut NoMultiLevelLabels {
        &mut self.no_multi_level_labels
    }

    #[deprecated(since = "3.0.0", note = "Use no_multi_level_labels_mut()")]
    pub fn get_no_multi_level_labels_mut(&mut self) -> &mut NoMultiLevelLabels {
        self.no_multi_level_labels_mut()
    }

    pub fn set_no_multi_level_labels(&mut self, value: NoMultiLevelLabels) -> &mut Self {
        self.no_multi_level_labels = value;
        self
    }

    #[must_use]
    pub fn shape_properties(&self) -> Option<&ShapeProperties> {
        self.shape_properties.as_ref()
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use shape_properties()")]
    pub fn get_shape_properties(&self) -> Option<&ShapeProperties> {
        self.shape_properties()
    }

    pub fn shape_properties_mut(&mut self) -> Option<&mut ShapeProperties> {
        self.shape_properties.as_mut()
    }

    #[deprecated(since = "3.0.0", note = "Use shape_properties_mut()")]
    pub fn get_shape_properties_mut(&mut self) -> Option<&mut ShapeProperties> {
        self.shape_properties_mut()
    }

    pub fn set_shape_properties(&mut self, value: ShapeProperties) -> &mut Self {
        self.shape_properties = Some(value);
        self
    }

    #[must_use]
    pub fn text_properties(&self) -> Option<&TextProperties> {
        self.text_properties.as_ref()
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use text_properties()")]
    pub fn get_text_properties(&self) -> Option<&TextProperties> {
        self.text_properties()
    }

    pub fn text_properties_mut(&mut self) -> Option<&mut TextProperties> {
        self.text_properties.as_mut()
    }

    #[deprecated(since = "3.0.0", note = "Use text_properties_mut()")]
    pub fn get_text_properties_mut(&mut self) -> Option<&mut TextProperties> {
        self.text_properties_mut()
    }

    pub fn set_text_properties(&mut self, value: TextProperties) -> &mut Self {
        self.text_properties = Some(value);
        self
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        _e: &BytesStart,
    ) -> crate::Result<()> {
        xml_read_loop!(
            reader,
            Event::Start(ref e) => match e.name().into_inner() {
                b"c:title" => {
                    let mut obj = Title::default();
                    obj.set_attributes(reader, e)?;
                    self.set_title(obj);
                }
                b"c:scaling" => {
                    self.scaling.set_attributes(reader, e);
                }
                b"c:spPr" => {
                    let mut obj = ShapeProperties::default();
                    obj.set_attributes(reader, e);
                    self.set_shape_properties(obj);
                }
                b"c:txPr" => {
                    let mut obj = TextProperties::default();
                    obj.set_attributes(reader, e)?;
                    self.set_text_properties(obj);
                }
                b"c:majorGridlines" => {
                    let mut obj = MajorGridlines::default();
                    obj.set_attributes(reader, e, false);
                    self.set_major_gridlines(obj);
                }
                _ => (),
            },
            Event::Empty(ref e) => match e.name().into_inner() {
                b"c:axId" => {
                    self.axis_id.set_attributes(reader, e);
                }
                b"c:delete" => {
                    self.delete.set_attributes(reader, e);
                }
                b"c:axPos" => {
                    self.axis_position.set_attributes(reader, e);
                }
                b"c:majorGridlines" => {
                    let mut obj = MajorGridlines::default();
                    obj.set_attributes(reader, e, true);
                    self.set_major_gridlines(obj);
                }
                b"c:majorTickMark" => {
                    self.major_tick_mark.set_attributes(reader, e);
                }
                b"c:minorTickMark" => {
                    self.minor_tick_mark.set_attributes(reader, e);
                }
                b"c:tickLblPos" => {
                    self.tick_label_position.set_attributes(reader, e);
                }
                b"c:crossAx" => {
                    self.crossing_axis.set_attributes(reader, e);
                }
                b"c:crosses" => {
                    self.crosses.set_attributes(reader, e);
                }
                b"c:auto" => {
                    self.auto_labeled.set_attributes(reader, e);
                }
                b"c:lblAlgn" => {
                    self.label_alignment.set_attributes(reader, e);
                }
                b"c:lblOffset" => {
                    self.label_offset.set_attributes(reader, e);
                }
                b"c:noMultiLvlLbl" => {
                    self.no_multi_level_labels.set_attributes(reader, e);
                }
                _ => (),
            },
            Event::End(ref e) => {
                if e.name().into_inner() == b"c:catAx" {
                    return Ok(());
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "c:catAx"),
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>, wb: &Workbook) {
        // c:catAx
        write_start_tag(writer, "c:catAx", vec![], false);

        // c:axId
        self.axis_id.write_to(writer);

        // c:scaling
        self.scaling.write_to(writer);

        // c:delete
        self.delete.write_to(writer);

        // c:axPos
        self.axis_position.write_to(writer);

        // c:title
        if let Some(v) = &self.title {
            v.write_to(writer, wb);
        }

        // c:majorGridlines
        if let Some(v) = &self.major_gridlines {
            v.write_to(writer);
        }

        // c:majorTickMark
        self.major_tick_mark.write_to(writer);

        // c:minorTickMark
        self.minor_tick_mark.write_to(writer);

        // c:tickLblPos
        self.tick_label_position.write_to(writer);

        // c:spPr
        if let Some(v) = &self.shape_properties {
            v.write_to(writer);
        }

        // c:txPr
        if let Some(v) = &self.text_properties {
            v.write_to(writer);
        }

        // c:crossAx
        self.crossing_axis.write_to(writer);

        // c:crosses
        self.crosses.write_to(writer);

        // c:auto
        self.auto_labeled.write_to(writer);

        // c:lblAlgn
        self.label_alignment.write_to(writer);

        // c:lblOffset
        self.label_offset.write_to(writer);

        // c:noMultiLvlLbl
        self.no_multi_level_labels.write_to(writer);

        write_end_tag(writer, "c:catAx");
    }
}
