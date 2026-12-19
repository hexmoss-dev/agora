use meridian_toolkit::RichRun;
use roxmltree::{Document, Node};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkupBlock {
    Paragraph(Vec<MarkupSpan>),
    BulletList(Vec<Vec<MarkupSpan>>),
    OrderedList(Vec<Vec<MarkupSpan>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkupSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl MarkupSpan {
    fn plain(text: String) -> Self {
        Self {
            text,
            bold: false,
            italic: false,
            code: false,
            link: None,
        }
    }
}

const MAX_MARKUP_BYTES: usize = 256 * 1024;

pub fn parse_appstream_markup(raw: &str) -> Vec<MarkupBlock> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.len() > MAX_MARKUP_BYTES {
        let mut end = MAX_MARKUP_BYTES;
        while end > 0 && !trimmed.is_char_boundary(end) {
            end -= 1;
        }
        return fallback_paragraphs(&trimmed[..end]);
    }
    let wrapped = format!("<root>{trimmed}</root>");
    let Ok(doc) = Document::parse(&wrapped) else {
        return fallback_paragraphs(trimmed);
    };
    let mut blocks = Vec::new();
    for child in doc.root_element().children() {
        collect_block(child, &mut blocks);
    }
    if blocks.is_empty() {
        fallback_paragraphs(trimmed)
    } else {
        blocks
    }
}

pub fn render_rich_text<M>(
    blocks: &[MarkupBlock],
    on_link: impl Fn(String) -> M + 'static,
) -> meridian_toolkit::View<M>
where
    M: 'static,
{
    let mut runs = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        if index > 0 {
            runs.push(RichRun::text("\n\n"));
        }
        append_block(&mut runs, block);
    }
    meridian_toolkit::rich_text(runs).on_link(on_link).into()
}

fn append_block(runs: &mut Vec<RichRun>, block: &MarkupBlock) {
    match block {
        MarkupBlock::Paragraph(spans) => append_spans(runs, spans),
        MarkupBlock::BulletList(items) => {
            for (index, spans) in items.iter().enumerate() {
                if index > 0 {
                    runs.push(RichRun::text("\n"));
                }
                runs.push(RichRun::text("• "));
                append_spans(runs, spans);
            }
        }
        MarkupBlock::OrderedList(items) => {
            for (index, spans) in items.iter().enumerate() {
                if index > 0 {
                    runs.push(RichRun::text("\n"));
                }
                runs.push(RichRun::text(format!("{}. ", index + 1)));
                append_spans(runs, spans);
            }
        }
    }
}

fn append_spans(runs: &mut Vec<RichRun>, spans: &[MarkupSpan]) {
    for span in spans {
        let mut run = RichRun::text(span.text.clone());
        if span.bold {
            run = run.bold();
        }
        if span.italic {
            run = run.italic();
        }
        if span.code {
            run = run.code();
        }
        if let Some(href) = &span.link {
            run = run.link(href.clone());
        }
        runs.push(run);
    }
}

fn collect_block(node: Node<'_, '_>, out: &mut Vec<MarkupBlock>) {
    if node.is_text() {
        let normalized = collapse_whitespace(node.text().unwrap_or_default());
        if !normalized.is_empty() {
            out.push(MarkupBlock::Paragraph(vec![MarkupSpan::plain(normalized)]));
        }
        return;
    }
    if !node.is_element() {
        return;
    }
    match node.tag_name().name() {
        "p" => {
            let spans = collect_inline_spans(node);
            if !spans.is_empty() {
                out.push(MarkupBlock::Paragraph(spans));
            }
        }
        "ul" => {
            let items = collect_list_items(node);
            if !items.is_empty() {
                out.push(MarkupBlock::BulletList(items));
            }
        }
        "ol" => {
            let items = collect_list_items(node);
            if !items.is_empty() {
                out.push(MarkupBlock::OrderedList(items));
            }
        }
        _ => {
            for child in node.children() {
                collect_block(child, out);
            }
        }
    }
}

fn collect_list_items(list_node: Node<'_, '_>) -> Vec<Vec<MarkupSpan>> {
    list_node
        .children()
        .filter(|child| child.is_element() && child.tag_name().name() == "li")
        .map(collect_inline_spans)
        .filter(|spans| !spans.is_empty())
        .collect()
}

fn collect_inline_spans(node: Node<'_, '_>) -> Vec<MarkupSpan> {
    let mut spans = Vec::new();
    walk_inline(node, &InlineStyle::default(), &mut spans);
    trim_span_edges(&mut spans);
    spans
}

#[derive(Default, Clone)]
struct InlineStyle {
    bold: bool,
    italic: bool,
    code: bool,
    link: Option<String>,
}

fn walk_inline(node: Node<'_, '_>, style: &InlineStyle, out: &mut Vec<MarkupSpan>) {
    for child in node.children() {
        if child.is_text() {
            let text = collapse_whitespace_preserving_edges(child.text().unwrap_or_default());
            if !text.is_empty() {
                out.push(MarkupSpan {
                    text,
                    bold: style.bold,
                    italic: style.italic,
                    code: style.code,
                    link: style.link.clone(),
                });
            }
        } else if child.is_element() {
            let tag = child.tag_name().name();
            let link = if tag == "a" {
                child
                    .attribute("href")
                    .map(str::trim)
                    .filter(|href| !href.is_empty())
                    .map(str::to_owned)
                    .or_else(|| style.link.clone())
            } else {
                style.link.clone()
            };
            let next = InlineStyle {
                bold: style.bold || matches!(tag, "strong" | "b"),
                italic: style.italic || matches!(tag, "em" | "i"),
                code: style.code || tag == "code",
                link,
            };
            walk_inline(child, &next, out);
        }
    }
}

fn trim_span_edges(spans: &mut Vec<MarkupSpan>) {
    if let Some(first) = spans.first_mut() {
        first.text = first.text.trim_start().to_owned();
    }
    if let Some(last) = spans.last_mut() {
        last.text = last.text.trim_end().to_owned();
    }
    spans.retain(|span| !span.text.is_empty());
}

fn fallback_paragraphs(text: &str) -> Vec<MarkupBlock> {
    text.split("\n\n")
        .map(collapse_whitespace)
        .filter(|para| !para.is_empty())
        .map(|para| MarkupBlock::Paragraph(vec![MarkupSpan::plain(para)]))
        .collect()
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn collapse_whitespace_preserving_edges(text: &str) -> String {
    let leading_space = text.chars().next().is_some_and(char::is_whitespace);
    let trailing_space = text.chars().last().is_some_and(char::is_whitespace);
    let collapsed = collapse_whitespace(text);
    if collapsed.is_empty() {
        return if leading_space || trailing_space {
            " ".to_owned()
        } else {
            String::new()
        };
    }
    let mut result = String::with_capacity(collapsed.len() + 2);
    if leading_space {
        result.push(' ');
    }
    result.push_str(&collapsed);
    if trailing_space {
        result.push(' ');
    }
    result
}

#[cfg(test)]
mod tests {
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
}
