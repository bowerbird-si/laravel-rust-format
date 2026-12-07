use comrak::{
    Arena, Options,
    html::{ChildRendering, Context, format_document_with_formatter, format_node_default},
    nodes::{Ast, Node, NodeValue},
    options::Plugins,
    parse_document,
};
use pcre2::bytes::RegexBuilder;

mod autolink;
use std::{borrow::Cow, collections::BTreeMap, fmt, fmt::Write as _, sync::LazyLock};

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
/// strikethrough, task lists and the GFM tag filter. The default permits raw HTML and unsafe link schemes.
///
/// ```
/// use laravel_rust_format_core::str::markdown;
/// assert_eq!(markdown("## Heading\n\n~~old~~"), "<h2>Heading</h2>\n<p><del>old</del></p>\n");
/// ```
pub fn markdown(input: &str) -> String {
    markdown_with(input, &MarkdownOptions::default())
}

/// PHP's `Str::markdown($string, $options)` with the options in [`MarkdownOptions`].
///
/// ```
/// use laravel_rust_format_core::str::{MarkdownOptions, markdown_with};
/// let options = MarkdownOptions::default().soft_break("<br />");
/// assert_eq!(markdown_with("a\nb", &options), "<p>a<br />b</p>\n");
/// ```
pub fn markdown_with(input: &str, settings: &MarkdownOptions<'_>) -> String {
    let arena = Arena::new();
    let options = comrak_options();
    let root = parse_tables(&arena, input, &options, None);
    render(root, &options, settings, false)
}

/// PHP's `Str::inlineMarkdown($string)`. Renders inline constructs without paragraph
/// wrappers. Ordinary block syntax stays literal, and GFM tables can still render.
///
/// ```
/// use laravel_rust_format_core::str::inline_markdown;
/// assert_eq!(inline_markdown("# **Hello**\n- ~~old~~"), "# <strong>Hello</strong>\n- <del>old</del>\n");
/// ```
pub fn inline_markdown(input: &str) -> String {
    inline_markdown_with(input, &MarkdownOptions::default())
}

/// PHP's `Str::inlineMarkdown($string, $options)` with the options in [`MarkdownOptions`].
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
    let root = parse_tables(&arena, &shielded, &options, Some(&marker));
    // Remove shielding before rendering flattens adjacent nodes (e.g. image
    // alt text), which can assemble a marker-looking sequence from user text.
    let bare_marker = marker.trim_end();
    rewrite_literals(root, |literal, code| {
        if code && let Some(text) = literal.strip_suffix(bare_marker) {
            let text = text.strip_suffix(' ').unwrap_or(text).replace(&marker, "");
            return Some(if text.is_empty() { " ".to_owned() } else { text });
        }
        literal
            .contains(bare_marker)
            .then(|| literal.replace(&marker, "").replace(bare_marker, ""))
    });
    let mut html = String::new();
    for (index, node) in root.children().enumerate() {
        if index != 0 {
            html.push('\n');
        }
        let block = render(node, &options, settings, true);
        if matches!(node.data().value, NodeValue::Table(_)) {
            html.push_str(block.strip_suffix('\n').unwrap_or(&block));
        } else {
            html.push_str(&block);
        }
    }
    html
}

// Apply the compatibility fixes before moving table cells out of their
// synthetic paragraphs, while their source positions still refer to the input.
fn parse_inlines_compat<'a>(
    arena: &'a Arena<'a>,
    input: &str,
    options: &Options<'_>,
    block_marker: Option<&str>,
) -> Node<'a> {
    let root = parse_document(arena, input, options);
    if let Some(shielded) = autolink::shield(root, input, block_marker) {
        let mut options = options.clone();
        if !shielded.references.is_empty() {
            options.parse.broken_link_callback = Some(std::sync::Arc::new(
                |reference: comrak::options::BrokenLinkReference<'_>| {
                    shielded.references.get(reference.original).cloned()
                },
            ));
        }
        let reparsed = parse_document(arena, &shielded.source, &options);
        // If Comrak reclassified a shielded run as something other than
        // inline text, keep the first tree instead of leaking a placeholder.
        if autolink::restore(arena, reparsed, &shielded) {
            restore_break_tabs(arena, reparsed, &shielded.source);
            return reparsed;
        }
    }
    restore_break_tabs(arena, root, input);
    root
}

