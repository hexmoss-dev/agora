use super::*;

#[test]
fn parses_paragraphs_lists_and_inline_styles() {
    let xml = "<p>Fast <em>native</em> viewer with <code>Vulkan</code> and <a href=\"https://example.org\">docs</a>.</p>\
               <ul><li>First item</li><li><strong>Bold</strong> item</li></ul>\
               <ol><li>Step one</li><li>Step two</li></ol>";
    let blocks = parse_appstream_markup(xml);
    assert_eq!(blocks.len(), 3);
    let MarkupBlock::Paragraph(spans) = &blocks[0] else {
        panic!("expected paragraph");
    };
    assert!(spans.iter().any(|s| s.italic && s.text == "native"));
    assert!(spans.iter().any(|s| s.code && s.text == "Vulkan"));
    assert!(
        spans
            .iter()
            .any(|s| s.text == "docs" && s.link.as_deref() == Some("https://example.org"))
    );
    let MarkupBlock::BulletList(bullets) = &blocks[1] else {
        panic!("expected bullet list");
    };
    assert_eq!(bullets.len(), 2);
    assert!(bullets[1][0].bold && bullets[1][0].text == "Bold");
    let MarkupBlock::OrderedList(ordered) = &blocks[2] else {
        panic!("expected ordered list");
    };
    assert_eq!(ordered.len(), 2);
}

#[test]
fn falls_back_cleanly_on_plain_text_and_malformed_xml() {
    let plain = "First paragraph.\n\nSecond <unclosed paragraph.";
    let blocks = parse_appstream_markup(plain);
    assert_eq!(blocks.len(), 2);
    assert_eq!(parse_appstream_markup("   "), Vec::new());
}
