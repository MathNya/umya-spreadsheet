use proptest::{
    prelude::*,
    test_runner::TestCaseResult,
};
use umya_spreadsheet::{
    structs::Workbook,
    *,
};

prop_compose! {
    fn arbitrary_font()(
        bold in any::<bool>(),
        italic in any::<bool>(),
        size in 8u32..25,
        color in prop::sample::select(vec![
            "FF000000",
            "FFFF0000",
            "FF008000",
        ]),
    ) -> Font {
        let mut font = Font::default();
        font.set_name("Calibri");
        font.set_bold(bold);
        font.set_italic(italic);
        font.set_size(f64::from(size));
        font.color_mut().set_argb_str(color);
        font
    }
}

prop_compose! {
    fn arbitrary_style()(
        font in prop::option::of(arbitrary_font()),
        wrap_text in any::<bool>(),
    ) -> Style {
        let mut style = Style::default();

        if let Some(font) = font {
            style.set_font(font);
        }

        style.alignment_mut().set_wrap_text(wrap_text);
        style
    }
}

fn arbitrary_formula() -> impl Strategy<Value = String> {
    prop_oneof!["-?[0-9]{1,6}", "[A-D][1-9][0-9]?",]
}

fn arbitrary_validation_expression() -> impl Strategy<Value = DataValidationExpression> {
    use DataValidationExpression as E;

    prop_oneof![
        (arbitrary_formula(), arbitrary_formula()).prop_map(|(a, b)| E::Between(a, b)),
        arbitrary_formula().prop_map(E::Equal),
        arbitrary_formula().prop_map(E::GreaterThan),
        arbitrary_formula().prop_map(E::GreaterThanOrEqual),
        arbitrary_formula().prop_map(E::LessThan),
        arbitrary_formula().prop_map(E::LessThanOrEqual),
        (arbitrary_formula(), arbitrary_formula()).prop_map(|(a, b)| E::NotBetween(a, b)),
        arbitrary_formula().prop_map(E::NotEqual),
    ]
}

fn arbitrary_list_or_range() -> impl Strategy<Value = DataValidationListOrRange> {
    use DataValidationListOrRange as L;

    let item = prop_oneof![
        Just(String::new()),
        "[a-zA-Z0-9&<>]{1,8}( [a-zA-Z0-9&<>]{1,8}){0,2}",
    ];

    prop_oneof![
        prop::collection::vec(item, 1..5).prop_map(L::List),
        ("[A-D]", 1u32..100, 0u32..10).prop_map(|(column, start, length)| {
            L::Range(format!("${column}${start}:${column}${}", start + length,))
        }),
    ]
}

fn arbitrary_validation_type() -> impl Strategy<Value = DataValidationType> {
    use DataValidationType as V;

    prop_oneof![
        Just(V::None),
        arbitrary_formula().prop_map(V::Custom),
        arbitrary_validation_expression().prop_map(V::Date),
        arbitrary_validation_expression().prop_map(V::Decimal),
        arbitrary_list_or_range().prop_map(V::List),
        arbitrary_validation_expression().prop_map(V::TextLength),
        arbitrary_validation_expression().prop_map(V::Time),
        arbitrary_validation_expression().prop_map(V::Whole),
    ]
}

prop_compose! {
    fn arbitrary_validation()(
        validation_type in arbitrary_validation_type(),
        error_style in prop::option::of(prop::sample::select(vec![
            DataValidationErrorStyleValues::Information,
            DataValidationErrorStyleValues::Stop,
            DataValidationErrorStyleValues::Warning,
        ])),
        allow_blank in prop::option::of(any::<bool>()),
        show_input_message in prop::option::of(any::<bool>()),
        show_error_message in prop::option::of(any::<bool>()),
        show_drop_down in prop::option::of(any::<bool>()),
        (prompt_title, prompt, error_title, error_message) in (
            prop::option::of("[a-zA-Z0-9 &<>]{0,32}"),
            prop::option::of("[a-zA-Z0-9 &<>]{0,64}"),
            prop::option::of("[a-zA-Z0-9 &<>]{0,32}"),
            prop::option::of("[a-zA-Z0-9 &<>]{0,64}"),
        ),
        ranges in prop::collection::vec(("[A-D]", 1u32..33, 0u32..8), 1..4),
    ) -> DataValidation {
        let mut validation = DataValidation::default();
        validation.set_type(validation_type);
        if let Some(error_style) = error_style {
            validation.set_error_style(error_style);
        }
        if let Some(allow_blank) = allow_blank {
            validation.set_allow_blank(allow_blank);
        }
        if let Some(show_input_message) = show_input_message {
            validation.set_show_input_message(show_input_message);
        }
        if let Some(show_error_message) = show_error_message {
            validation.set_show_error_message(show_error_message);
        }
        if let Some(show_drop_down) = show_drop_down {
            validation.set_show_drop_down(show_drop_down);
        }
        if let Some(prompt_title) = prompt_title {
            validation.set_prompt_title(prompt_title);
        }
        if let Some(prompt) = prompt {
            validation.set_prompt(prompt);
        }
        if let Some(error_title) = error_title {
            validation.set_error_title(error_title);
        }
        if let Some(error_message) = error_message {
            validation.set_error_message(error_message);
        }
        validation.sequence_of_references_mut().set_sqref(
            ranges.into_iter()
                .map(|(column, row, height)| format!("{column}{row}:{column}{}", row + height))
                .collect::<Vec<_>>()
                .join(" "),
        );
        validation
    }
}