fn restore_break_tabs<'a>(arena: &'a Arena<'a>, root: Node<'a>, source: &str) {
    if !source.contains('\t') {
        return;
    }
    let lf_source = source.contains("\r\n").then(|| source.replace("\r\n", "\n"));
    let lines: Vec<_> = lf_source.as_deref().unwrap_or(source).split(['\n', '\r']).collect();

    for node in root.descendants() {
        let ast = node.data();
        let pos = ast.sourcepos;
        if matches!(ast.value, NodeValue::SoftBreak | NodeValue::LineBreak)
            && let Some(line) = pos.start.line.checked_sub(1).and_then(|i| lines.get(i))
        {
            // League strips only the final ASCII spaces (two or more make
            // a hard break), retaining tabs and spaces before them.
            let kept = line.trim_end_matches(' ');
            let tabs = &kept[kept.trim_end_matches([' ', '\t']).len()..];
            if !tabs.is_empty() {
                node.insert_before(arena.alloc(Ast::new(NodeValue::Text(tabs.to_owned().into()), pos.start).into()));
            }
        }
    }
}

// League CommonMark removes the last backslash before a pipe at the table
// stage, even in an even-length run. Comrak treats those pipes as separators.
fn parse_tables<'a>(arena: &'a Arena<'a>, input: &str, options: &Options<'_>, block_marker: Option<&str>) -> Node<'a> {
    let original = parse_inlines_compat(arena, input, options, block_marker);
    if !input.contains(r"\\|") {
        return original;
    }

    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let normalized = normalized.strip_prefix('\u{feff}').unwrap_or(&normalized);
    let lines: Vec<_> = normalized.split_inclusive('\n').collect();
    let mut candidates = BTreeMap::new();
    for (index, line) in lines.iter().enumerate() {
        let mut probe = None;
        for (pipe, _) in line.match_indices('|') {
            if even_backslash_run(&line[..pipe]) {
                // Break the run without changing column offsets or hiding the
                // pipe from Comrak's block parser.
                probe.get_or_insert_with(|| line.as_bytes().to_vec())[pipe - 2] = b'x';
            }
        }
        if let Some(probe) = probe
            && let Ok(probe) = String::from_utf8(probe)
        {
            candidates.insert(index + 1, probe);
        }
    }
    if candidates.is_empty() {
        return original;
    }

    let probe_input: String = lines
        .iter()
        .enumerate()
        .map(|(i, line)| candidates.get(&(i + 1)).map_or(*line, String::as_str))
        .collect();
    let probe_arena = Arena::new();
    let probe = parse_document(&probe_arena, &probe_input, options);
    let probe_headers: std::collections::BTreeSet<_> = table_rows(probe)
        .filter_map(|row| {
            let ast = row.data();
            matches!(&ast.value, NodeValue::TableRow(metadata) if metadata.header).then_some(ast.sourcepos.start.line)
        })
        .collect();
    let mut edits = BTreeMap::new();
    let mut delimiter_marker = None;
    for row in table_rows(original) {
        let row = row.data();
        let line = row.sourcepos.start.line;
        if matches!(&row.value, NodeValue::TableRow(metadata) if metadata.header)
            && candidates.contains_key(&line)
            && !probe_headers.contains(&line)
            && let Some(delimiter) = lines.get(line)
            && let Some(dash) = delimiter.rfind('-')
        {
            // Comrak stops trying to open tables in a paragraph after a
            // rejected delimiter. Hide its delimiter syntax, but retain all
            // its original bytes and cell boundaries: the same line may be
            // a table header or part of a code span in the final tree.
            let marker = delimiter_marker.get_or_insert_with(|| inline_marker(normalized));
            let (before, after) = delimiter.split_at(dash + 1);
            edits.insert(line + 1, format!("{before}{}{after}", marker.trim_end()));
        }
    }
    // Suppressing a false delimiter can uncover another table. Discover its
    // rows against the combined edits, with at most one extra probe for the
    // whole document rather than reparsing once per rejected delimiter.
    let probe = if edits.is_empty() {
        probe
    } else {
        let input: String = lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                edits
                    .get(&(i + 1))
                    .or_else(|| candidates.get(&(i + 1)))
                    .map_or(*line, String::as_str)
            })
            .collect();
        parse_document(&probe_arena, &input, options)
    };
    let mut rows = BTreeMap::new();
    for row in table_rows(probe) {
        let start = row.data().sourcepos.start;
        if let Some(replacement) = candidates.get(&start.line)
            && let Some(line) = lines.get(start.line.saturating_sub(1))
            && let Some(raw) = line.get(start.column.saturating_sub(1)..)
        {
            edits.insert(start.line, replacement.clone());
            rows.insert(start.line, league_table_cells(raw, row.children().count()));
        }
    }

    if edits.is_empty() {
        return original;
    }

    // Parse the corrected cells as independent inline sequences, in the same
    // document as the table so they can still resolve reference links. A plain
    // word and a space keep cell content from opening blocks and give leading
    // inline delimiters the same whitespace boundary as the start of a cell.
    let mut source = String::new();
    let mut locations = Vec::new();
    for (line, cells) in rows {
        for (column, cell) in cells {
            locations.push((line, column));
            source.push_str("cell ");
            source.push_str(&cell);
            source.push_str("\n\n");
        }
    }
    for (i, line) in lines.iter().enumerate() {
        source.push_str(edits.get(&(i + 1)).map_or(*line, String::as_str));
    }
    let root = parse_inlines_compat(arena, &source, options, block_marker);
    let prefix_lines = locations.len() * 2;
    let mut paragraphs = BTreeMap::new();
    for (location, node) in locations.into_iter().zip(root.children()) {
        paragraphs.insert(location, node);
    }
    for paragraph in paragraphs.values() {
        paragraph.detach();
        if let Some(first) = paragraph.first_child()
            && let NodeValue::Text(text) = &mut first.data_mut().value
            && let Some(rest) = text.strip_prefix("cell ")
        {
            *text = rest.to_owned().into();
        }
    }
    for row in table_rows(root) {
        let line = row.data().sourcepos.start.line.saturating_sub(prefix_lines);
        if paragraphs.range((line, 0)..=(line, usize::MAX)).next().is_none() {
            continue;
        }
        for (column, target) in row.children().enumerate() {
            if let Some(paragraph) = paragraphs.remove(&(line, column)) {
                while let Some(child) = target.first_child() {
                    child.detach();
                }
                while let Some(child) = paragraph.first_child() {
                    target.append(child);
                }
            }
        }
    }
    if let Some(marker) = delimiter_marker {
        let token = marker.trim_end();
        rewrite_literals(root, |literal, _| {
            literal.contains(token).then(|| literal.replace(token, ""))
        });
    }
    root
}

