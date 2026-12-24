//! The pictures of headers and footers must survive reading and saving a
//! workbook.
use std::{
    collections::BTreeMap,
    io::{
        Cursor,
        Read,
        Write,
    },
};

use umya_spreadsheet::{
    HeaderFooter,
    Image,
    Workbook,
    reader,
    structs::drawing::spreadsheet::MarkerType,
    writer::{
        self,
        streaming_writer::StreamingWriter,
    },
};
use zip::{
    ZipArchive,
    ZipWriter,
    write::SimpleFileOptions,
};

type Parts = BTreeMap<String, Vec<u8>>;

/// A VML drawing and its relationships as `(id, picture or link)`.
type Drawing = (String, Vec<(String, Vec<u8>)>);

const SHEET_1: &str = "xl/worksheets/sheet1.xml";
const SHEET_2: &str = "xl/worksheets/sheet2.xml";

/// Written by XlsxWriter. The first sheet has a comment and a picture in the
/// header, the second one has the same picture and a gif in the footer.
fn fixture() -> Vec<u8> {
    std::fs::read("./tests/test_files/issue_267.xlsx").unwrap()
}

fn read(bytes: &[u8], with_sheet_read: bool) -> Workbook {
    reader::xlsx::read_reader(Cursor::new(bytes), with_sheet_read).unwrap()
}

fn write(book: &Workbook) -> Vec<u8> {
    let mut out = Vec::new();
    writer::xlsx::write_writer(book, &mut out).unwrap();
    out
}

fn unpack(bytes: &[u8]) -> Parts {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut part = archive.by_index(index).unwrap();
            let mut data = Vec::new();
            part.read_to_end(&mut data).unwrap();
            (part.name().unwrap().to_string(), data)
        })
        .collect()
}

