//! Data validations move with their cells when rows or columns are inserted or
//! removed.

use std::io::Cursor;

use umya_spreadsheet::{
    ConditionalFormatValues,
    ConditionalFormatting,
    ConditionalFormattingRule,
    DataValidation,
    DataValidationListOrRange,
    DataValidationType,
    DataValidations,
    Formula,
    new_file,
    reader,
    writer,
};

fn book_with_validation(sqref: &str) -> umya_spreadsheet::Workbook {
    let mut book = new_file();
    let mut validation = DataValidation::default();
    validation.sequence_of_references_mut().set_sqref(sqref);
    let mut validations = DataValidations::default();
    validations.add_data_validation_list(validation);
    book.sheet_mut(0).unwrap().set_data_validations(validations);
    book
}

fn sqref(book: &umya_spreadsheet::Workbook) -> String {
    book.sheet(0)
        .unwrap()
        .data_validations()
        .unwrap()
        .data_validation_list()[0]
        .sequence_of_references()
        .get_sqref()
}

#[test]
fn row_edits_move_data_validations() {
    let mut book = book_with_validation("C4:C8");
    book.insert_new_row("Sheet1", 2, 1).unwrap();
    assert_eq!(sqref(&book), "C5:C9");

    let mut book = book_with_validation("C4:C8");
    book.remove_row("Sheet1", 2, 1).unwrap();
    assert_eq!(sqref(&book), "C3:C7");
}

#[test]
fn column_edits_move_data_validations() {
    let mut book = book_with_validation("C4:C8");
    book.insert_new_column("Sheet1", "A", 1).unwrap();
    assert_eq!(sqref(&book), "D4:D8");
}

#[test]
fn row_edits_move_data_validation_formulas() {
    let mut book = book_with_validation("A1:A5");
    book.sheet_mut(0)
        .unwrap()
        .data_validations_mut()
        .unwrap()
        .data_validation_list_mut()[0]
        .set_type(DataValidationType::List(DataValidationListOrRange::Range(
            "$H$1:$H$3".into(),
        )));
    book.insert_new_row("Sheet1", 1, 2).unwrap();
    let validation = &book
        .sheet(0)
        .unwrap()
        .data_validations()
        .unwrap()
        .data_validation_list()[0];
    assert_eq!(
        validation.get_type(),
        &DataValidationType::List(DataValidationListOrRange::Range("$H$3:$H$5".into(),))
    );
}

#[test]
fn row_edits_move_sheet_qualified_validation_formulas() {
    let mut book = book_with_validation("A1:A5");
    book.sheet_mut(0)
        .unwrap()
        .data_validations_mut()
        .unwrap()
        .data_validation_list_mut()[0]
        .set_type(DataValidationType::List(DataValidationListOrRange::Range(
            "Sheet1!$H$1:$H$3".into(),
        )));
    book.insert_new_row("Sheet1", 1, 2).unwrap();
    let validation = &book
        .sheet(0)
        .unwrap()
        .data_validations()
        .unwrap()
        .data_validation_list()[0];
    assert_eq!(
        validation.get_type(),
        &DataValidationType::List(DataValidationListOrRange::Range("Sheet1!$H$3:$H$5".into(),))
    );
}

#[test]
fn removing_rows_keeps_the_surviving_validation_ranges() {
    let mut book = book_with_validation("A1:A2 C4:C5");
    book.remove_row("Sheet1", 1, 2).unwrap();
    assert_eq!(sqref(&book), "C2:C3");
    let mut bytes = Vec::new();
    writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    let reopened = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    assert_eq!(sqref(&reopened), "C2:C3");
}

#[test]
fn removing_all_referenced_rows_removes_validation() {
    for reference in ["A1:A2", "A1", "A1:A2 B2"] {
        let mut book = book_with_validation(reference);
        book.remove_row("Sheet1", 1, 2).unwrap();
        assert!(
            book.sheet(0)
                .unwrap()
                .data_validations()
                .unwrap()
                .data_validation_list()
                .is_empty(),
            "validation for {reference} must be removed"
        );
    }
}

#[test]
fn removing_rows_clips_partial_overlaps() {
    let mut book = book_with_validation("A3:A8");
    book.remove_row("Sheet1", 1, 4).unwrap();
    assert_eq!(sqref(&book), "A1:A4");

    let mut book = book_with_validation("A3:A8");
    book.remove_row("Sheet1", 7, 4).unwrap();
    assert_eq!(sqref(&book), "A3:A6");
}

#[test]
fn removing_columns_keeps_and_clips_surviving_ranges() {
    let mut book = book_with_validation("A1:B2 D3:F4");
    book.remove_column("Sheet1", "A", 4).unwrap();
    assert_eq!(sqref(&book), "A3:B4");
}

#[test]
fn removing_rows_keeps_conditional_formatting_for_remaining_cells() {
    let mut book = new_file();
    let mut formatting = ConditionalFormatting::default();
    formatting
        .sequence_of_references_mut()
        .set_sqref("A1:A2 C4:C5");
    let mut rule = ConditionalFormattingRule::default();
    let mut formula = Formula::default();
    formula.set_string_value("TRUE");
    rule.set_type(ConditionalFormatValues::Expression)
        .set_priority(1)
        .set_formula(formula);
    formatting.add_conditional_collection(rule);
    book.sheet_mut(0)
        .unwrap()
        .add_conditional_formatting_collection(formatting);
    book.remove_row("Sheet1", 1, 2).unwrap();
    let groups = book.sheet(0).unwrap().conditional_formatting_collection();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].sequence_of_references().get_sqref(), "C2:C3");
    assert_eq!(groups[0].conditional_collection().len(), 1);
}

#[test]
fn removing_rows_deletes_fully_removed_merged_cells() {
    let mut book = new_file();
    book.sheet_mut(0).unwrap().add_merge_cells("A1:B2");
    book.sheet_mut(0).unwrap().add_merge_cells("C3:D4");
    book.remove_row("Sheet1", 1, 2).unwrap();
    let merges = book.sheet(0).unwrap().merge_cells();
    assert_eq!(merges.len(), 1);
    assert_eq!(merges[0].range(), "C1:D2");
}

#[test]
fn deleting_in_one_axis_keeps_ranges_covering_the_entire_axis() {
    let mut book = book_with_validation("C:C");
    book.remove_row("Sheet1", 1, 2).unwrap();
    assert_eq!(sqref(&book), "C:C");

    let mut book = book_with_validation("3:5");
    book.remove_column("Sheet1", "A", 2).unwrap();
    assert_eq!(sqref(&book), "3:5");
}

#[test]
fn removing_fully_referenced_columns_deletes_validation() {
    let mut book = book_with_validation("C:C");
    book.remove_column("Sheet1", "C", 1).unwrap();
    assert!(
        book.sheet(0)
            .unwrap()
            .data_validations()
            .unwrap()
            .data_validation_list()
            .is_empty()
    );
}
