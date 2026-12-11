//! Port of `WP_Block_Parser`: splits post content into blocks.
//!
//! Blocks are delimited by HTML comments, `<!-- wp:name {"json":"attrs"} -->`
//! ... `<!-- /wp:name -->`, or the self-closing `<!-- wp:name /-->`. Content
//! outside of blocks becomes "freeform" blocks without a name.

use serde_json::{Map, Value};

/// One entry of [`Block::inner_content`]: literal HTML or the position of the
/// next entry of [`Block::inner_blocks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Html(String),
    InnerBlock,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Full name with namespace (`core/paragraph`); `None` for freeform HTML.
    pub name: Option<String>,
    pub attrs: Map<String, Value>,
    pub inner_blocks: Vec<Block>,
    /// The block's own HTML without inner blocks.
    pub inner_html: String,
    /// `inner_html` pieces interleaved with the inner block positions.
    pub inner_content: Vec<Content>,
}

impl Block {
    fn new(name: Option<String>, attrs: Map<String, Value>) -> Self {
        Self {
            name,
            attrs,
            inner_blocks: Vec::new(),
            inner_html: String::new(),
            inner_content: Vec::new(),
        }
    }

    fn freeform(html: &str) -> Self {
        Self {
            name: None,
            attrs: Map::new(),
            inner_blocks: Vec::new(),
            inner_html: html.to_owned(),
            inner_content: vec![Content::Html(html.to_owned())],
        }
    }

    /// Attribute helper: a string attribute.
    pub fn attr_str(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).and_then(Value::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Void,
    Opener,
    Closer,
}

struct Token {
    kind: TokenKind,
    name: String,
    attrs: Map<String, Value>,
    start: usize,
    len: usize,
}

struct Frame {
    block: Block,
    token_start: usize,
    token_len: usize,
    prev_offset: usize,
    leading_html_start: Option<usize>,
}

/// A block delimiter that opens a block or is one (`WP_Block_Parser::next_token()`).
pub struct Delimiter {
    pub attrs: Map<String, Value>,
    pub start: usize,
    pub len: usize,
}

/// The openers and void blocks of a document, in order.
pub fn block_delimiters(document: &str) -> Vec<Delimiter> {
    let mut delimiters = Vec::new();
    let mut from = 0;
    while let Some(token) = next_delimiter(document, from) {
        from = token.start + token.len;
        if !matches!(token.kind, TokenKind::Closer) {
            delimiters.push(Delimiter {
                attrs: token.attrs,
                start: token.start,
                len: token.len,
            });
        }
    }
    delimiters
}

/// Parses a document into top-level blocks.
pub fn parse_blocks(document: &str) -> Vec<Block> {
    let mut parser = Parser {
        doc: document,
        offset: 0,
        output: Vec::new(),
        stack: Vec::new(),
    };
    while parser.proceed() {}
    parser.output
}

struct Parser<'a> {
    doc: &'a str,
    offset: usize,
    output: Vec<Block>,
    stack: Vec<Frame>,
}