prop_compose! {
    fn arbitrary_data_validations()(
        validations in prop::collection::vec(arbitrary_validation(), 1..4)
    ) -> DataValidations {
        let mut data_validations = DataValidations::default();
        data_validations.set_data_validation_list(validations);
        data_validations
    }
}

prop_compose! {
    fn arbitrary_workbook()(
        creator in "[a-zA-Z ]{0,20}",
        title in "[a-zA-Z0-9 ]{0,30}",
        date1904 in any::<bool>(),
        iterate_count in 1u32..101,
        sheet_data in prop::collection::vec(
            (
                "[a-zA-Z0-9]{1,30}",
                prop::collection::vec(
                    ("[a-zA-Z0-9 &<>]{0,40}", arbitrary_style()),
                    0..8,
                ),
                prop::option::of(arbitrary_data_validations()),
            ),
            1..4,
        ),
    ) -> Workbook {
        let mut wb = umya_spreadsheet::new_file();

        wb.properties_mut()
            .set_creator(creator)
            .set_title(title);

        wb.set_date1904(date1904);

        wb.calculation_properties_mut()
            .set_iterate(true)
            .set_iterate_count(iterate_count);

        for (sheet_index, (name, cells, data_validations)) in sheet_data.into_iter().enumerate() {
            // ensuring names don't clash
            let name = format!("{name}{sheet_index}");
            let sheet = if sheet_index == 0 {
                wb.sheet_mut(0).expect("initial sheet exists").set_name(name)
            } else {
                wb.new_sheet(name)
                    .expect("generated sheet name is valid and unique")
            };

            if let Some(data_validations) = data_validations {
                sheet.set_data_validations(data_validations);
            }

            for (row_index, (text, style)) in cells.into_iter().enumerate() {
                sheet
                    .cell_mut((1, row_index as u32 + 1))
                    .set_value_string(text)
                    .set_style(style);
            }
        }

        wb
    }
}

/// Helper trait to thread path to concrete field comparison which potentially
/// could fail
trait CheckEq {
    fn check_eq(&self, actual: &Self, path: &str) -> TestCaseResult;
}

impl<T: CheckEq> CheckEq for Option<&T> {
    fn check_eq(&self, actual: &Option<&T>, path: &str) -> TestCaseResult {
        match (self, actual) {
            (Some(expected), Some(actual)) => expected.check_eq(actual, path),
            (None, None) => Ok(()),
            _ => {
                prop_assert_eq!(self.is_some(), actual.is_some(), "{}: presence", path);
                Ok(())
            }
        }
    }
}

impl CheckEq for Workbook {
    fn check_eq(&self, actual: &Self, path: &str) -> TestCaseResult {
        self.properties()
            .check_eq(actual.properties(), &format!("{path}.properties"))?;

        prop_assert_eq!(self.date1904(), actual.date1904(), "{}.date1904", path);

        // TODO(qrilka): cover all calculation properties when covered in
        // generation
        prop_assert_eq!(
            self.calculation_properties().iterate(),
            actual.calculation_properties().iterate(),
            "{}.calculation_properties.iterate",
            path
        );
        prop_assert_eq!(
            self.calculation_properties().iterate_count(),
            actual.calculation_properties().iterate_count(),
            "{}.calculation_properties.iterate_count",
            path
        );

        prop_assert_eq!(
            self.sheet_count(),
            actual.sheet_count(),
            "{}.sheet_count",
            path
        );

        for (i, (expected, actual)) in self
            .sheet_collection()?
            .iter()
            .zip(actual.sheet_collection()?)
            .enumerate()
        {
            expected.check_eq(actual, &format!("{path}.sheet[{i}]"))?;
        }

        prop_assert_eq!(
            self.workbook_protection(),
            actual.workbook_protection(),
            "{}.workbook_protection",
            path
        );

        Ok(())
    }
}

