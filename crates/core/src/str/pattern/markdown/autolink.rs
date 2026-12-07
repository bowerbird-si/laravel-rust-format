//! League CommonMark 2.10.7 GFM bare autolinks. See NOTICE for upstream attribution.

use super::{Arena, Ast, Node, NodeValue, inline_marker};
use comrak::{
    ResolvedReference,
    arena_tree::NodeEdge,
    nodes::{LineColumn, NodeLink, Sourcepos},
};
use regex::Regex;
use std::{collections::HashMap, ops::Range, sync::LazyLock};

// The PHP inline engine enumerates each parser's matches separately. In
// particular, an escaped email candidate is skipped as a whole, not retried
// at the next letter.
static PREFIX: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i:www\.|https?://|ftp://)").ok());
// Unicode simple folding matches PHP /iu (for example K and K), with
// the same non-backtracking engine as the URL parser.
static EMAIL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)[A-Za-z0-9._+\-]+@[A-Za-z0-9_\-]+\.[A-Za-z0-9._\-]+").ok());

// League's URL grammar split into anchored stages. The order matters: a
// successful punycode branch, for example, wins over the generic hostname.
static AUTH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)\A(?:(?:[_.\pL\pN-]|%[0-9a-f]{2})+:)?(?:[_.\pL\pN-]|%[0-9a-f]{2})+@").ok());
static PUNY_LABELS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)\A(?:xn--[a-z0-9-]+\.)*").ok());
static PUNY_LAST: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)\Axn--[a-z0-9-]+\.?").ok());
static DOMAIN: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)\A(?:(?:[\pL\pN\pS\pM_-]+\.){1,127}[\pL\pN\pM]+|[a-z0-9_-]+)\.?").ok());
static SUFFIX: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\A(?::[0-9]+)?",
        r"(?:/(?:[\pL\pN/._~!$&'()*+,;=:@-]|%[0-9a-f]{2})*)?",
        r"(?:\?(?:[\pL\pN._~!$&'\[\]()*+,;=:@/?-]|%[0-9a-f]{2})*)?",
        r"(?:#(?:[\pL\pN._~!$&'()*+,;=:@/?-]|%[0-9a-f]{2})*)?"
    ))
    .ok()
});

pub(super) struct Shielded<'a> {
    pub(super) source: String,
    pub(super) references: HashMap<String, ResolvedReference>,
    marker: String,
    links: Vec<(&'a str, &'static str)>,
}

