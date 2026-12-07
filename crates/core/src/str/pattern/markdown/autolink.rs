//! League CommonMark 2.10.7 GFM bare autolinks. See NOTICE for upstream attribution.

use super::{Arena, Ast, Node, NodeValue, inline_marker};
use comrak::{
    arena_tree::NodeEdge,
    nodes::{LineColumn, NodeLink, Sourcepos},
};
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

// The PHP inline engine enumerates each parser's matches separately. In
// particular, an escaped email candidate is skipped as a whole, not retried
// at the next letter.
static PREFIX: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i:www\.|https?://|ftp://)").ok());
static EMAIL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9._+\-]+@[A-Za-z0-9_\-]+\.[A-Za-z0-9._\-]+").ok());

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
    marker: String,
    links: Vec<(&'a str, &'static str)>,
}

pub(super) fn shield<'a>(root: Node<'_>, input: &'a str) -> Option<Shielded<'a>> {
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
    let mut inlines = Vec::new();
    let mut protected = Vec::new();
    for node in root.descendants() {
        let ast = node.data();
        let Some(range) = source_range(input, &lines, ast.sourcepos) else {
            continue;
        };
        match ast.value {
            NodeValue::Paragraph | NodeValue::Heading(_) | NodeValue::TableCell => inlines.push(range),
            NodeValue::Link(_) | NodeValue::Image(_) => {
                let opening = if matches!(ast.value, NodeValue::Image(_)) {
                    "!["
                } else {
                    "["
                };
                // The inline parser can recognize bare links inside a label
                // before bracket processing flattens them. Leave reference
                // labels untouched because Comrak uses their source as a key.
                if input[range.clone()].starts_with(opening)
                    && let Some(last) = node.last_child()
                    && let Some(label) = source_range(input, &lines, last.data().sourcepos)
                    && (range.start + opening.len()..range.end).contains(&label.end)
                    && input[label.end..range.end].starts_with("](")
                {
                    protected.push(range.start..range.start + opening.len());
                    protected.push(label.end..range.end);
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
    let mut edits = Vec::new();
    let mut scanned = 0;
    for range in inlines {
        let mut start = range.start.max(scanned);
        while let Some(excluded) = protected.peek().filter(|excluded| excluded.start < range.end) {
            if excluded.start > start {
                find_links(input, start..excluded.start, range.start, &mut edits);
            }
            start = start.max(excluded.end);
            protected.next();
        }
        if start < range.end {
            find_links(input, start..range.end, range.start, &mut edits);
        }
        scanned = scanned.max(start).max(range.end);
    }
    if edits.is_empty() {
        return None;
    }

    let marker = format!("a{}a", inline_marker(input).trim_end());
    let mut source = String::with_capacity(input.len());
    let mut links = Vec::with_capacity(edits.len());
    let mut copied = 0;
    for (range, prefix) in edits {
        use std::fmt::Write as _;
        source.push_str(&input[copied..range.start]);
        let label = &input[range.clone()];
        if label.as_bytes()[0].is_ascii_punctuation() {
            source.push(';');
        }
        let _ = write!(source, "{marker}{}z", links.len());
        if ends_in_punctuation(label) {
            source.push(';');
        }
        links.push((label, prefix));
        copied = range.end;
    }
    source.push_str(&input[copied..]);
    Some(Shielded { source, marker, links })
}

fn source_range(input: &str, lines: &[usize], pos: Sourcepos) -> Option<Range<usize>> {
    let start_line = pos.start.line.checked_sub(1)?;
    let end_line = pos.end.line.checked_sub(1)?;
    let start = lines.get(start_line)?.checked_add(pos.start.column.checked_sub(1)?)?;
    let end = lines.get(end_line)?.checked_add(pos.end.column)?;
    (end <= lines.get(end_line + 1).copied().unwrap_or(input.len()) && input.get(start..end).is_some())
        .then_some(start..end)
}

fn find_links(input: &str, range: Range<usize>, inline_start: usize, edits: &mut Vec<(Range<usize>, &'static str)>) {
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
            consumed = hit.start() + len;
            edits.push((start..start + len, prefix));
        }
    }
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