impl Parser<'_> {
    fn proceed(&mut self) -> bool {
        let token = self.next_token();
        let depth = self.stack.len();
        let (kind, start, len) = match &token {
            Some(t) => (Some(t.kind), t.start, t.len),
            None => (None, self.doc.len(), 0),
        };
        let leading_html_start = (start > self.offset).then_some(self.offset);

        match (kind, token) {
            (None, _) => {
                if depth == 0 {
                    self.add_freeform(None);
                    return false;
                }
                self.implicitly_close_and_add_all_open_blocks();
                false
            }
            (Some(TokenKind::Void), Some(t)) => {
                let block = Block::new(Some(t.name), t.attrs);
                if depth == 0 {
                    if let Some(lead) = leading_html_start {
                        self.output.push(Block::freeform(&self.doc[lead..start]));
                    }
                    self.output.push(block);
                } else {
                    self.add_inner_block(block, start, len, None);
                }
                self.offset = start + len;
                true
            }
            (Some(TokenKind::Opener), Some(t)) => {
                self.stack.push(Frame {
                    block: Block::new(Some(t.name), t.attrs),
                    token_start: start,
                    token_len: len,
                    prev_offset: start + len,
                    leading_html_start,
                });
                self.offset = start + len;
                true
            }
            (Some(TokenKind::Closer), Some(_)) => {
                if depth == 0 {
                    // A closer without an opener: the rest is freeform.
                    self.add_freeform(None);
                    return false;
                }
                if depth == 1 {
                    self.add_block_from_stack(Some(start));
                    self.offset = start + len;
                    return true;
                }
                let mut top = self.stack.pop().expect("depth > 1");
                let html = &self.doc[top.prev_offset..start];
                top.prev_offset = start + len;
                if !html.is_empty() {
                    top.block.inner_html.push_str(html);
                    top.block.inner_content.push(Content::Html(html.to_owned()));
                }
                self.add_inner_block(top.block, top.token_start, top.token_len, Some(start + len));
                self.offset = start + len;
                true
            }
            _ => {
                self.add_freeform(None);
                false
            }
        }
    }

    fn add_freeform(&mut self, length: Option<usize>) {
        let length = length.unwrap_or(self.doc.len() - self.offset);
        if length == 0 {
            return;
        }
        self.output.push(Block::freeform(
            &self.doc[self.offset..self.offset + length],
        ));
    }

    fn add_inner_block(
        &mut self,
        block: Block,
        token_start: usize,
        token_len: usize,
        last_offset: Option<usize>,
    ) {
        let parent = self.stack.last_mut().expect("inner block needs a parent");
        parent.block.inner_blocks.push(block);
        let html = &self.doc[parent.prev_offset..token_start];
        if !html.is_empty() {
            parent.block.inner_html.push_str(html);
            parent
                .block
                .inner_content
                .push(Content::Html(html.to_owned()));
        }
        parent.block.inner_content.push(Content::InnerBlock);
        parent.prev_offset = last_offset.unwrap_or(token_start + token_len);
    }

    fn add_block_from_stack(&mut self, end_offset: Option<usize>) {
        let mut top = self.stack.pop().expect("stack not empty");
        let html = match end_offset {
            Some(end) => &self.doc[top.prev_offset..end],
            None => &self.doc[top.prev_offset..],
        };
        if !html.is_empty() {
            top.block.inner_html.push_str(html);
            top.block.inner_content.push(Content::Html(html.to_owned()));
        }
        if let Some(lead) = top.leading_html_start {
            self.output
                .push(Block::freeform(&self.doc[lead..top.token_start]));
        }
        self.output.push(top.block);
    }

    /// `implicitly_close_and_add_all_open_blocks()` (7.2): blocks still open at the end of the document are closed,
    /// each with the HTML up to the opener of the block it contains.
    fn implicitly_close_and_add_all_open_blocks(&mut self) {
        let mut last_closed: Option<Block> = None;
        let mut last_opener_at = self.doc.len();
        let mut last_leading_html: Option<Option<usize>> = None;
        while let Some(mut top) = self.stack.pop() {
            if last_opener_at != top.prev_offset {
                let html = &self.doc[top.prev_offset..last_opener_at];
                top.block.inner_html.push_str(html);
                top.block.inner_content.push(Content::Html(html.to_owned()));
            }
            if let Some(closed) = last_closed.take() {
                top.block.inner_content.push(Content::InnerBlock);
                top.block.inner_blocks.push(closed);
            }
            last_opener_at = top.token_start;
            last_leading_html = Some(top.leading_html_start);
            last_closed = Some(top.block);
        }
        // `isset( $last_leading_html )`: the leading HTML start of the outermost block, if it had any.
        if let Some(Some(lead)) = last_leading_html
            && last_opener_at > lead
        {
            self.output
                .push(Block::freeform(&self.doc[lead..last_opener_at]));
        }
        if let Some(closed) = last_closed {
            self.output.push(closed);
        }
        self.offset = self.doc.len();
    }

    /// Finds the next block delimiter at or after `self.offset`.
    fn next_token(&self) -> Option<Token> {
        next_delimiter(self.doc, self.offset)
    }
}

/// `[ \t\f\r\n]`: since 7.1.4 the delimiter regexp no longer takes `\s`, which also matched a vertical tab.
fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