pub(super) fn shield<'a>(root: Node<'_>, input: &'a str, block_marker: Option<&str>) -> Option<Shielded<'a>> {
    if !input.contains('@') && !PREFIX.as_ref()?.is_match(input) {
        return None;
    }
    let mut lines = vec![0];
    for (index, newline) in input.match_indices(['\r', '\n']) {
        if newline == "\n" || input.as_bytes().get(index + 1) != Some(&b'\n') {
            lines.push(index + 1);
        }
    }

    // First parse discovers block boundaries and higher-priority inline
    // constructs. Reparse only when an accepted autolink needs shielding
    // from emphasis and entity parsing.
    let quote_ends: Vec<_> = lines
        .iter()
        .map(|&line| line + quote_prefix_len(&input[line..]))
        .collect();
    let mut inlines = Vec::new();
    let mut protected = Vec::new();
    let mut references = Vec::new();
    for node in root.descendants() {
        let ast = node.data();
        let Some(range) = source_range(input, &lines, ast.sourcepos) else {
            continue;
        };
        match ast.value {
            NodeValue::Paragraph | NodeValue::Heading(_) | NodeValue::TableCell => inlines.push(range),
            NodeValue::Link(ref link) | NodeValue::Image(ref link) => {
                let opening = if matches!(ast.value, NodeValue::Image(_)) {
                    "!["
                } else {
                    "["
                };
                // The inline parser can recognize bare links inside a label
                // before bracket processing flattens them. Shortcut and
                // collapsed references also use their visible label as a key.
                if input[range.clone()].starts_with(opening)
                    && let Some(last) = node.last_child()
                    && let Some(label) = source_range(input, &lines, last.data().sourcepos)
                    && (range.start + opening.len()..range.end).contains(&label.end)
                    && input[label.end..range.end].starts_with(']')
                {
                    protected.push(range.start..range.start + opening.len());
                    protected.push(label.end..range.end);
                    if matches!(&input[label.end..range.end], "]" | "][]") {
                        references.push((
                            range.start + opening.len()..label.end,
                            ResolvedReference::new(link.url.clone(), link.title.clone()),
                        ));
                    }
                } else {
                    protected.push(range);
                }
            }
            NodeValue::Code(_) | NodeValue::HtmlInline(_) => protected.push(range),
            _ => {}
        }
    }
    inlines.sort_unstable_by_key(|range| range.start);
    protected.sort_unstable_by_key(|range| range.start);
    let mut protected = protected.into_iter().peekable();
    let mut protected_end = 0;
    let mut edits = Vec::new();
    let mut scanned = 0;
    for range in inlines {
        let start = range.start.max(scanned);
        if start < range.end {
            find_links(
                input,
                start..range.end,
                range.start,
                &mut edits,
                block_marker,
                |start| {
                    while let Some(excluded) = protected.next_if(|excluded| excluded.start <= start) {
                        protected_end = protected_end.max(excluded.end);
                    }
                    (
                        start < protected_end,
                        after_quote_prefix(input, &lines, &quote_ends, range.start, start),
                    )
                },
            );
        }
        scanned = scanned.max(range.end);
    }
    if edits.is_empty() {
        return None;
    }

    let marker = format!("a{}a", inline_marker(input).trim_end());
    let mut source = String::with_capacity(input.len());
    let mut links = Vec::with_capacity(edits.len());
    let mut offsets = Vec::with_capacity(edits.len());
    let mut copied = 0;
    for (range, len, prefix) in edits {
        use std::fmt::Write as _;
        source.push_str(&input[copied..range.start]);
        let replacement_start = source.len();
        let label = &input[range.start..range.start + len];
        if label.as_bytes()[0].is_ascii_punctuation() {
            source.push(';');
        }
        let _ = write!(source, "{marker}{}z", links.len());
        if ends_in_punctuation(label) {
            source.push(';');
        }
        links.push((label, prefix));
        offsets.push((range.clone(), replacement_start..source.len()));
        copied = range.end;
    }
    source.push_str(&input[copied..]);
    let references = references
        .into_iter()
        .filter_map(|(label, reference)| {
            let first = offsets.partition_point(|(range, _)| range.end <= label.start);
            let end = offsets.partition_point(|(range, _)| range.start < label.end);
            let (original_first, replacement_first) = offsets.get(first)?;
            let (original_last, replacement_last) = offsets.get(end.checked_sub(1)?)?;
            if first >= end || original_first.start < label.start || original_last.end > label.end {
                return None;
            }
            let start = replacement_first.start - (original_first.start - label.start);
            let finish = replacement_last.end + (label.end - original_last.end);
            Some((source.get(start..finish)?.to_owned(), reference))
        })
        .collect();
    Some(Shielded {
        source,
        marker,
        links,
        references,
    })
}

fn source_range(input: &str, lines: &[usize], pos: Sourcepos) -> Option<Range<usize>> {
    let start_line = pos.start.line.checked_sub(1)?;
    let end_line = pos.end.line.checked_sub(1)?;
    let start = lines.get(start_line)?.checked_add(pos.start.column.checked_sub(1)?)?;
    let end = lines.get(end_line)?.checked_add(pos.end.column)?;
    (end <= lines.get(end_line + 1).copied().unwrap_or(input.len()) && input.get(start..end).is_some())
        .then_some(start..end)
}