// Keep compatibility markers out of rendering. In particular, text from
// distinct nodes must remain distinct while testing for marker collisions.
fn rewrite_literals(root: Node<'_>, rewrite: impl Fn(&str, bool) -> Option<String>) {
    for node in root.descendants() {
        let mut ast = node.data_mut();
        let literal = match &mut ast.value {
            NodeValue::Text(text) => {
                if let Some(clean) = rewrite(text, false) {
                    *text = clean.into();
                }
                continue;
            }
            NodeValue::Code(code) => {
                if let Some(clean) = rewrite(&code.literal, true) {
                    code.literal = clean;
                }
                continue;
            }
            NodeValue::HtmlInline(raw) => raw,
            NodeValue::HtmlBlock(raw) => &mut raw.literal,
            NodeValue::CodeBlock(code) => &mut code.literal,
            NodeValue::Link(link) | NodeValue::Image(link) => &mut link.title,
            _ => continue,
        };
        if let Some(clean) = rewrite(literal, false) {
            *literal = clean;
        }
    }
}

fn table_rows<'a>(root: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    root.descendants()
        .filter(|node| matches!(node.data().value, NodeValue::TableRow(_)))
}

// Return corrected source only for cells affected by the probe. Comrak has
// already parsed the other cells, including any padding or discarded columns.
fn league_table_cells(line: &str, count: usize) -> Vec<(usize, String)> {
    let line = line.replace('\0', "\u{fffd}");
    let line = line.trim_matches([' ', '\t', '\r', '\n', '\x0b']);
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut start = 0;
    let mut column = 0;
    let mut needs_reparse = false;
    let mut cell = String::new();
    let mut cells = Vec::new();
    for (pipe, _) in line.match_indices('|') {
        let part = &line[start..pipe];
        start = pipe + 1;
        if let Some(part) = part.strip_suffix('\\') {
            needs_reparse |= even_backslash_run(&line[..pipe]);
            cell.push_str(part);
            cell.push('|');
        } else {
            if needs_reparse {
                cell.push_str(part);
                cells.push((column, cell.trim_matches([' ', '\t', '\x0b']).to_owned()));
            }
            cell.clear();
            needs_reparse = false;
            column += 1;
            if column == count {
                return cells;
            }
        }
    }
    if needs_reparse {
        cell.push_str(&line[start..]);
        cells.push((column, cell.trim_matches([' ', '\t', '\x0b']).to_owned()));
    }
    cells
}