impl CheckEq for Worksheet {
    fn check_eq(&self, actual: &Self, path: &str) -> TestCaseResult {
        prop_assert_eq!(self.name(), actual.name(), "{}.name", path);
        let self_cells = self.cells_sorted();
        let actual_cells = actual.cells_sorted();
        prop_assert_eq!(self_cells.len(), actual_cells.len(), "{}.cells.count", path);
        for i in 0..self_cells.len() {
            // TODO(qrilka): cell equality fails now as some properties (e.g.
            // style.font) get default values instead of None
            prop_assert_eq!(
                self_cells[i].cell_value(),
                actual_cells[i].cell_value(),
                "{}.cells[{}].cell_value",
                path,
                i
            );
            prop_assert_eq!(
                self_cells[i].coordinate(),
                actual_cells[i].coordinate(),
                "{}.cells[{}].coordinate",
                path,
                i
            );
        }
        self.data_validations().check_eq(
            &actual.data_validations(),
            &format!("{path}.data_validations"),
        )?;
        Ok(())
    }
}

impl CheckEq for DataValidations {
    fn check_eq(&self, actual: &Self, path: &str) -> TestCaseResult {
        prop_assert_eq!(
            self.data_validation_list().len(),
            actual.data_validation_list().len(),
            "{}.data_validation_count",
            path
        );

        for (i, (expected, actual)) in self
            .data_validation_list()
            .iter()
            .zip(actual.data_validation_list().iter())
            .enumerate()
        {
            expected.check_eq(actual, &format!("{path}.data_validation[{i}]"))?;
        }

        Ok(())
    }
}

impl CheckEq for DataValidation {
    fn check_eq(&self, actual: &Self, path: &str) -> TestCaseResult {
        prop_assert_eq!(self.get_type(), actual.get_type(), "{}.type", path);
        prop_assert_eq!(
            self.allow_blank(),
            actual.allow_blank(),
            "{}.allow_blank",
            path
        );
        prop_assert_eq!(
            self.error_style(),
            actual.error_style(),
            "{}.error_style",
            path
        );
        prop_assert_eq!(
            self.show_input_message(),
            actual.show_input_message(),
            "{}.show_input_message",
            path
        );
        prop_assert_eq!(
            self.show_error_message(),
            actual.show_error_message(),
            "{}.show_error_message",
            path
        );
        prop_assert_eq!(
            self.show_drop_down(),
            actual.show_drop_down(),
            "{}.show_drop_down",
            path
        );
        prop_assert_eq!(
            self.prompt_title(),
            actual.prompt_title(),
            "{}.prompt_title",
            path
        );
        prop_assert_eq!(self.prompt(), actual.prompt(), "{}.prompt", path);
        prop_assert_eq!(
            self.error_title(),
            actual.error_title(),
            "{}.error_title",
            path
        );
        prop_assert_eq!(
            self.error_message(),
            actual.error_message(),
            "{}.error_message",
            path
        );
        prop_assert_eq!(
            self.sequence_of_references().get_sqref(),
            actual.sequence_of_references().get_sqref(),
            "{}.sequence_of_references",
            path
        );
        Ok(())
    }
}

impl CheckEq for Properties {
    fn check_eq(&self, actual: &Self, path: &str) -> TestCaseResult {
        prop_assert_eq!(self.creator(), actual.creator(), "{}.creator", path);
        prop_assert_eq!(self.title(), actual.title(), "{}.title", path);
        Ok(())
    }
}

proptest! {
    #[test]
    fn write_read(wb in arbitrary_workbook()){
        let mut bytes = Vec::new();
       writer::xlsx::write_writer(&wb, &mut bytes)?;
        let read = reader::xlsx::read_reader(std::io::Cursor::new(bytes), true)?;
        wb.check_eq(&read, "workbook")?;
    }
}