/// `json_decode( $json, true )` as far as numbers go: a literal integer is an `int` when it fits 64 bits and a `float`
/// otherwise, and `-0` is the integer 0 (serde reads it as the float -0.0).
fn php_json_decode(json: &str) -> serde_json::Result<Value> {
    fn fix(value: &mut Value) {
        match value {
            Value::Number(n) if n.is_u64() && n.as_i64().is_none() => {
                if let Some(f) = n.as_f64().and_then(serde_json::Number::from_f64) {
                    *n = f;
                }
            }
            Value::Array(list) => list.iter_mut().for_each(fix),
            Value::Object(map) => map.values_mut().for_each(fix),
            _ => {}
        }
    }
    // A literal `-0` (no fraction or exponent) outside strings becomes `0`.
    let bytes = json.as_bytes();
    let mut text = String::with_capacity(json.len());
    let (mut in_string, mut escaped, mut i) = (false, false, 0);
    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                in_string = false;
            }
        } else if c == b'"' {
            in_string = true;
        } else if c == b'-'
            && bytes.get(i + 1) == Some(&b'0')
            && !matches!(bytes.get(i + 2), Some(b'0'..=b'9' | b'.' | b'e' | b'E'))
        {
            i += 1;
            continue;
        }
        let end = i + json[i..].chars().next().map_or(1, char::len_utf8);
        text.push_str(&json[i..end]);
        i = end;
    }
    let mut value: Value = serde_json::from_str(&text)?;
    fix(&mut value);
    Ok(value)
}

/// `strspn( $text, " \t\f\r\n", $at )`.
fn spaces(bytes: &[u8], at: usize) -> usize {
    bytes
        .get(at..)
        .map_or(0, |rest| rest.iter().take_while(|b| is_space(**b)).count())
}

/// `strspn( $text, 'abcdefghijklmnopqrstuvwxyz0123456789-_', $at )`.
fn name_chars(bytes: &[u8], at: usize) -> usize {
    bytes.get(at..).map_or(0, |rest| {
        rest.iter()
            .take_while(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')
            })
            .count()
    })
}

/// `WP_Block_Processor::find_html_comment_end()`: the offset after the comment that opens at `start` (`<!--`),
/// ending in `-->` or `--!>`, or the end of the document.
fn find_html_comment_end(bytes: &[u8], start: usize) -> usize {
    let end = bytes.len();
    // Span-of-dashes comments such as `<!----->`.
    let dashes = bytes
        .get(start + 2..)
        .map_or(0, |rest| rest.iter().take_while(|b| **b == b'-').count());
    if start + 2 + dashes < end && bytes[start + 2 + dashes] == b'>' {
        return start + 2 + dashes + 1;
    }
    let mut now_at = start + 4;
    while now_at < end {
        let Some(rel) = bytes[now_at..].windows(2).position(|w| w == b"--") else {
            return end;
        };
        let dashes_at = now_at + rel;
        let mut closer_at = dashes_at
            + 2
            + bytes[dashes_at + 2..]
                .iter()
                .take_while(|b| **b == b'-')
                .count();
        if closer_at < end && bytes[closer_at] == b'!' {
            closer_at += 1;
        }
        if closer_at < end && bytes[closer_at] == b'>' {
            return closer_at + 1;
        }
        now_at = closer_at;
    }
    end
}

