// c:ofPieChart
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
    AreaChartSeries,
    AreaChartSeriesList,
    DataLabels,
    GapWidth,
    OfPieType,
    SecondPieSize,
    SeriesLines,
    VaryColors,
};
use crate::{
    reader::driver::xml_read_loop,
    structs::Workbook,
    writer::driver::{
        write_end_tag,
        write_start_tag,
    },
};

#[derive(Clone, Default, Debug)]
pub struct OfPieChart {
    of_pie_type:            OfPieType,
    vary_colors:            VaryColors,
    area_chart_series_list: AreaChartSeriesList,
    data_labels:            DataLabels,
    gap_width:              GapWidth,
    second_pie_size:        SecondPieSize,
    series_lines:           SeriesLines,
}

impl OfPieChart {
    #[must_use]
    pub fn of_pie_type(&self) -> &OfPieType {
        &self.of_pie_type
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use of_pie_type()")]
    pub fn get_of_pie_type(&self) -> &OfPieType {
        self.of_pie_type()
    }

    pub fn of_pie_type_mut(&mut self) -> &mut OfPieType {
        &mut self.of_pie_type
    }

    #[deprecated(since = "3.0.0", note = "Use of_pie_type_mut()")]
    pub fn get_of_pie_type_mut(&mut self) -> &mut OfPieType {
        self.of_pie_type_mut()
    }

    pub fn set_of_pie_type(&mut self, value: OfPieType) -> &mut OfPieChart {
        self.of_pie_type = value;
        self
    }

    #[must_use]
    pub fn vary_colors(&self) -> &VaryColors {
        &self.vary_colors
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use vary_colors()")]
    pub fn get_vary_colors(&self) -> &VaryColors {
        self.vary_colors()
    }

    pub fn vary_colors_mut(&mut self) -> &mut VaryColors {
        &mut self.vary_colors
    }

    #[deprecated(since = "3.0.0", note = "Use vary_colors_mut()")]
    pub fn get_vary_colors_mut(&mut self) -> &mut VaryColors {
        self.vary_colors_mut()
    }

    pub fn set_vary_colors(&mut self, value: VaryColors) -> &mut OfPieChart {
        self.vary_colors = value;
        self
    }

    #[must_use]
    pub fn area_chart_series_list(&self) -> &AreaChartSeriesList {
        &self.area_chart_series_list
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use area_chart_series_list()")]
    pub fn get_area_chart_series_list(&self) -> &AreaChartSeriesList {
        self.area_chart_series_list()
    }

    pub fn area_chart_series_list_mut(&mut self) -> &mut AreaChartSeriesList {
        &mut self.area_chart_series_list
    }

    #[deprecated(since = "3.0.0", note = "Use area_chart_series_list_mut()")]
    pub fn get_area_chart_series_list_mut(&mut self) -> &mut AreaChartSeriesList {
        self.area_chart_series_list_mut()
    }

    pub fn set_area_chart_series_list(&mut self, value: AreaChartSeriesList) -> &mut Self {
        self.area_chart_series_list = value;
        self
    }

    #[must_use]
    pub fn data_labels(&self) -> &DataLabels {
        &self.data_labels
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use data_labels()")]
    pub fn get_data_labels(&self) -> &DataLabels {
        self.data_labels()
    }

    pub fn data_labels_mut(&mut self) -> &mut DataLabels {
        &mut self.data_labels
    }

    #[deprecated(since = "3.0.0", note = "Use data_labels_mut()")]
    pub fn get_data_labels_mut(&mut self) -> &mut DataLabels {
        self.data_labels_mut()
    }

    pub fn set_data_labels(&mut self, value: DataLabels) -> &mut OfPieChart {
        self.data_labels = value;
        self
    }

    #[must_use]
    pub fn gap_width(&self) -> &GapWidth {
        &self.gap_width
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use gap_width()")]
    pub fn get_gap_width(&self) -> &GapWidth {
        self.gap_width()
    }

    pub fn gap_width_mut(&mut self) -> &mut GapWidth {
        &mut self.gap_width
    }

    #[deprecated(since = "3.0.0", note = "Use gap_width_mut()")]
    pub fn get_gap_width_mut(&mut self) -> &mut GapWidth {
        self.gap_width_mut()
    }

    pub fn set_gap_width(&mut self, value: GapWidth) -> &mut OfPieChart {
        self.gap_width = value;
        self
    }

    #[must_use]
    pub fn second_pie_size(&self) -> &SecondPieSize {
        &self.second_pie_size
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use second_pie_size()")]
    pub fn get_second_pie_size(&self) -> &SecondPieSize {
        self.second_pie_size()
    }

    pub fn second_pie_size_mut(&mut self) -> &mut SecondPieSize {
        &mut self.second_pie_size
    }

    #[deprecated(since = "3.0.0", note = "Use second_pie_size_mut()")]
    pub fn get_second_pie_size_mut(&mut self) -> &mut SecondPieSize {
        self.second_pie_size_mut()
    }

    pub fn set_second_pie_size(&mut self, value: SecondPieSize) -> &mut OfPieChart {
        self.second_pie_size = value;
        self
    }

    #[must_use]
    pub fn series_lines(&self) -> &SeriesLines {
        &self.series_lines
    }

    #[must_use]
    #[deprecated(since = "3.0.0", note = "Use series_lines()")]
    pub fn get_series_lines(&self) -> &SeriesLines {
        self.series_lines()
    }

    pub fn series_lines_mut(&mut self) -> &mut SeriesLines {
        &mut self.series_lines
    }

    #[deprecated(since = "3.0.0", note = "Use series_lines_mut()")]
    pub fn get_series_lines_mut(&mut self) -> &mut SeriesLines {
        self.series_lines_mut()
    }

    pub fn set_series_lines(&mut self, value: SeriesLines) -> &mut OfPieChart {
        self.series_lines = value;
        self
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        _e: &BytesStart,
    ) -> crate::Result<()> {
        xml_read_loop!(
            reader,
            Event::Start(ref e) => {
                match e.name().0 {
                    b"c:ser" => {
                        let mut obj = AreaChartSeries::default();
                        obj.set_attributes(reader, e)?;
                        self.area_chart_series_list_mut()
                            .add_area_chart_series(obj);
                        }
                    b"c:dLbls" => {
                        self.data_labels.set_attributes(reader, e)?;
                    }
                    b"c:serLines" => {
                        SeriesLines::set_attributes(reader, e);
                    }
                    _ => (),
                }
            },
            Event::Empty(ref e) => {
                match e.name().0 {
                    b"c:ofPieType" => {
                        self.of_pie_type.set_attributes(reader, e);
                    }
                    b"c:varyColors" => {
                        self.vary_colors.set_attributes(reader, e);
                    }
                    b"c:gapWidth" => {
                        self.gap_width.set_attributes(reader, e);
                    }
                    b"c:secondPieSize" => {
                        self.second_pie_size.set_attributes(reader, e);
                    }
                    _ => (),
                }
            },
            Event::End(ref e) => {
                if e.name().0 == b"c:ofPieChart" {
                    return Ok(());
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "c:ofPieChart")
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>, wb: &Workbook) {
        // c:ofPieChart
        write_start_tag(writer, "c:ofPieChart", vec![], false);

        // c:ofPieType
        self.of_pie_type.write_to(writer);

        // c:varyColors
        self.vary_colors.write_to(writer);

        // c:ser
        for v in self.area_chart_series_list.area_chart_series() {
            v.write_to(writer, wb);
        }

        // c:dLbls
        self.data_labels.write_to(writer);

        // c:gapWidth
        self.gap_width.write_to(writer);

        // c:secondPieSize
        self.second_pie_size.write_to(writer);

        // c:serLines
        SeriesLines::write_to(writer);

        write_end_tag(writer, "c:ofPieChart");
    }
}
