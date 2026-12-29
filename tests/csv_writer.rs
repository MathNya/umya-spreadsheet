//! Fields with a comma, a quote or a line break used to be written as they
//! are, which moved the rest of the row to other columns or rows.

use std::io::Cursor;

use umya_spreadsheet::{
    new_file,
    structs::CsvWriterOption,
    writer,
};

/// Writes `rows` as the active sheet of a new workbook and returns the CSV.
fn write_csv(rows: &[&[&str]], option: &CsvWriterOption) -> String {
    let mut book = new_file();
    let sheet = book.sheet_mut(0).unwrap();
    for (row, values) in (1..).zip(rows) {
        for (col, value) in (1..).zip(*values) {
            sheet.cell_mut((col, row)).set_value(*value);
        }
    }
    let mut output = Cursor::new(Vec::new());
    writer::csv::write_writer(&book, &mut output, option).unwrap();
    String::from_utf8(output.into_inner()).unwrap()
}

#[test]
fn fields_are_quoted_when_needed() {
    let csv = write_csv(
        &[
            &["Name", "Note", "Total"],
            &["Smith, John", "5\" pipe", "12"],
            &["line 1\nline 2", " spaces ", "O'Neil; x"],
        ],
        &CsvWriterOption::default(),
    );
    assert_eq!(
        csv,
        concat!(
            "Name,Note,Total\r\n",
            "\"Smith, John\",\"5\"\" pipe\",12\r\n",
            "\"line 1\nline 2\", spaces ,O'Neil; x\r\n",
        )
    );
}

#[test]
fn wrapping_character_inside_a_field_is_doubled() {
    let rows: &[&[&str]] = &[&["5\" pipe", "O'Neil, x", "", "plain"]];

    let mut option = CsvWriterOption::default();
    option.set_wrap_with_char("\"");
    assert_eq!(
        write_csv(rows, &option),
        "\"5\"\" pipe\",\"O'Neil, x\",\"\",\"plain\"\r\n"
    );

    option.set_wrap_with_char("'");
    assert_eq!(
        write_csv(rows, &option),
        "'5\" pipe','O''Neil, x','','plain'\r\n"
    );
}