fn pack(parts: &Parts) -> Vec<u8> {
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        output
            .start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn text(parts: &Parts, name: &str) -> String {
    let data = parts.get(name).unwrap_or_else(|| panic!("no {name}"));
    String::from_utf8(data.clone()).unwrap()
}

fn replace(parts: &mut Parts, name: &str, from: &str, to: &str) {
    let before = text(parts, name);
    assert!(before.contains(from), "{before}");
    parts.insert(name.to_string(), before.replace(from, to).into_bytes());
}

fn attribute(element: &str, name: &str) -> Option<String> {
    let (_, value) = element.split_once(&format!(" {name}=\""))?;
    Some(value.split('"').next().unwrap().to_string())
}

fn rels_part(part: &str) -> String {
    let (folder, name) = part.rsplit_once('/').unwrap();
    format!("{folder}/_rels/{name}.rels")
}

/// The target of every relationship of `part` by id. Targets inside the
/// package are part names.
fn relationships(parts: &Parts, part: &str) -> BTreeMap<String, String> {
    text(parts, &rels_part(part))
        .split('<')
        .filter(|element| element.starts_with("Relationship "))
        .map(|element| {
            let target = attribute(element, "Target").unwrap();
            let target = target.replace("../", "xl/");
            (attribute(element, "Id").unwrap(), target)
        })
        .collect()
}

/// The part that `element` of `sheet` leads to.
fn drawing_part(parts: &Parts, sheet: &str, element: &str) -> Option<String> {
    let xml = text(parts, sheet);
    let (_, element) = xml.split_once(&format!("<{element} "))?;
    let r_id = attribute(&format!(" {element}"), "r:id").unwrap();
    Some(relationships(parts, sheet)[&r_id].clone())
}

fn drawing(parts: &Parts, sheet: &str, element: &str) -> Option<Drawing> {
    let part = drawing_part(parts, sheet, element)?;
    let pictures = relationships(parts, &part)
        .into_iter()
        .map(|(id, target)| {
            let picture = parts.get(&target).cloned();
            (id, picture.unwrap_or_else(|| target.into_bytes()))
        })
        .collect();
    Some((text(parts, &part), pictures))
}

#[test]
fn header_and_footer_pictures_are_written_back() {
    let source = unpack(&fixture());
    let book = read(&fixture(), true);

    let mut streaming =
        StreamingWriter::new(ZipWriter::new(Cursor::new(Vec::<u8>::new())), book.clone());
    for name in ["Header", "Footer"] {
        let sheet = streaming.take_sheet(name).unwrap();
        streaming.flush_sheet(sheet).unwrap();
    }

    for bytes in [write(&book), streaming.finish().unwrap().into_inner()] {
        let saved = unpack(&bytes);
        for (sheet, pictures) in [(SHEET_1, 1), (SHEET_2, 2)] {
            let saved_drawing = drawing(&saved, sheet, "legacyDrawingHF").unwrap();
            assert_eq!(saved_drawing.1.len(), pictures);
            assert!(Some(saved_drawing) == drawing(&source, sheet, "legacyDrawingHF"));
        }
        assert_ne!(
            drawing_part(&saved, SHEET_1, "legacyDrawing"),
            drawing_part(&saved, SHEET_1, "legacyDrawingHF")
        );

        let book = read(&bytes, true);
        assert_eq!(book.sheet(0).unwrap().comments().len(), 1);
        let header_footer = book.sheet(0).unwrap().header_footer();
        assert_eq!(header_footer.odd_header().value(), "&C&G");
        let header_footer = book.sheet(1).unwrap().header_footer();
        assert_eq!(header_footer.odd_footer().value(), "&L&G&R&G");
    }
}

#[test]
fn header_picture_gets_a_free_part_name() {
    let mut source = unpack(&fixture());
    let logo = source["xl/media/image1.png"].clone();
    source.insert("xl/media/my logo.png".to_string(), logo);
    let rels = rels_part(&drawing_part(&source, SHEET_1, "legacyDrawingHF").unwrap());
    replace(&mut source, &rels, "media/image1.png", "media/my logo.png");

    let mut book = read(&pack(&source), true);
    let mut marker = MarkerType::default();
    marker.set_coordinate("B2");
    let mut image = Image::default();
    let other = include_bytes!("../images/sample1.png");
    image.new_image_with_dimensions(80, 128, "image1.png", other.as_slice(), marker);
    book.sheet_mut(0).unwrap().add_image(image);

    let saved = unpack(&write(&book));
    assert!(!saved.keys().any(|name| name.contains(' ')));
    for sheet in [SHEET_1, SHEET_2] {
        let expected = drawing(&source, sheet, "legacyDrawingHF");
        assert!(drawing(&saved, sheet, "legacyDrawingHF") == expected);
    }
}

#[test]
fn header_picture_formats_have_a_content_type() {
    for (extension, content_type) in [
        ("PNG", "image/png"),
        ("jfif", "image/jpeg"),
        ("gif", "image/gif"),
        ("bmp", "image/bmp"),
        ("tif", "image/tiff"),
        ("ico", "image/x-icon"),
        ("svg", "image/svg+xml"),
        ("emz", "image/x-emz"),
        ("wmf", "image/x-wmf"),
        ("wmz", "image/x-wmz"),
    ] {
        let mut source = unpack(&fixture());
        let logo = source.remove("xl/media/image1.png").unwrap();
        source.insert(format!("xl/media/logo.{extension}"), logo);
        for sheet in [SHEET_1, SHEET_2] {
            let rels = rels_part(&drawing_part(&source, sheet, "legacyDrawingHF").unwrap());
            let name = format!("logo.{extension}");
            replace(&mut source, &rels, "image1.png", &name);
        }

        let saved = unpack(&write(&read(&pack(&source), true)));
        let expected = format!(
            r#"Extension="{}" ContentType="{content_type}""#,
            extension.to_lowercase()
        );
        assert!(text(&saved, "[Content_Types].xml").contains(&expected));
    }
}

#[test]
fn linked_header_picture_keeps_its_link() {
    const LINK: &str = "file:///C:/pictures/logo.png";
    let mut source = unpack(&fixture());
    let rels = rels_part(&drawing_part(&source, SHEET_1, "legacyDrawingHF").unwrap());
    replace(
        &mut source,
        &rels,
        r#"Target="../media/image1.png""#,
        &format!(r#"Target="{LINK}" TargetMode="External""#),
    );

    let saved = unpack(&write(&read(&pack(&source), true)));
    let rels = rels_part(&drawing_part(&saved, SHEET_1, "legacyDrawingHF").unwrap());
    assert!(text(&saved, &rels).contains(&format!(r#"Target="{LINK}" TargetMode="External""#)));
}

/// The comments and the header use one drawing here, and both tags are
/// repeated.
#[test]
fn last_valid_drawing_reference_is_used() {
    const NAMESPACE: &str =
        r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    const RELATIONSHIP: &str = r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing" Target="../drawings/vmlDrawing3.vml"/></Relationships>"#;
    let expected = unpack(&write(&read(&fixture(), true)));
    let comments = drawing_part(&expected, SHEET_1, "legacyDrawing").unwrap();
    let mut source = unpack(&fixture());
    let header_rels = rels_part(&drawing_part(&source, SHEET_1, "legacyDrawingHF").unwrap());
    let comment_rels = rels_part(&drawing_part(&source, SHEET_1, "legacyDrawing").unwrap());
    let rels = source[&header_rels].clone();
    source.insert(comment_rels, rels);
    let shared = drawing(&source, SHEET_1, "legacyDrawing");
    let rels = rels_part(SHEET_1);
    replace(&mut source, &rels, "</Relationships>", RELATIONSHIP);

    for (end, end_hf) in [("/>", "/>"), ("></legacyDrawing>", "></legacyDrawingHF>")] {
        let mut tags = String::new();
        for id in ["rId2", "rId1", "&bad;"] {
            tags += &format!(r#"<legacyDrawing {NAMESPACE} r:id="{id}"{end}"#);
        }
        for id in ["rId9", "rId1", "&bad;"] {
            tags += &format!(r#"<legacyDrawingHF {NAMESPACE} r:id="{id}"{end_hf}"#);
        }
        let mut source = source.clone();
        replace(
            &mut source,
            SHEET_1,
            r#"<legacyDrawing r:id="rId1"/><legacyDrawingHF r:id="rId2"/>"#,
            &tags,
        );
        let saved = unpack(&write(&read(&pack(&source), true)));
        assert!(saved[&comments] == expected[&comments]);
        assert!(drawing(&saved, SHEET_1, "legacyDrawingHF") == shared);
    }
}

#[test]
fn comments_keep_their_drawing_without_a_valid_reference() {
    let expected = unpack(&write(&read(&fixture(), true)));
    let comments = drawing_part(&expected, SHEET_1, "legacyDrawing").unwrap();
    for tags in [
        "",
        r#"<legacyDrawing r:id="rId77"/>"#,
        r#"<legacyDrawing r:id="&bad;"/><legacyDrawingHF r:id="&bad;"/>"#,
    ] {
        let mut source = unpack(&fixture());
        replace(
            &mut source,
            SHEET_1,
            r#"<legacyDrawing r:id="rId1"/><legacyDrawingHF r:id="rId2"/>"#,
            tags,
        );
        let saved = unpack(&write(&read(&pack(&source), true)));
        assert!(saved[&comments] == expected[&comments]);
        assert!(drawing_part(&saved, SHEET_1, "legacyDrawingHF").is_none());
    }
}

#[test]
fn drawing_references_to_other_parts_are_ignored() {
    const RELATIONSHIP: &str = r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image9.png"/></Relationships>"#;
    let expected = unpack(&write(&read(&fixture(), true)));
    let comments = drawing_part(&expected, SHEET_1, "legacyDrawing").unwrap();
    let mut source = unpack(&fixture());
    let vml = drawing_part(&source, SHEET_1, "legacyDrawingHF").unwrap();
    let rels = source[&rels_part(&vml)].clone();
    source.insert("xl/media/_rels/image9.png.rels".to_string(), rels);
    source.insert(
        "xl/media/image9.png".to_string(),
        b"<xml><v:shape id='a'>".to_vec(),
    );
    let rels = rels_part(SHEET_1);
    replace(&mut source, &rels, "</Relationships>", RELATIONSHIP);
    for id in ["rId1", "rId2"] {
        let old = format!(r#" r:id="{id}"/>"#);
        replace(&mut source, SHEET_1, &old, r#" r:id="rId9"/>"#);
    }

    let saved = unpack(&write(&read(&pack(&source), true)));
    assert!(saved[&comments] == expected[&comments]);
    assert!(drawing_part(&saved, SHEET_1, "legacyDrawingHF").is_none());
}

/// The picture of the comment box is in the file, linked or unknown.
#[test]
fn comment_box_pictures_can_be_missing() {
    const FILL: &str = r##"<v:fill color2="#ffffe1"/>"##;
    const LINK: &str = r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="file:///C:/a.png" TargetMode="External"/></Relationships>"#;
    let mut source = unpack(&fixture());
    let vml = drawing_part(&source, SHEET_1, "legacyDrawing").unwrap();
    let header_rels = rels_part(&drawing_part(&source, SHEET_1, "legacyDrawingHF").unwrap());
    let rels = text(&source, &header_rels);
    let rels = rels.replace("</Relationships>", LINK);
    source.insert(rels_part(&vml), rels.into_bytes());

    for element in ["fill", "imagedata"] {
        for (id, pictures) in [("rId1", 1), ("rId2", 0), ("rId9", 0)] {
            let mut source = source.clone();
            let picture = format!(r#"<v:{element} o:relid="{id}"/>"#);
            replace(&mut source, &vml, FILL, &picture);
            let saved = unpack(&write(&read(&pack(&source), true)));
            let part = drawing_part(&saved, SHEET_1, "legacyDrawing").unwrap();
            assert_eq!(text(&saved, &part).matches("o:relid").count(), pictures);
        }
    }
}

#[test]
fn ole_objects_keep_their_drawing() {
    const RELATIONSHIP: &str = r#"<Relationship Id="rId99" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing" Target="../drawings/vmlDrawing9.vml"/></Relationships>"#;
    let fixture = unpack(&fixture());
    let vml = drawing_part(&fixture, SHEET_1, "legacyDrawingHF").unwrap();
    let original = std::fs::read("./tests/test_files/aaa.xlsm").unwrap();
    let expected = unpack(&write(&read(&original, true)));
    let expected = drawing(&expected, SHEET_1, "legacyDrawing");

    let mut source = unpack(&original);
    for (name, part) in [
        ("xl/drawings/vmlDrawing9.vml", vml.as_str()),
        (
            "xl/drawings/_rels/vmlDrawing9.vml.rels",
            rels_part(&vml).as_str(),
        ),
        ("xl/media/image1.png", "xl/media/image1.png"),
    ] {
        source.insert(name.to_string(), fixture[part].clone());
    }
    replace(
        &mut source,
        SHEET_1,
        "<drawing ",
        "<headerFooter><oddHeader>&amp;C&amp;G</oddHeader></headerFooter><drawing ",
    );
    replace(
        &mut source,
        SHEET_1,
        "<oleObjects>",
        r#"<legacyDrawingHF r:id="rId99"/><oleObjects>"#,
    );
    // Shapes that are read later replace the earlier ones.
    let rels = rels_part(SHEET_1);
    replace(&mut source, &rels, "</Relationships>", RELATIONSHIP);

    let saved = unpack(&write(&read(&pack(&source), true)));
    assert!(drawing(&saved, SHEET_1, "legacyDrawing") == expected);
    assert!(
        drawing(&saved, SHEET_1, "legacyDrawingHF") == drawing(&source, SHEET_1, "legacyDrawingHF")
    );

    source.remove("xl/drawings/_rels/vmlDrawing9.vml.rels");
    let saved = unpack(&write(&read(&pack(&source), true)));
    assert!(drawing(&saved, SHEET_1, "legacyDrawing") == expected);
}

#[test]
fn drawing_is_written_while_a_picture_code_is_left() {
    let set_text: [fn(&mut HeaderFooter, &str); 6] = [
        |v, text| _ = v.odd_header_mut().set_value(text),
        |v, text| _ = v.odd_footer_mut().set_value(text),
        |v, text| _ = v.even_header_mut().set_value(text),
        |v, text| _ = v.even_footer_mut().set_value(text),
        |v, text| _ = v.first_header_mut().set_value(text),
        |v, text| _ = v.first_footer_mut().set_value(text),
    ];
    let mut book = read(&fixture(), true);
    for set in set_text {
        let header_footer = book.sheet_mut(0).unwrap().header_footer_mut();
        header_footer.odd_header_mut().set_value("");
        set(header_footer, "&C&G");
        let saved = unpack(&write(&book));
        assert!(drawing(&saved, SHEET_1, "legacyDrawingHF").is_some());
        set(book.sheet_mut(0).unwrap().header_footer_mut(), "&CTitle");
    }

    let saved = unpack(&write(&book));
    assert!(drawing_part(&saved, SHEET_1, "legacyDrawingHF").is_none());
    assert_eq!(relationships(&saved, SHEET_1).len(), 2);
    let drawings = saved.keys().filter(|name| name.contains("vmlDrawing"));
    // Comments of the first sheet, pictures of the second one.
    assert_eq!(drawings.count(), 3);
}

#[test]
fn missing_header_pictures_are_left_out() {
    let source = unpack(&fixture());
    let vml = drawing_part(&source, SHEET_1, "legacyDrawingHF").unwrap();
    for (part, pictures) in [
        (vml.as_str(), 2),
        (rels_part(&vml).as_str(), 2),
        ("xl/media/image1.png", 1),
    ] {
        let mut source = source.clone();
        source.remove(part).unwrap();
        let saved = unpack(&write(&read(&pack(&source), true)));
        assert!(drawing_part(&saved, SHEET_1, "legacyDrawingHF").is_none());
        let second = drawing(&saved, SHEET_2, "legacyDrawingHF").unwrap();
        assert_eq!(second.1.len(), pictures);
    }

    let mut source = source;
    replace(
        &mut source,
        SHEET_1,
        r#"HF r:id="rId2""#,
        r#"HF r:id="rId9""#,
    );
    let saved = unpack(&write(&read(&pack(&source), true)));
    assert!(drawing_part(&saved, SHEET_1, "legacyDrawingHF").is_none());

    let mut book = umya_spreadsheet::new_file();
    let header_footer = book.sheet_mut(0).unwrap().header_footer_mut();
    header_footer.odd_header_mut().set_value("&C&G");
    let saved = unpack(&write(&book));
    assert!(drawing_part(&saved, SHEET_1, "legacyDrawingHF").is_none());
}
