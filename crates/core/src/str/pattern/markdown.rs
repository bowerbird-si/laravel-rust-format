use comrak::{
    Arena, Options,
    html::{ChildRendering, Context, format_document_with_formatter, format_node_default},
    nodes::{Node, NodeValue},
    options::Plugins,
    parse_document,
};
use pcre2::bytes::RegexBuilder;
use std::{borrow::Cow, fmt, fmt::Write as _, sync::LazyLock};

/// PHP's `html_input` option for `Str::markdown` and `Str::inlineMarkdown`.
/// The default passes through HTML allowed by GFM's tag filter.
///
/// ```
/// use laravel_rust_format_core::str::{HtmlInput, MarkdownOptions, markdown_with};
/// let options = MarkdownOptions::default().html_input(HtmlInput::Escape);
/// assert_eq!(markdown_with("a <b>x</b>", &options), "<p>a &lt;b&gt;x&lt;/b&gt;</p>\n");
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum HtmlInput {
    /// Preserve raw HTML apart from the GFM-disallowed tags.
    #[default]
    Allow,
    /// Remove raw HTML nodes.
    Strip,
    /// Display raw HTML nodes as escaped text.
    Escape,
}

/// Supported options for `Str::markdown` and `Str::inlineMarkdown`. The defaults match
/// Laravel's HTML and link settings. PHP extension instances are specific to League CommonMark.
///
/// ```
/// use laravel_rust_format_core::str::{MarkdownOptions, markdown_with};
/// let options = MarkdownOptions::default().allow_unsafe_links(false);
/// assert_eq!(markdown_with("[x](javascript:foo)", &options), "<p><a>x</a></p>\n");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MarkdownOptions<'a> {
    /// How to handle raw HTML in the source.
    pub html_input: HtmlInput,
    /// Whether to render hrefs and image sources potentially unsafe for browsers.
    pub allow_unsafe_links: bool,
    /// Rendered text for a soft line break, inserted verbatim.
    pub soft_break: &'a str,
}

impl Default for MarkdownOptions<'_> {
    fn default() -> Self {
        Self {
            html_input: HtmlInput::Allow,
            allow_unsafe_links: true,
            soft_break: "\n",
        }
    }
}

impl<'a> MarkdownOptions<'a> {
    /// Sets the League CommonMark `html_input` option in `Str::markdown`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{HtmlInput, MarkdownOptions};
    /// assert_eq!(MarkdownOptions::default().html_input(HtmlInput::Strip).html_input, HtmlInput::Strip);
    /// ```
    pub fn html_input(mut self, html_input: HtmlInput) -> Self {
        self.html_input = html_input;
        self
    }

    /// Sets the League CommonMark `allow_unsafe_links` option in `Str::markdown`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::MarkdownOptions;
    /// assert!(!MarkdownOptions::default().allow_unsafe_links(false).allow_unsafe_links);
    /// ```
    pub fn allow_unsafe_links(mut self, allow: bool) -> Self {
        self.allow_unsafe_links = allow;
        self
    }

    /// Sets the League CommonMark `renderer.soft_break` option in `Str::markdown`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::MarkdownOptions;
    /// assert_eq!(MarkdownOptions::default().soft_break("<br>").soft_break, "<br>");
    /// ```
    pub fn soft_break(mut self, soft_break: &'a str) -> Self {
        self.soft_break = soft_break;
        self
    }
}

/// PHP's `Str::markdown($string)`. Renders CommonMark with GFM tables, bare autolinks,
/// strikethrough, task lists and the GFM tag filter. HTML is **not byte-exact** with League
/// CommonMark in every case. The default permits raw HTML and unsafe link schemes.
///
/// ```
/// use laravel_rust_format_core::str::markdown;
/// assert_eq!(markdown("## Heading\n\n~~old~~"), "<h2>Heading</h2>\n<p><del>old</del></p>\n");
/// ```
pub fn markdown(input: &str) -> String {
    markdown_with(input, &MarkdownOptions::default())
}

/// PHP's `Str::markdown($string, $options)` with the options in [`MarkdownOptions`].
/// HTML is **not byte-exact** with League CommonMark in every case.
///
/// ```
/// use laravel_rust_format_core::str::{MarkdownOptions, markdown_with};
/// let options = MarkdownOptions::default().soft_break("<br />");
/// assert_eq!(markdown_with("a\nb", &options), "<p>a<br />b</p>\n");
/// ```
pub fn markdown_with(input: &str, settings: &MarkdownOptions<'_>) -> String {
    let arena = Arena::new();
    let options = comrak_options();
    let root = parse_document(&arena, input, &options);
    render(root, &options, settings, None)
}