/// The next block delimiter at or after `from`, as `WP_Block_Processor::next_delimiter()` (7.2) finds it: a single
/// complete HTML comment `<!-- [/]wp:[namespace/]name [{json} ][/]-->`. `None` at the end of the document, also
/// where the input ends inside what could still become a delimiter.
fn next_delimiter(doc: &str, from: usize) -> Option<Token> {
    let text = doc.as_bytes();
    let end = text.len();
    let mut at = from;
    while at < end {
        let comment_at = at + doc[at..].find("<!--")?;
        let ws_at = comment_at + 4;
        if ws_at >= end {
            return None;
        }
        let ws_len = spaces(text, ws_at);
        let mut wp_at = ws_at + ws_len;
        if wp_at >= end {
            return None;
        }
        if ws_len == 0 {
            at = find_html_comment_end(text, comment_at);
            continue;
        }
        let has_closer = text[wp_at] == b'/';
        if has_closer {
            wp_at += 1;
        }
        if wp_at < end && !text[wp_at..].starts_with(b"wp:") {
            if (wp_at + 2 >= end && doc.ends_with("wp")) || (wp_at + 1 >= end && doc.ends_with('w'))
            {
                return None;
            }
            at = find_html_comment_end(text, comment_at);
            continue;
        }
        let namespace_at = wp_at + 3;
        if namespace_at >= end {
            return None;
        }
        if !text[namespace_at].is_ascii_lowercase() {
            at = find_html_comment_end(text, comment_at);
            continue;
        }
        let namespace_len = 1 + name_chars(text, namespace_at + 1);
        let separator_at = namespace_at + namespace_len;
        if separator_at >= end {
            return None;
        }
        let (name_at, name_len) = if text[separator_at] == b'/' {
            let name_at = separator_at + 1;
            if name_at >= end {
                return None;
            }
            if !text[name_at].is_ascii_lowercase() {
                at = find_html_comment_end(text, comment_at);
                continue;
            }
            (name_at, 1 + name_chars(text, name_at + 1))
        } else {
            (namespace_at, namespace_len)
        };
        if name_at + name_len >= end {
            return None;
        }
        let after_name_at = name_at + name_len;
        let after_name_len = spaces(text, after_name_at);
        let json_at = after_name_at + after_name_len;
        if json_at >= end {
            return None;
        }
        if after_name_len == 0 {
            at = find_html_comment_end(text, comment_at);
            continue;
        }
        let has_json = text[json_at] == b'{';
        // The delimiter must be a single complete HTML comment.
        let after_comment_end = find_html_comment_end(text, comment_at);
        if after_comment_end >= end && !doc.ends_with("-->") && !doc.ends_with("--!>") {
            return None;
        }
        // Only normative comment closers end block delimiters.
        if text[after_comment_end - 2] == b'!' {
            at = after_comment_end;
            continue;
        }
        let closing_at = after_comment_end - 3;
        let void_len = usize::from(text[closing_at - 1] == b'/');
        let mut json_len = 0;
        if !has_json {
            if after_name_at + after_name_len != closing_at - void_len {
                at = after_comment_end;
                continue;
            }
        } else {
            let mut after_json_ws = 0;
            let mut char_at = closing_at - void_len - 1;
            let mut valid = false;
            while char_at > json_at {
                match text[char_at] {
                    b' ' | b'\t' | 0x0c | b'\r' | b'\n' => after_json_ws += 1,
                    b'}' => {
                        json_len = char_at - json_at + 1;
                        valid = true;
                        break;
                    }
                    _ => break,
                }
                char_at -= 1;
            }
            if !valid || json_len == 0 || after_json_ws == 0 {
                at = after_comment_end;
                continue;
            }
        }
        // `allocate_and_return_parsed_attributes()`: closers have none, invalid JSON gives none.
        let mut attrs = Map::new();
        if !has_closer || void_len == 1 {
            if json_len > 0
                && let Ok(Value::Object(map)) =
                    php_json_decode(&String::from_utf8_lossy(&text[json_at..json_at + json_len]))
            {
                attrs = map;
            }
        }
        let name = &doc[namespace_at..name_at + name_len];
        let kind = if void_len == 1 {
            TokenKind::Void
        } else if has_closer {
            TokenKind::Closer
        } else {
            TokenKind::Opener
        };
        return Some(Token {
            kind,
            name: if name.contains('/') {
                name.to_owned()
            } else {
                format!("core/{name}")
            },
            attrs,
            start: comment_at,
            len: closing_at + 3 - comment_at,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(blocks: &[Block]) -> Vec<Option<&str>> {
        blocks.iter().map(|b| b.name.as_deref()).collect()
    }

    #[test]
    fn a_vertical_tab_is_not_delimiter_space() {
        assert_eq!(
            names(&parse_blocks(
                "<!--\x0bwp:paragraph -->x<!-- /wp:paragraph -->"
            )),
            vec![None]
        );
        assert_eq!(
            names(&parse_blocks(
                "<!--\x0cwp:paragraph\t-->x<!--\r\n/wp:paragraph -->"
            )),
            vec![Some("core/paragraph")]
        );
    }

    #[test]
    fn plain_html_is_one_freeform_block() {
        let blocks = parse_blocks("<p>hi</p>");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].name, None);
        assert_eq!(blocks[0].inner_html, "<p>hi</p>");
        assert_eq!(parse_blocks(""), Vec::new());
    }

    #[test]
    fn single_block_with_attrs() {
        let blocks =
            parse_blocks("<!-- wp:heading {\"level\":3} -->\n<h3>T</h3>\n<!-- /wp:heading -->");
        assert_eq!(blocks.len(), 1);
        let b = &blocks[0];
        assert_eq!(b.name.as_deref(), Some("core/heading"));
        assert_eq!(b.attrs["level"], 3);
        assert_eq!(b.inner_html, "\n<h3>T</h3>\n");
        assert_eq!(b.inner_content, [Content::Html("\n<h3>T</h3>\n".into())]);
    }

    #[test]
    fn namespaces_and_void_blocks() {
        let blocks = parse_blocks("<!-- wp:my-plugin/thing {\"a\":1} /--><!-- wp:separator /-->");
        assert_eq!(
            names(&blocks),
            [Some("my-plugin/thing"), Some("core/separator")]
        );
        assert!(blocks[0].inner_html.is_empty());
        assert!(blocks[1].inner_content.is_empty());
    }

    #[test]
    fn whitespace_between_blocks_is_freeform() {
        let blocks = parse_blocks("<!-- wp:a /-->\n\n<!-- wp:b /-->\n");
        assert_eq!(names(&blocks), [Some("core/a"), None, Some("core/b"), None]);
        assert_eq!(blocks[1].inner_html, "\n\n");
        assert_eq!(blocks[3].inner_html, "\n");
    }

    #[test]
    fn nested_blocks_keep_inner_content_layout() {
        let doc = "<!-- wp:group -->\n<div class=\"g\">\n<!-- wp:paragraph -->\n<p>a</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:paragraph -->\n<p>b</p>\n<!-- /wp:paragraph -->\n</div>\n<!-- /wp:group -->";
        let blocks = parse_blocks(doc);
        assert_eq!(blocks.len(), 1);
        let group = &blocks[0];
        assert_eq!(group.inner_blocks.len(), 2);
        assert_eq!(
            group.inner_content,
            [
                Content::Html("\n<div class=\"g\">\n".into()),
                Content::InnerBlock,
                Content::Html("\n\n".into()),
                Content::InnerBlock,
                Content::Html("\n</div>\n".into()),
            ]
        );
        assert_eq!(group.inner_html, "\n<div class=\"g\">\n\n\n\n</div>\n");
        assert_eq!(group.inner_blocks[1].inner_html, "\n<p>b</p>\n");
    }

    #[test]
    fn deeply_nested_and_siblings() {
        let doc =
            "<!-- wp:a --><!-- wp:b --><!-- wp:c /--><!-- /wp:b --><!-- wp:d /--><!-- /wp:a -->";
        let blocks = parse_blocks(doc);
        assert_eq!(blocks.len(), 1);
        let a = &blocks[0];
        assert_eq!(names(&a.inner_blocks), [Some("core/b"), Some("core/d")]);
        assert_eq!(names(&a.inner_blocks[0].inner_blocks), [Some("core/c")]);
        assert_eq!(a.inner_content, [Content::InnerBlock, Content::InnerBlock]);
    }

    #[test]
    fn leading_and_trailing_html_around_blocks() {
        let blocks = parse_blocks("before<!-- wp:a -->x<!-- /wp:a -->after");
        assert_eq!(names(&blocks), [None, Some("core/a"), None]);
        assert_eq!(blocks[0].inner_html, "before");
        assert_eq!(blocks[2].inner_html, "after");
    }

    #[test]
    fn unclosed_blocks_are_closed_at_the_end() {
        // Since 7.2 the open blocks are closed in place: `b` stays inside `a`.
        let blocks = parse_blocks("<!-- wp:a --><!-- wp:b -->text");
        assert_eq!(names(&blocks), [Some("core/a")]);
        assert_eq!(blocks[0].inner_blocks[0].inner_html, "text");
    }

    #[test]
    fn stray_closer_turns_the_rest_into_freeform() {
        let blocks = parse_blocks("<p>x</p><!-- /wp:paragraph -->");
        assert_eq!(names(&blocks), [None]);
        assert_eq!(blocks[0].inner_html, "<p>x</p><!-- /wp:paragraph -->");
    }

    #[test]
    fn attributes_may_contain_braces_and_comment_markers() {
        let doc = "<!-- wp:html {\"a\":\"}\\u002d\\u002d>\",\"b\":{\"c\":1}} -->x<!-- /wp:html -->";
        let blocks = parse_blocks(doc);
        assert_eq!(blocks[0].attrs["a"], "}-->");
        assert_eq!(blocks[0].attrs["b"]["c"], 1);
    }

    #[test]
    fn invalid_json_and_plain_comments_are_tolerated() {
        let blocks = parse_blocks("<!-- hello --><!-- wp:a {nope} -->x<!-- /wp:a -->");
        assert_eq!(names(&blocks), [None, Some("core/a")]);
        assert!(blocks[1].attrs.is_empty());
        assert_eq!(blocks[0].inner_html, "<!-- hello -->");
        // Not a delimiter: no whitespace after the name or after `<!--`.
        assert_eq!(parse_blocks("<!--wp:a --><!-- wp:a-->").len(), 1);
    }

    #[test]
    fn multibyte_content_is_kept_intact() {
        let blocks = parse_blocks("<!-- wp:paragraph -->\n<p>äöü “x”</p>\n<!-- /wp:paragraph -->");
        assert_eq!(blocks[0].inner_html, "\n<p>äöü “x”</p>\n");
    }
}