fn find_links(
    input: &str,
    range: Range<usize>,
    inline_start: usize,
    edits: &mut Vec<(Range<usize>, usize, &'static str)>,
    block_marker: Option<&str>,
    mut boundary: impl FnMut(usize) -> (bool, bool),
) {
    let text = &input[range.clone()];
    let (Some(email), Some(prefix)) = (EMAIL.as_ref(), PREFIX.as_ref()) else {
        return;
    };
    let mut emails = email.find_iter(text).peekable();
    let mut urls = prefix.find_iter(text).peekable();
    let mut consumed = 0;
    while let Some((hit, email)) = match (emails.peek(), urls.peek()) {
        (Some(email), Some(url)) if url.start() < email.start() => urls.next().map(|hit| (hit, false)),
        (Some(_), _) => emails.next().map(|hit| (hit, true)),
        (None, _) => urls.next().map(|hit| (hit, false)),
    } {
        if hit.start() < consumed {
            continue;
        }
        let start = range.start + hit.start();
        // A construct that starts later cannot truncate an earlier URL.
        // Exclusions govern only where a candidate can start.
        let (is_protected, after_quote_prefix) = boundary(start);
        if is_protected {
            continue;
        }
        let rest = &text[hit.start()..];
        let before = &input[..start];
        let (len, prefix) = if email {
            let address = hit.as_str();
            if address.ends_with(['-', '_'])
                || (address.as_bytes()[0].is_ascii_punctuation()
                    && before.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1)
            {
                continue;
            }
            (address.strip_suffix('.').unwrap_or(address).len(), "mailto:")
        } else {
            if start != inline_start
                && !after_quote_prefix
                && !matches!(
                    before.as_bytes().last(),
                    None | Some(b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r' | b'*' | b'_' | b'~' | b'(')
                )
            {
                continue;
            }
            (
                url_len(rest, hit.len()),
                if rest.starts_with("www.") { "http://" } else { "" },
            )
        };
        if len != 0 {
            let label = &rest[..len];
            // PHP advances the character cursor by strlen(email), not by
            // the scalar count. Unicode caseless matches may consume more.
            let extra = if email && !label.is_ascii() {
                len - label.chars().count()
            } else {
                0
            };
            let skipped = email_cursor_skip(&rest[len..], extra, block_marker);
            consumed = hit.start() + len + skipped;
            edits.push((start..range.start + consumed, len, prefix));
        }
    }
}

fn email_cursor_skip(mut tail: &str, extra: usize, block_marker: Option<&str>) -> usize {
    let len = tail.len();
    let mut at_line_start = false;
    for _ in 0..extra {
        // Count only original characters. If PHP consumes the first
        // character of a shielded line, discard its now-unneeded marker as
        // a whole rather than advancing partway through it.
        if at_line_start && let Some(original) = block_marker.and_then(|marker| tail.strip_prefix(marker)) {
            tail = original;
        }
        let Some(ch) = tail.chars().next() else { break };
        tail = &tail[ch.len_utf8()..];
        at_line_start = ch == '\n';
    }
    len - tail.len()
}

fn quote_prefix_len(line: &str) -> usize {
    let mut bytes = line.bytes().enumerate().peekable();
    let mut column = 0;
    let mut indent = 0;
    let mut end = 0;
    while let Some((offset, byte)) = bytes.next() {
        match byte {
            b' ' | b'\t' => {
                let width = if byte == b' ' { 1 } else { 4 - column % 4 };
                column += width;
                indent += width;
                if indent > 3 {
                    break;
                }
            }
            b'>' => {
                end = offset + 1;
                column += 1;
                indent = 0;
                if let Some((_, b' ' | b'\t')) = bytes.peek() {
                    if let Some((_, b'\t')) = bytes.next() {
                        let width = 4 - column % 4;
                        column += width;
                        indent = width - 1;
                    } else {
                        column += 1;
                    }
                }
            }
            _ => break,
        }
    }
    end
}

fn after_quote_prefix(input: &str, lines: &[usize], quote_ends: &[usize], inline_start: usize, start: usize) -> bool {
    if input.as_bytes().get(start.wrapping_sub(1)) != Some(&b'>') {
        return false;
    }
    let line = lines.partition_point(|&offset| offset <= start) - 1;
    // On the first line the paragraph's source position already starts
    // after the container. Continue only on later quote-prefixed lines.
    lines[line] > inline_start && start <= quote_ends[line]
}

fn url_len(rest: &str, prefix_len: usize) -> usize {
    let authority = &rest[prefix_len..];
    // Only the explicit-scheme branch can have authentication. A later
    // scheme trigger cannot be within an auth run because '/' is forbidden,
    // so failed auth scans do not repeatedly walk the same long run.
    let auth = (!rest[..prefix_len].eq_ignore_ascii_case("www."))
        .then(|| AUTH.as_ref().and_then(|re| re.find(authority)))
        .flatten()
        .map_or(0, |hit| hit.end());
    let Some(end) = host_len(&authority[auth..])
        .map(|host| auth + host)
        .or_else(|| host_len(authority))
    else {
        return 0;
    };
    let suffix = SUFFIX
        .as_ref()
        .and_then(|re| re.find(&authority[end..]))
        .map_or(0, |hit| hit.end());
    let url = &rest[..prefix_len + end + suffix];
    let mut url = url.trim_end_matches(['?', '!', '.', ',', ':', '*', '_', '~']);
    if let Some((base, tail)) = url.rsplit_once('&')
        && !base.is_empty()
        && tail
            .strip_suffix(';')
            .is_some_and(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        url = base;
    }
    if url.ends_with(')') {
        let extra = url
            .bytes()
            .fold(0isize, |n, b| n + isize::from(b == b')') - isize::from(b == b'('));
        if extra > 0 {
            let end = url.len().saturating_sub(extra as usize);
            // League truncates bytes. Never cut a Unicode scalar in Rust.
            url = &url[..url.floor_char_boundary(end)];
        }
    }
    url.len()
}

fn host_len(host: &str) -> Option<usize> {
    if let Some(ip) = host.strip_prefix('[') {
        let len = ip
            .bytes()
            .take_while(|b| b.is_ascii_hexdigit() || matches!(b, b':' | b'.'))
            .count();
        return (ip.as_bytes().get(len) == Some(&b']') && ip[..len].parse::<std::net::Ipv6Addr>().is_ok())
            .then_some(len + 2);
    }
    // The PHP punycode repetition is possessive. If it gets to a
    // non-punycode final label, start over with the generic domain grammar.
    if host.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("xn--")) {
        let end = PUNY_LABELS.as_ref()?.find(host).map_or(0, |hit| hit.end());
        if let Some(last) = PUNY_LAST.as_ref()?.find(&host[end..]) {
            return Some(end + last.end());
        }
    }
    // A dotted IPv4 address also matches the generic domain grammar.
    DOMAIN.as_ref()?.find(host).map(|hit| hit.end())
}

fn ends_in_punctuation(label: &str) -> bool {
    label.as_bytes().last().is_some_and(u8::is_ascii_punctuation)
}

pub(super) fn restore<'a>(arena: &'a Arena<'a>, root: Node<'a>, data: &Shielded<'_>) -> bool {
    let mut link_depth = 0usize;
    let mut marked = Vec::new();
    for edge in root.traverse() {
        match edge {
            NodeEdge::Start(node) => match &node.data().value {
                NodeValue::Link(_) => link_depth += 1,
                NodeValue::Text(text) if text.contains(&data.marker) => marked.push((node, link_depth != 0)),
                _ => {}
            },
            NodeEdge::End(node) if matches!(node.data().value, NodeValue::Link(_)) => link_depth -= 1,
            NodeEdge::End(_) => {}
        }
    }
    let mut restored = 0;
    for (node, in_link) in marked {
        let ast = node.data();
        let NodeValue::Text(text) = &ast.value else { continue };
        let mut rest = text.as_ref();
        let text_node =
            |text: &str| arena.alloc(Ast::new(NodeValue::Text(text.to_owned().into()), ast.sourcepos.start).into());
        while let Some((before, token)) = rest.split_once(&data.marker) {
            let Some((index, after)) = token.split_once('z') else {
                break;
            };
            let Some(&(label, prefix)) = index.parse::<usize>().ok().and_then(|i| data.links.get(i)) else {
                break;
            };
            restored += 1;
            let before = if label.as_bytes()[0].is_ascii_punctuation() {
                before.strip_suffix(';').unwrap_or(before)
            } else {
                before
            };
            if !before.is_empty() {
                node.insert_before(text_node(before));
            }
            if in_link {
                node.insert_before(text_node(label));
            } else {
                // Source line zero identifies a synthetic bare link to the HTML formatter.
                let synthetic = LineColumn { line: 0, column: 0 };
                let link = arena.alloc(
                    Ast::new(
                        NodeValue::Link(Box::new(NodeLink::new(format!("{prefix}{label}"), ""))),
                        synthetic,
                    )
                    .into(),
                );
                link.append(text_node(label));
                node.insert_before(link);
            }
            rest = if ends_in_punctuation(label) {
                after.strip_prefix(';').unwrap_or(after)
            } else {
                after
            };
        }
        if !rest.is_empty() {
            node.insert_before(text_node(rest));
        }
        node.detach();
    }
    restored == data.links.len()
}