/// PHP's `Str::inlineMarkdown($string)`. Renders inline constructs without paragraph
/// wrappers. Ordinary block syntax stays literal, and GFM tables can still render.
/// The Comrak-based approximation is **not byte-exact** with League CommonMark.
///
/// ```
/// use laravel_rust_format_core::str::inline_markdown;
/// assert_eq!(inline_markdown("# **Hello**\n- ~~old~~"), "# <strong>Hello</strong>\n- <del>old</del>\n");
/// ```
pub fn inline_markdown(input: &str) -> String {
    inline_markdown_with(input, &MarkdownOptions::default())
}

/// PHP's `Str::inlineMarkdown($string, $options)` with the options in [`MarkdownOptions`].
/// HTML is **not byte-exact** with League CommonMark in every case.
///
/// ```
/// use laravel_rust_format_core::str::{HtmlInput, MarkdownOptions, inline_markdown_with};
/// let options = MarkdownOptions::default().html_input(HtmlInput::Strip);
/// assert_eq!(inline_markdown_with("<b>Hello</b>", &options), "Hello\n");
/// ```
pub fn inline_markdown_with(input: &str, settings: &MarkdownOptions<'_>) -> String {
    let arena = Arena::new();
    let mut options = comrak_options();
    options.extension.tasklist = false;
    options.parse.ignore_setext = true;

    let input = input.replace("\r\n", "\n").replace('\r', "\n");
    let marker = inline_marker(&input);
    let shielded = shield_blocks(&input, &marker);
    let root = parse_document(&arena, &shielded, &options);
    let mut html = String::new();
    for (index, node) in root.children().enumerate() {
        if index != 0 {
            html.push('\n');
        }
        let block = render(node, &options, settings, Some(&marker));
        if matches!(node.data().value, NodeValue::Table(_)) {
            html.push_str(block.strip_suffix('\n').unwrap_or(&block));
        } else {
            html.push_str(&block);
        }
    }
    html.replace(&marker, "").replace(marker.trim_end(), "")
}

fn inline_marker(input: &str) -> String {
    let decoded = decode_marker_entities(input);
    let input = decoded.as_deref().unwrap_or(input);
    let used: std::collections::HashSet<usize> = input
        .match_indices('\u{e000}')
        .filter_map(|(start, prefix)| {
            let tail = &input[start + prefix.len()..];
            let length = tail.bytes().take_while(u8::is_ascii_digit).count();
            let digits = &tail[..length];
            if (length > 1 && digits.starts_with('0')) || !tail[length..].starts_with('\u{e001}') {
                return None;
            }
            digits.parse().ok()
        })
        .collect();
    let mut index = 0;
    while used.contains(&index) {
        index += 1;
    }
    format!("\u{e000}{index}\u{e001} ")
}

fn decode_marker_entities(input: &str) -> Option<String> {
    // Comrak 1 decodes numeric references to private-use characters. Reserve
    // markers even when their delimiters or digits are written as references.
    // Scan a copy for collisions, leaving the Markdown source untouched.
    let mut decoded = None;
    let mut copied = 0;
    for (start, _) in input.match_indices("&#") {
        let tail = &input[start + 2..];
        let (digits, radix, max) = match tail.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, 6),
            None => (tail, 10, 7),
        };
        let len = digits.chars().take(max).take_while(|c| c.is_digit(radix)).count();
        if !digits[len..].starts_with(';') {
            continue;
        }
        let Ok(value) = u32::from_str_radix(&digits[..len], radix) else {
            continue;
        };
        let Some(ch @ ('\u{e000}' | '\u{e001}' | '0'..='9')) = char::from_u32(value) else {
            continue;
        };
        let output = decoded.get_or_insert_with(|| String::with_capacity(input.len()));
        output.push_str(&input[copied..start]);
        output.push(ch);
        copied = start + 2 + usize::from(radix == 16) + len + 1;
    }
    if let Some(output) = &mut decoded {
        output.push_str(&input[copied..]);
    }
    decoded
}

