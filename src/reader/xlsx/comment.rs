use quick_xml::{
    Reader,
    events::Event,
};

use crate::{
    XlsxError,
    XlsxErrorContext as _,
    reader::driver::try_xml_read_loop,
    structs::{
        Comment,
        Worksheet,
        raw::RawFile,
    },
};

pub(crate) fn read(worksheet: &mut Worksheet, drawing_file: &RawFile) -> Result<(), XlsxError> {
    let data = std::io::Cursor::new(drawing_file.file_data());
    let mut reader = Reader::from_reader(data);
    reader.config_mut().trim_text(false);

    let mut authors: Vec<String> = Vec::new();
    try_xml_read_loop!(
        reader,
        Event::Empty(ref e) => {
            if e.name().into_inner() == b"author" {
                authors.push(String::new());
            }
        },
        Event::Start(ref e) => {
            if e.name().into_inner() ==  b"comment" {
                let mut obj = Comment::default();
                obj.set_attributes(&mut reader, e, &authors)?;
                worksheet.add_comments(obj);
            }
            if e.name().into_inner() ==  b"author" {
                let mut buf = Vec::new();
                let text = reader
                    .read_text_into(e.name(), &mut buf)?;
                authors.push(crate::helper::utils::unescape_xml_text(&text).context("failed to unescape `author`")?.clone());
            }
        },
        Event::Eof => break,
    );

    Ok(())
}