fn even_backslash_run(before_pipe: &str) -> bool {
    let slashes = before_pipe.bytes().rev().take_while(|&byte| byte == b'\\').count();
    slashes > 0 && slashes % 2 == 0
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
    // Bare links follow League CommonMark; Comrak still handles angle links.
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.render.r#unsafe = true;
    options
}

struct RenderSettings<'a> {
    php: &'a MarkdownOptions<'a>,
    inline: bool,
}

fn render(node: Node<'_>, options: &Options<'_>, settings: &MarkdownOptions<'_>, inline: bool) -> String {
    let mut output = String::new();
    // The formatter writes to String and the node handlers only return write errors.
    let _ = format_document_with_formatter(
        node,
        options,
        &mut output,
        &Plugins::default(),
        format_node,
        RenderSettings { php: settings, inline },
    );
    output
}

fn format_node(
    context: &mut Context<'_, '_, RenderSettings<'_>>,
    node: Node<'_>,
    entering: bool,
) -> Result<ChildRendering, fmt::Error> {
    match node.data().value {
        NodeValue::Paragraph if context.user.inline => {
            if !entering {
                context.write_char('\n')?;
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
                    if node.data().sourcepos.start.line == 0 {
                        // Bare URLs go straight into League's Link node, without URL encoding.
                        context.escape(&link.url)?;
                    } else {
                        render_url(context, &link.url)?;
                    }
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
        HtmlInput::Escape => {
            // League CommonMark uses htmlspecialchars with ENT_NOQUOTES:
            // raw HTML is escaped for a text node, not an attribute value.
            let mut end = 0;
            for (index, character) in raw.match_indices(['&', '<', '>']) {
                context.write_str(&raw[end..index])?;
                context.write_str(match character {
                    "&" => "&amp;",
                    "<" => "&lt;",
                    _ => "&gt;",
                })?;
                end = index + 1;
            }
            context.write_str(&raw[end..])
        }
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
    fn only_valid_angle_autolinks_are_links() {
        let input = "É <https://foo.bar/baz bim>\n<http://foo.bar\n<https://foo.bar/baz> https://foo.bar/ok";
        let expected = "É &lt;https://foo.bar/baz bim&gt;\n&lt;http://foo.bar\n\
                        <a href=\"https://foo.bar/baz\">https://foo.bar/baz</a> \
                        <a href=\"https://foo.bar/ok\">https://foo.bar/ok</a>";
        assert_eq!(markdown(input), format!("<p>{expected}</p>\n"));
        assert_eq!(inline_markdown(input), format!("{expected}\n"));

        let input = "\u{feff}é\0 <http://foo.bar";
        assert_eq!(markdown(input), "<p>é\u{fffd} &lt;http://foo.bar</p>\n");
        assert_eq!(inline_markdown(input), "é\u{fffd} &lt;http://foo.bar\n");
    }

    #[test]
    fn rejected_bare_autolinks_keep_inline_syntax() {
        let cases = [
            ("<HTTPS://foo.bar bim>", "&lt;HTTPS://foo.bar bim&gt;"),
            ("<http://foo.bar/x&amp;y bim>", "&lt;http://foo.bar/x&amp;y bim&gt;"),
            ("<https://foo.bar/*em* x>", "&lt;https://foo.bar/<em>em</em> x&gt;"),
            ("*<https://foo.bar/* x>", "<em>&lt;https://foo.bar/</em> x&gt;"),
        ];
        for (input, expected) in cases {
            assert_eq!(markdown(input), format!("<p>{expected}</p>\n"));
            assert_eq!(inline_markdown(input), format!("{expected}\n"));
        }
    }

    #[test]
    fn rejected_bare_autolinks_do_not_leak_into_code_or_link_inner_urls() {
        let cases = [
            (
                "<http://foo.bar/` bim> <https://foo.bar x>`",
                "&lt;http://foo.bar/<code> bim&gt; &lt;https://foo.bar x&gt;</code>",
            ),
            (
                "<http://foo.bar/https://a.com x>",
                "&lt;http://foo.bar/https://a.com x&gt;",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(markdown(input), format!("<p>{expected}</p>\n"));
            assert_eq!(inline_markdown(input), format!("{expected}\n"));
        }
    }

    #[test]
    fn bare_autolinks_shield_inline_labels_without_nesting_anchors() {
        let input = "![(_A_@_.A](x) [ http://foo.bar/_a_ ](/) wWw.écho.example";
        let expected = "<img src=\"x\" alt=\"(_A_@_.A\" /> <a href=\"/\"> http://foo.bar/_a_ </a> \
                        <a href=\"wWw.écho.example\">wWw.écho.example</a>";
        assert_eq!(markdown(input), format!("<p>{expected}</p>\n"));
        assert_eq!(inline_markdown(input), format!("{expected}\n"));
    }

    #[test]
    fn earlier_urls_consume_link_and_image_syntax_in_queries() {
        for input in ["http://x/?[a](b)", "http://x/?![a](b)"] {
            let anchor = format!("<a href=\"{input}\">{input}</a>");
            assert_eq!(markdown(input), format!("<p>{anchor}</p>\n"));
            assert_eq!(inline_markdown(input), format!("{anchor}\n"));
        }
    }

    #[test]
    fn bare_emails_preserve_reference_labels() {
        for (reference, definition) in [("[r]", "r"), ("[]", "_a_@b.c"), ("", "_a_@b.c")] {
            for (image, expected) in [
                ("", "<a href=\"/\">_a_@b.c</a>"),
                ("!", "<img src=\"/\" alt=\"_a_@b.c\" />"),
            ] {
                let input = format!("{image}[_a_@b.c]{reference}\n\n[{definition}]: /");
                assert_eq!(markdown(&input), format!("<p>{expected}</p>\n"), "{input}");
                assert_eq!(inline_markdown(&input), format!("{expected}\n"), "{input}");
            }
        }
    }

    #[test]
    fn blockquote_continuations_start_after_container_markers() {
        let anchor = "<a href=\"http://x\">http://x</a>";
        assert_eq!(
            markdown("> x\n>http://x"),
            format!("<blockquote>\n<p>x\n{anchor}</p>\n</blockquote>\n")
        );
        assert_eq!(inline_markdown("> x\n>http://x"), "&gt; x\n&gt;http://x\n");
        for (markers, plain) in [(">>", "&gt;&gt;"), ("> >", "&gt; &gt;")] {
            let input = format!("{markers} x\n{markers}http://x");
            assert_eq!(
                markdown(&input),
                format!("<blockquote>\n<blockquote>\n<p>x\n{anchor}</p>\n</blockquote>\n</blockquote>\n")
            );
            assert_eq!(inline_markdown(&input), format!("{plain} x\n{plain}http://x\n"));
        }
    }

    #[test]
    fn email_autolinks_use_unicode_case_folding_and_php_cursor_length() {
        let anchor = "<a href=\"mailto:Kelvin@example.com\">Kelvin@example.com</a>";
        for (input, rest) in [("Kelvin@example.com", ""), ("Kelvin@example.com xyz", "yz")] {
            assert_eq!(markdown(input), format!("<p>{anchor}{rest}</p>\n"));
            assert_eq!(inline_markdown(input), format!("{anchor}{rest}\n"));
        }
    }

    #[test]
    fn unicode_email_cursor_counts_source_not_inline_block_shields() {
        assert_eq!(inline_markdown("K@b.c\n>q"), "<a href=\"mailto:K@b.c\">K@b.c</a>q\n");
    }

    #[test]
    fn indented_quote_syntax_stays_literal_in_continuations() {
        assert_eq!(markdown("x\n    >http://x"), "<p>x\n&gt;http://x</p>\n");
        assert_eq!(
            markdown("> x\n>     >http://x"),
            "<blockquote>\n<p>x\n&gt;http://x</p>\n</blockquote>\n"
        );
        assert_eq!(
            markdown("> x\n>    >http://x"),
            "<blockquote>\n<p>x</p>\n<blockquote>\n<p><a href=\"http://x\">http://x</a></p>\n</blockquote>\n</blockquote>\n"
        );
    }

    #[test]
    fn bare_url_paren_trimming_preserves_utf8() {
        let input = "http://x/aa))éx)";
        let expected = "<a href=\"http://x/aa))\">http://x/aa))</a>éx)";
        assert_eq!(markdown(input), format!("<p>{expected}</p>\n"));
        assert_eq!(inline_markdown(input), format!("{expected}\n"));
    }

    #[test]
    fn bare_autolinks_handle_long_delimiter_and_prefix_runs() {
        let invalid = "http:// www. @ ".repeat(4_096);
        let suffix = format!("www.example.org/{}x{}", "(".repeat(3_000), ")".repeat(4_000));
        let input = format!("{invalid}{} ({suffix}", "_".repeat(4_096));
        let expected_end = format!("x{}</a>{}\n", ")".repeat(3_000), ")".repeat(1_000));
        let html = inline_markdown(&input);
        assert!(html.ends_with(&expected_end));
        assert_eq!(html.matches("<a ").count(), 1);
    }

    #[test]
    fn tabs_survive_soft_and_hard_breaks_in_both_modes() {
        let input = "foo \t \r\nbar\t  \r\nbaz\\\r\nend";
        let expected = "foo \t\nbar\t<br />\nbaz<br />\nend";
        assert_eq!(markdown(input), format!("<p>{expected}</p>\n"));
        assert_eq!(inline_markdown(input), format!("{expected}\n"));

        let setext = "  Foo *bar\nbaz*\t\n====\n";
        assert_eq!(markdown(setext), "<h1>Foo <em>bar\nbaz</em></h1>\n");
        assert_eq!(inline_markdown(setext), "Foo <em>bar\nbaz</em>\t\n====\n");

        let options = MarkdownOptions::default().soft_break("<wbr>");
        assert_eq!(inline_markdown_with("foo\t\nbar", &options), "foo\t<wbr>bar\n");
    }

    #[test]
    fn escaped_table_pipes_preserve_header_and_body_cells() {
        let input = r"| a\\|b | tail |
| :---: | ---: |
| `a\\|b` | `a\|b` |
| c\\|";
        let expected = "<table>\n<thead>\n<tr>\n<th align=\"center\">a|b</th>\n\
                        <th align=\"right\">tail</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n\
                        <td align=\"center\"><code>a\\|b</code></td>\n\
                        <td align=\"right\"><code>a|b</code></td>\n</tr>\n<tr>\n\
                        <td align=\"center\">c|</td>\n<td align=\"right\"></td>\n\
                        </tr>\n</tbody>\n</table>";
        assert_eq!(markdown(input), format!("{expected}\n"));
        assert_eq!(inline_markdown(input), expected);
    }

    #[test]
    fn escaped_table_pipes_in_containers() {
        let cases = [
            r"> | a\\|b | tail |
> | --- | --- |
> | c\\|d | end |",
            r"- | a\\|b | tail |
  | --- | --- |
  | c\\|d | end |",
        ];
        for input in cases {
            let html = markdown(input);
            assert!(html.contains("<th>a|b</th>\n<th>tail</th>"), "{html}");
            assert!(html.contains("<td>c|d</td>\n<td>end</td>"), "{html}");
        }
    }

    #[test]
    fn escaped_table_pipes_do_not_change_non_table_blocks() {
        let input = "```\n| a\\\\|b | tail |\n| --- | --- |\n```\n\n\
                     <div>\na\\\\|b\n</div>\n\n    a\\\\|b\n\nOutside a\\\\|b";
        let expected = "<pre><code>| a\\\\|b | tail |\n| --- | --- |\n</code></pre>\n\
                        <div>\na\\\\|b\n</div>\n<pre><code>a\\\\|b\n</code></pre>\n\
                        <p>Outside a\\|b</p>\n";
        assert_eq!(markdown(input), expected);

        let table = r"| a\\|b | tail |
|---|---|";
        let combined = format!("{table}\n\n{input}");
        assert_eq!(markdown(&combined), format!("{}{expected}", markdown(table)));
    }

    #[test]
    fn rejected_delimiter_can_be_the_next_table_header() {
        let input = "| a\\\\|b |\n|---|---|\n|---|---|";
        let table = "<table>\n<thead>\n<tr>\n<th>---</th>\n<th>---</th>\n</tr>\n</thead>\n</table>";
        assert_eq!(markdown(input), format!("<p>| a\\|b |</p>\n{table}\n"));
        assert_eq!(inline_markdown(input), format!("| a\\|b |\n\n{table}"));
    }

    #[test]
    fn escaped_table_pipes_in_a_recovered_table_body() {
        let input = "| a\\\\|b |\n|---|---|\n|---|---|\n| c\\\\|d | end |";
        let table = "<table>\n<thead>\n<tr>\n<th>---</th>\n<th>---</th>\n</tr>\n</thead>\n\
                     <tbody>\n<tr>\n<td>c|d</td>\n<td>end</td>\n</tr>\n</tbody>\n</table>";
        assert_eq!(markdown(input), format!("<p>| a\\|b |</p>\n{table}\n"));
        assert_eq!(inline_markdown(input), format!("| a\\|b |\n\n{table}"));
    }

    #[test]
    fn code_span_crossing_a_rejected_delimiter_uses_original_source() {
        let input = "before `a\n| x\\\\|b |\n|---|---|\nend`";
        let inline = "before <code>a | x\\\\|b | |---|---| end</code>";
        assert_eq!(markdown(input), format!("<p>{inline}</p>\n"));
        assert_eq!(inline_markdown(input), format!("{inline}\n"));
    }

    #[test]
    fn flattened_alt_text_cannot_cancel_inline_shielding() {
        let image = "![&#57344;*0*&#57345; kept](x)";
        let rendered = "<img src=\"x\" alt=\"\u{e000}0\u{e001} kept\" />";
        assert_eq!(inline_markdown(image), format!("{rendered}\n"));

        let table = format!("| H | T |\n|---|---|\n| {image} a\\\\|b | tail |");
        assert!(inline_markdown(&table).contains(&format!("<td>{rendered} a|b</td>\n<td>tail</td>")));
    }

    #[test]
    fn nul_is_normalized_before_rebuilding_table_cells() {
        let input = "| H | T |\n|---|---|\n| \0x\\\\|b | tail |";
        for html in [markdown(input), inline_markdown(input)] {
            assert!(html.contains("<td>\u{fffd}x|b</td>\n<td>tail</td>"), "{html}");
        }
    }

    #[test]
    fn inline_marker_is_preserved_in_reparsed_table_cells() {
        let input = "# **Heading**\n\n| &#xE000;0&#xE001; a\\\\|b |\n| --- |";
        assert_eq!(
            inline_markdown(input),
            "# <strong>Heading</strong>\n\n<table>\n<thead>\n<tr>\n\
             <th>\u{e000}0\u{e001} a|b</th>\n</tr>\n</thead>\n</table>"
        );
    }

    #[test]
    fn inline_marker_avoids_mixed_literal_and_encoded_collisions() {
        let input = "# **Heading**\n&#xE000;&#48;&#XE001; \u{e000}1&#57345; kept";
        assert_eq!(
            inline_markdown(input),
            "# <strong>Heading</strong>\n\u{e000}0\u{e001} \u{e000}1\u{e001} kept\n"
        );
    }
}