fn shield_blocks(input: &str, marker: &str) -> String {
    // Comrak has no inlines-only parser. Keep potential block openers inside a
    // paragraph so delimiters and links still receive the ordinary inline parse.
    let mut output = String::with_capacity(input.len());
    let mut after_reference_label = false;
    for line in input.split_inclusive('\n') {
        let line = line.trim_start_matches([' ', '\t']);
        let trimmed = line.trim_end_matches([' ', '\t', '\n']);
        if starts_block(trimmed) && !(after_reference_label && trimmed.starts_with('<')) {
            output.push_str(marker);
        }
        output.push_str(line);
        after_reference_label = trimmed.starts_with('[') && trimmed.ends_with("]:");
    }
    output
}

fn starts_block(line: &str) -> bool {
    if line.starts_with(['#', '>', '<']) || line.starts_with("```") || line.starts_with("~~~") {
        return true;
    }
    if matches!(line, "-" | "+" | "*")
        || ["- ", "+ ", "* ", "-\t", "+\t", "*\t"]
            .iter()
            .any(|prefix| line.starts_with(prefix))
    {
        return true;
    }
    if let Some(marker @ (b'*' | b'-' | b'_')) = line.bytes().next()
        && line
            .bytes()
            .filter(|byte| *byte != b' ' && *byte != b'\t')
            .all(|byte| byte == marker)
        && line.bytes().filter(|byte| *byte == marker).count() >= 3
    {
        return true;
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    (1..=9).contains(&digits)
        && line
            .as_bytes()
            .get(digits)
            .is_some_and(|byte| matches!(byte, b'.' | b')'))
        && line
            .as_bytes()
            .get(digits + 1)
            .is_none_or(|byte| matches!(byte, b' ' | b'\t'))
}

fn comrak_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.render.r#unsafe = true;
    options
}

struct RenderSettings<'a> {
    php: &'a MarkdownOptions<'a>,
    inline_marker: Option<&'a str>,
}

fn render(
    node: Node<'_>,
    options: &Options<'_>,
    settings: &MarkdownOptions<'_>,
    inline_marker: Option<&str>,
) -> String {
    let mut output = String::new();
    // The formatter writes to String and the node handlers only return write errors.
    let _ = format_document_with_formatter(
        node,
        options,
        &mut output,
        &Plugins::default(),
        format_node,
        RenderSettings {
            php: settings,
            inline_marker,
        },
    );
    output
}

fn format_node(
    context: &mut Context<'_, '_, RenderSettings<'_>>,
    node: Node<'_>,
    entering: bool,
) -> Result<ChildRendering, fmt::Error> {
    match node.data().value {
        NodeValue::Paragraph if context.user.inline_marker.is_some() => {
            if !entering {
                context.write_char('\n')?;
            }
        }
        NodeValue::Code(ref code) if context.user.inline_marker.is_some() => {
            if entering {
                let Some(marker) = context.user.inline_marker else {
                    return format_node_default(context, node, entering);
                };
                context.write_str("<code>")?;
                if let Some(text) = code.literal.strip_suffix(marker.trim_end()) {
                    // The marker occupied the last line of the code span. Comrak
                    // already removed the leading padding if there was any.
                    let text = text.strip_suffix(' ').unwrap_or(text).replace(marker, "");
                    context.escape(if text.is_empty() { " " } else { &text })?;
                } else {
                    context.escape(&code.literal.replace(marker, ""))?;
                }
                context.write_str("</code>")?;
            }
        }
        NodeValue::SoftBreak => {
            if entering {
                context.write_str(context.user.php.soft_break)?;
            }
        }
        NodeValue::HtmlInline(ref raw) if entering => render_html(context, raw)?,
        NodeValue::HtmlBlock(ref raw) if entering => {
            if context.user.php.html_input == HtmlInput::Strip {
                if node.previous_sibling().is_some() || node.next_sibling().is_some() {
                    context.lf()?;
                }
            } else {
                context.cr()?;
                render_html(context, &raw.literal)?;
                context.cr()?;
            }
        }
        NodeValue::TaskItem(ref task) => {
            if entering {
                context.cr()?;
                context.write_str("<li><input ")?;
                if task.symbol.is_some() {
                    context.write_str("checked=\"\" ")?;
                }
                context.write_str("disabled=\"\" type=\"checkbox\"> ")?;
            } else {
                context.write_str("</li>\n")?;
            }
        }
        NodeValue::Link(ref link) => {
            if entering {
                context.write_str("<a")?;
                if !unsafe_link(context.user.php, &link.url) {
                    context.write_str(" href=\"")?;
                    render_url(context, &link.url)?;
                    context.write_char('"')?;
                }
                render_title(context, &link.title)?;
                context.write_char('>')?;
            } else {
                context.write_str("</a>")?;
            }
        }
        NodeValue::Image(ref image) => {
            if entering {
                context.write_str("<img src=\"")?;
                if !unsafe_link(context.user.php, &image.url) {
                    render_url(context, &image.url)?;
                }
                context.write_str("\" alt=\"")?;
                for child in node.descendants().skip(1) {
                    match child.data().value {
                        NodeValue::Text(ref literal) => context.escape(literal)?,
                        NodeValue::HtmlInline(ref literal) => context.escape(literal)?,
                        NodeValue::Code(ref code) => context.escape(&code.literal)?,
                        NodeValue::SoftBreak | NodeValue::LineBreak => context.write_char('\n')?,
                        _ => {}
                    }
                }
                context.write_char('"')?;
                render_title(context, &image.title)?;
                context.write_str(" />")?;
                return Ok(ChildRendering::Skip);
            }
        }
        _ => return format_node_default(context, node, entering),
    }
    Ok(ChildRendering::HTML)
}

fn render_html(context: &mut Context<'_, '_, RenderSettings<'_>>, raw: &str) -> fmt::Result {
    static TAGFILTER: LazyLock<Option<pcre2::bytes::Regex>> = LazyLock::new(|| {
        RegexBuilder::new()
            .caseless(true)
            .build(r"</?(?:title|textarea|style|xmp|iframe|noembed|noframes|script|plaintext)(?=[\s/>]|$)")
            .ok()
    });
    match context.user.php.html_input {
        HtmlInput::Strip => Ok(()),
        HtmlInput::Escape => context.escape(raw),
        HtmlInput::Allow => {
            let Some(filter) = TAGFILTER.as_ref() else {
                return context.escape(raw);
            };
            let mut end = 0;
            for hit in filter.find_iter(raw.as_bytes()) {
                let Ok(hit) = hit else {
                    return context.escape(&raw[end..]);
                };
                context.write_str(&raw[end..hit.start()])?;
                context.write_str("&lt;")?;
                end = hit.start() + 1;
            }
            context.write_str(&raw[end..])
        }
    }
}

fn render_title(context: &mut Context<'_, '_, RenderSettings<'_>>, title: &str) -> fmt::Result {
    if !title.is_empty() {
        context.write_str(" title=\"")?;
        context.escape(title)?;
        context.write_char('"')?;
    }
    Ok(())
}

fn render_url(context: &mut Context<'_, '_, RenderSettings<'_>>, url: &str) -> fmt::Result {
    let bytes = url.as_bytes();
    for (index, &byte) in bytes.iter().enumerate() {
        match byte {
            b'&' => context.write_str("&amp;")?,
            b'%' if bytes
                .get(index + 1..index + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)) =>
            {
                context.write_char('%')?;
            }
            byte if byte.is_ascii_alphanumeric() || b"~!@#$*()-_=+;:,./?'".contains(&byte) => {
                context.write_char(byte as char)?;
            }
            _ => write!(context, "%{byte:02X}")?,
        }
    }
    Ok(())
}

fn unsafe_link(settings: &MarkdownOptions<'_>, url: &str) -> bool {
    if settings.allow_unsafe_links {
        return false;
    }
    let url = if url.contains(['\t', '\n', '\r']) {
        Cow::Owned(url.replace(['\t', '\n', '\r'], ""))
    } else {
        Cow::Borrowed(url)
    };
    let url = url
        .trim_start_matches(|character| character <= ' ')
        .to_ascii_lowercase();
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    match scheme {
        "javascript" | "vbscript" | "file" => true,
        "data" => !rest.strip_prefix("image/").is_some_and(|kind| {
            ["png", "gif", "jpeg", "webp"]
                .iter()
                .any(|allowed| kind.starts_with(allowed))
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_marker_avoids_mixed_literal_and_encoded_collisions() {
        let input = "# **Heading**\n&#xE000;&#48;&#XE001; \u{e000}1&#57345; kept";
        assert_eq!(
            inline_markdown(input),
            "# <strong>Heading</strong>\n\u{e000}0\u{e001} \u{e000}1\u{e001} kept\n"
        );
    }
}
