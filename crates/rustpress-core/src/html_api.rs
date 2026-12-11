//! The parts of the HTML API of WordPress that `wp_kses()` stands on since 7.2: `WP_HTML_Decoder`, the tokenizer of
//! `WP_HTML_Tag_Processor` (`next_token()`, attributes, modifiable text, foreign content) and the delimiter scanner of
//! `WP_Block_Processor`. Everything works on bytes, as PHP strings do; offsets only ever fall on ASCII characters, so
//! the slices stay valid UTF-8.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::html_entities::NAMED;

// ---------------------------------------------------------------------------------------------- WP_HTML_Decoder

/// Where a character reference is read: text (`'data'`) or an attribute value (`'attribute'`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Context {
    Data,
    Attribute,
}

fn named_references() -> &'static HashMap<&'static [u8], &'static str> {
    static MAP: OnceLock<HashMap<&'static [u8], &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        NAMED
            .iter()
            .map(|(name, text)| (name.as_bytes(), *text))
            .collect()
    })
}

/// The longest name of the table at `at` (`WP_Token_Map::read_token()`), with its length.
fn read_named(text: &[u8], at: usize) -> Option<(&'static str, usize)> {
    let names = named_references();
    let max = (text.len() - at).min(32);
    (2..=max)
        .rev()
        .find_map(|len| names.get(&text[at..at + len]).map(|t| (*t, len)))
}

/// `strspn( $text, $set, $at )`.
pub(crate) fn strspn(text: &[u8], at: usize, set: &[u8]) -> usize {
    text.get(at..).map_or(0, |rest| {
        rest.iter().take_while(|b| set.contains(b)).count()
    })
}

/// `strcspn( $text, $set, $at )`.
pub(crate) fn strcspn(text: &[u8], at: usize, set: &[u8]) -> usize {
    text.get(at..).map_or(0, |rest| {
        rest.iter().take_while(|b| !set.contains(b)).count()
    })
}

/// `strpos( $text, $needle, $at )`.
pub(crate) fn strpos(text: &[u8], needle: &[u8], at: usize) -> Option<usize> {
    if at > text.len() {
        return None;
    }
    text[at..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + at)
}

/// `WP_HTML_Decoder::code_point_to_utf8_bytes()`: `mb_chr()`, or U+FFFD where it fails.
fn code_point_to_utf8(code_point: u32) -> String {
    char::from_u32(code_point).map_or_else(|| "\u{fffd}".to_owned(), String::from)
}

/// `WP_HTML_Decoder::read_character_reference()`: the text of the character reference at `at`, with the number of
/// bytes it takes.
pub fn read_character_reference(
    context: Context,
    text: &[u8],
    at: usize,
) -> Option<(String, usize)> {
    let length = text.len();
    if at + 1 >= length || text[at] != b'&' {
        return None;
    }
    if text[at + 1] == b'#' {
        if at + 2 >= length {
            return None;
        }
        let mut digits_at = at + 2;
        let (base, max_digits, digit_set): (u32, usize, &[u8]) =
            if text[digits_at] == b'x' || text[digits_at] == b'X' {
                digits_at += 1;
                (16, 6, b"0123456789abcdefABCDEF")
            } else {
                (10, 7, b"0123456789")
            };
        let zero_count = strspn(text, digits_at, b"0");
        let digit_count = strspn(text, digits_at + zero_count, digit_set);
        let after_digits = digits_at + zero_count + digit_count;
        let has_semicolon = after_digits < length && text[after_digits] == b';';
        let end_of_span = if has_semicolon {
            after_digits + 1
        } else {
            after_digits
        };
        if digit_count == 0 && zero_count == 0 {
            return None;
        }
        if digit_count == 0 || digit_count > max_digits {
            return Some(("\u{fffd}".to_owned(), end_of_span - at));
        }
        let digits =
            std::str::from_utf8(&text[digits_at + zero_count..after_digits]).unwrap_or("0");
        let mut code_point = u32::from_str_radix(digits, base).unwrap_or(0x110000);
        if (0x80..=0x9f).contains(&code_point) {
            const WINDOWS_1252: [u32; 32] = [
                0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030,
                0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D,
                0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E,
                0x0178,
            ];
            code_point = WINDOWS_1252[(code_point - 0x80) as usize];
        }
        return Some((code_point_to_utf8(code_point), end_of_span - at));
    }
    let name_at = at + 1;
    if name_at + 2 > length {
        return None;
    }
    let (replacement, name_length) = read_named(text, name_at)?;
    let after_name = name_at + name_length;
    if context != Context::Attribute || text[after_name - 1] == b';' || after_name >= length {
        return Some((replacement.to_owned(), after_name - at));
    }
    let follower = text[after_name];
    if follower == b'=' || follower.is_ascii_alphanumeric() {
        return None;
    }
    Some((replacement.to_owned(), after_name - at))
}

/// `WP_HTML_Decoder::decode()`.
pub fn decode(context: Context, text: &[u8]) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(text.len());
    let end = text.len();
    let (mut at, mut was_at) = (0, 0);
    while at < end {
        let Some(next) = strpos(text, b"&", at) else {
            break;
        };
        if let Some((reference, length)) = read_character_reference(context, text, next) {
            decoded.extend_from_slice(&text[was_at..next]);
            decoded.extend_from_slice(reference.as_bytes());
            at = next + length;
            was_at = at;
            continue;
        }
        at = next + 1;
    }
    if was_at == 0 {
        return text.to_vec();
    }
    decoded.extend_from_slice(&text[was_at..]);
    decoded
}

/// `WP_HTML_Decoder::decode_attribute()`.
pub fn decode_attribute(text: &str) -> String {
    bytes_to_string(decode(Context::Attribute, text.as_bytes()))
}

/// The bytes as a string; they come from a string cut at ASCII bytes, so this never loses anything.
pub(crate) fn bytes_to_string(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// `str_replace( "\x00", $with, $text )`.
fn replace_nul(text: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        if b == 0 {
            out.extend_from_slice(with);
        } else {
            out.push(b);
        }
    }
    out
}

/// `str_replace( "\r\n", "\n", ... )` and then `str_replace( "\r", "\n", ... )`.
pub(crate) fn normalize_newlines(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] == b'\r' {
            out.push(b'\n');
            if text.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
        } else {
            out.push(text[i]);
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------------------------- WP_HTML_Tag_Processor

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Ready,
    Complete,
    IncompleteInput,
    MatchedTag,
    TextNode,
    CdataNode,
    Comment,
    Doctype,
    PresumptuousTag,
    FunkyComment,
    ProcessingInstruction,
}

/// `WP_HTML_Tag_Processor::COMMENT_AS_*`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommentType {
    AbruptlyClosed,
    CdataLookalike,
    HtmlComment,
    PiNodeLookalike,
    InvalidHtml,
}

/// The kind of token (`get_token_type()`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TokenType {
    Tag,
    Text,
    CdataSection,
    Comment,
    Doctype,
    PresumptuousTag,
    FunkyComment,
    ProcessingInstruction,
}

/// The parsing namespace (`get_namespace()`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Namespace {
    Html,
    Svg,
    Math,
}

/// `WP_HTML_Attribute_Token`.
#[derive(Clone, Debug)]
struct AttributeToken {
    value_starts_at: usize,
    value_length: usize,
    start: usize,
    length: usize,
    is_true: bool,
}

/// An attribute value as `get_attribute()` returns it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AttrValue {
    /// The attribute has no value (`true`).
    True,
    /// The decoded value.
    Str(String),
}

/// A byte span of the document (`WP_HTML_Span`).
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub start: usize,
    pub length: usize,
}

/// The tokenizer of `WP_HTML_Tag_Processor`, without updates.
pub struct TagProcessor {
    html: Vec<u8>,
    namespace: Namespace,
    /// `$inserts_special_atomic_elements` as `true` or `false` (the `NOFRAMES` case of a FRAMESET is not needed).
    pub inserts_special_atomic_elements: bool,
    state: State,
    bytes_already_parsed: usize,
    token_starts_at: Option<usize>,
    token_length: usize,
    tag_name_starts_at: Option<usize>,
    tag_name_length: usize,
    text_starts_at: usize,
    text_length: usize,
    is_closing_tag: bool,
    has_self_closing_flag: bool,
    attributes: Vec<(String, AttributeToken)>,
    comment_type: Option<CommentType>,
}

/// `$special_atomic_elements` of the tokenizer.
fn is_rawtext_like(name: &str) -> bool {
    matches!(
        name,
        "SCRIPT" | "TEXTAREA" | "TITLE" | "IFRAME" | "NOEMBED" | "NOFRAMES" | "STYLE" | "XMP"
    )
}

const WHITESPACE: &[u8] = b" \t\x0c\r\n";
const ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

impl TagProcessor {
    pub fn new(html: &[u8]) -> Self {
        Self {
            html: html.to_vec(),
            namespace: Namespace::Html,
            inserts_special_atomic_elements: true,
            state: State::Ready,
            bytes_already_parsed: 0,
            token_starts_at: None,
            token_length: 0,
            tag_name_starts_at: None,
            tag_name_length: 0,
            text_starts_at: 0,
            text_length: 0,
            is_closing_tag: false,
            has_self_closing_flag: false,
            attributes: Vec::new(),
            comment_type: None,
        }
    }

    pub fn html(&self) -> &[u8] {
        &self.html
    }

    /// `change_parsing_namespace()`.
    pub fn change_parsing_namespace(&mut self, namespace: Namespace) {
        self.namespace = namespace;
    }

    /// `get_namespace()`.
    pub fn get_namespace(&self) -> Namespace {
        self.namespace
    }

    /// `after_tag()`: forgets the last token.
    fn after_tag(&mut self) {
        self.token_starts_at = None;
        self.token_length = 0;
        self.has_self_closing_flag = false;
        self.tag_name_starts_at = None;
        self.tag_name_length = 0;
        self.text_starts_at = 0;
        self.text_length = 0;
        self.is_closing_tag = false;
        self.attributes.clear();
        self.comment_type = None;
    }

    /// `next_token()` (`base_class_next_token()`).
    pub fn next_token(&mut self) -> bool {
        let was_at = self.bytes_already_parsed;
        self.after_tag();
        if matches!(self.state, State::Complete | State::IncompleteInput) {
            return false;
        }
        self.state = State::Ready;
        let doc_length = self.html.len();
        if self.bytes_already_parsed >= doc_length {
            self.state = State::Complete;
            return false;
        }
        if !self.parse_next_tag() {
            if self.state == State::IncompleteInput {
                self.bytes_already_parsed = was_at;
            }
            return false;
        }
        if self.state != State::MatchedTag {
            return true;
        }
        while self.parse_next_attribute() {}
        if self.state == State::IncompleteInput || self.bytes_already_parsed >= doc_length {
            self.state = State::IncompleteInput;
            self.bytes_already_parsed = was_at;
            return false;
        }
        let Some(tag_ends_at) = strpos(&self.html, b">", self.bytes_already_parsed) else {
            self.state = State::IncompleteInput;
            self.bytes_already_parsed = was_at;
            return false;
        };
        self.state = State::MatchedTag;
        self.bytes_already_parsed = tag_ends_at + 1;
        self.token_length = self.bytes_already_parsed - self.token_starts_at.unwrap_or(0);

        let name_at = self.tag_name_starts_at.unwrap_or(0);
        if self.is_closing_tag
            || self.namespace != Namespace::Html
            || strspn(&self.html[name_at..name_at + 1], 0, b"iIlLnNpPsStTxX") != 1
        {
            return true;
        }
        let tag_name = self.get_tag().unwrap_or_default();
        if tag_name == "LISTING" || tag_name == "PRE" {
            return true;
        }
        if !self.inserts_special_atomic_elements {
            return true;
        }
        if !is_rawtext_like(&tag_name) {
            return true;
        }
        let tag_name_starts_at = self.tag_name_starts_at;
        let tag_name_length = self.tag_name_length;
        let tag_ends_at = self.token_starts_at.unwrap_or(0) + self.token_length;
        let has_self_closing_flag = self.has_self_closing_flag;
        let attributes = std::mem::take(&mut self.attributes);

        let found_closer = match tag_name.as_str() {
            "SCRIPT" => self.skip_script_data(),
            other => self.skip_rcdata(other.as_bytes()),
        };
        if !found_closer {
            self.state = State::IncompleteInput;
            self.bytes_already_parsed = was_at;
            return false;
        }
        self.token_starts_at = Some(was_at);
        self.token_length = self.bytes_already_parsed - was_at;
        self.text_starts_at = tag_ends_at;
        self.text_length = self.tag_name_starts_at.unwrap_or(0) - self.text_starts_at;
        self.tag_name_starts_at = tag_name_starts_at;
        self.tag_name_length = tag_name_length;
        self.has_self_closing_flag = has_self_closing_flag;
        self.attributes = attributes;
        true
    }

    /// `skip_rcdata()` (and `skip_rawtext()`).
    fn skip_rcdata(&mut self, tag_name: &[u8]) -> bool {
        let doc_length = self.html.len();
        let tag_length = tag_name.len();
        let mut at = self.bytes_already_parsed;
        'outer: while at < doc_length {
            let Some(found) = strpos(&self.html, b"</", at) else {
                self.tag_name_starts_at = None;
                return false;
            };
            at = found;
            self.tag_name_starts_at = Some(at);
            if at + 2 + tag_length >= doc_length {
                return false;
            }
            at += 2;
            for (i, &tag_char) in tag_name.iter().enumerate() {
                let html_char = self.html[at + i];
                if html_char != tag_char && html_char.to_ascii_uppercase() != tag_char {
                    at += i;
                    continue 'outer;
                }
            }
            at += tag_length;
            self.bytes_already_parsed = at;
            if at >= doc_length {
                return false;
            }
            let c = self.html[at];
            if !matches!(c, b' ' | b'\t' | 0x0c | b'\r' | b'\n' | b'/' | b'>') {
                continue;
            }
            while self.parse_next_attribute() {}
            at = self.bytes_already_parsed;
            if at >= doc_length {
                return false;
            }
            if self.html[at] == b'>' {
                self.bytes_already_parsed = at + 1;
                return true;
            }
            if at + 1 >= doc_length {
                return false;
            }
            if self.html[at] == b'/' && self.html[at + 1] == b'>' {
                self.bytes_already_parsed = at + 2;
                return true;
            }
        }
        false
    }

    /// `skip_script_data()`.
    fn skip_script_data(&mut self) -> bool {
        #[derive(PartialEq)]
        enum Escape {
            Unescaped,
            Escaped,
            DoubleEscaped,
        }
        let mut state = Escape::Unescaped;
        let doc_length = self.html.len();
        let mut at = self.bytes_already_parsed;
        while at < doc_length {
            at += strcspn(&self.html, at, b"-<");
            if at + 8 >= doc_length {
                return false;
            }
            let html = &self.html;
            if html[at] == b'-' && html[at + 1] == b'-' && html[at + 2] == b'>' {
                at += 3;
                state = Escape::Unescaped;
                continue;
            }
            let c = html[at];
            at += 1;
            if c != b'<' {
                continue;
            }
            if state == Escape::Unescaped
                && html[at] == b'!'
                && html[at + 1] == b'-'
                && html[at + 2] == b'-'
            {
                at += 3;
                at += strspn(html, at, b"-");
                if at < doc_length && html[at] == b'>' {
                    at += 1;
                    continue;
                }
                state = Escape::Escaped;
                continue;
            }
            let mut closer_potentially_starts_at = 0;
            let is_closing = if html[at] == b'/' {
                closer_potentially_starts_at = at - 1;
                at += 1;
                true
            } else {
                false
            };
            if !html[at..at + 6].eq_ignore_ascii_case(b"script") {
                continue;
            }
            at += 6;
            let c = html[at];
            if !matches!(c, b'>' | b' ' | b'\n' | b'/' | b'\t' | 0x0c | b'\r') {
                continue;
            }
            if state == Escape::Escaped && !is_closing {
                state = Escape::DoubleEscaped;
                continue;
            }
            if state == Escape::DoubleEscaped && is_closing {
                state = Escape::Escaped;
                continue;
            }
            if is_closing {
                self.bytes_already_parsed = at;
                self.tag_name_starts_at = Some(closer_potentially_starts_at);
                if self.bytes_already_parsed >= doc_length {
                    return false;
                }
                while self.parse_next_attribute() {}
                if self.bytes_already_parsed >= doc_length {
                    return false;
                }
                if self.html[self.bytes_already_parsed] == b'>' {
                    self.bytes_already_parsed += 1;
                    return true;
                }
            }
            at += 1;
        }
        false
    }

    /// `parse_next_tag()`.
    fn parse_next_tag(&mut self) -> bool {
        let doc_length = self.html.len();
        let was_at = self.bytes_already_parsed;
        let mut at = was_at;
        while at < doc_length {
            let Some(found) = strpos(&self.html, b"<", at) else {
                break;
            };
            at = found;
            if at > was_at {
                let next_ok = self
                    .html
                    .get(at + 1)
                    .is_some_and(|b| b"!/?".contains(b) || b.is_ascii_alphabetic());
                if !next_ok {
                    at += 1;
                    continue;
                }
                self.state = State::TextNode;
                self.token_starts_at = Some(was_at);
                self.token_length = at - was_at;
                self.text_starts_at = was_at;
                self.text_length = self.token_length;
                self.bytes_already_parsed = at;
                return true;
            }
            self.token_starts_at = Some(at);
            if at + 1 < doc_length && self.html[at + 1] == b'/' {
                self.is_closing_tag = true;
                at += 1;
            } else {
                self.is_closing_tag = false;
            }
            let prefix = strspn(&self.html, at + 1, ALPHA);
            if prefix > 0 {
                at += 1;
                self.state = State::MatchedTag;
                self.tag_name_starts_at = Some(at);
                self.tag_name_length = prefix + strcspn(&self.html, at + prefix, b" \t\x0c\r\n/>");
                self.bytes_already_parsed = at + self.tag_name_length;
                return true;
            }
            if at + 1 >= doc_length {
                self.state = State::IncompleteInput;
                return false;
            }
            let html = &self.html;
            let token_starts_at = self.token_starts_at.unwrap_or(0);
            if !self.is_closing_tag && html[at + 1] == b'!' {
                if html.get(at + 2..at + 4) == Some(b"--") {
                    let mut closer_at = at + 4;
                    if doc_length <= closer_at {
                        self.state = State::IncompleteInput;
                        return false;
                    }
                    let span_of_dashes = strspn(html, closer_at, b"-");
                    if doc_length <= span_of_dashes + closer_at {
                        self.state = State::IncompleteInput;
                        return false;
                    }
                    if html[closer_at + span_of_dashes] == b'>' {
                        self.state = State::Comment;
                        self.comment_type = Some(CommentType::AbruptlyClosed);
                        self.token_length = closer_at + span_of_dashes + 1 - token_starts_at;
                        if span_of_dashes >= 2 {
                            self.comment_type = Some(CommentType::HtmlComment);
                            self.text_starts_at = token_starts_at + 4;
                            self.text_length = span_of_dashes - 2;
                        }
                        self.bytes_already_parsed = closer_at + span_of_dashes + 1;
                        return true;
                    }
                    closer_at -= 1;
                    loop {
                        closer_at += 1;
                        if closer_at >= doc_length {
                            break;
                        }
                        let Some(found) = strpos(html, b"--", closer_at) else {
                            self.state = State::IncompleteInput;
                            return false;
                        };
                        closer_at = found;
                        if closer_at + 2 < doc_length && html[closer_at + 2] == b'>' {
                            self.state = State::Comment;
                            self.comment_type = Some(CommentType::HtmlComment);
                            self.token_length = closer_at + 3 - token_starts_at;
                            self.text_starts_at = token_starts_at + 4;
                            self.text_length = closer_at - self.text_starts_at;
                            self.bytes_already_parsed = closer_at + 3;
                            return true;
                        }
                        if closer_at + 3 < doc_length
                            && html[closer_at + 2] == b'!'
                            && html[closer_at + 3] == b'>'
                        {
                            self.state = State::Comment;
                            self.comment_type = Some(CommentType::HtmlComment);
                            self.token_length = closer_at + 4 - token_starts_at;
                            self.text_starts_at = token_starts_at + 4;
                            self.text_length = closer_at - self.text_starts_at;
                            self.bytes_already_parsed = closer_at + 4;
                            return true;
                        }
                    }
                }
                if doc_length > at + 8 && html[at + 2..at + 9].eq_ignore_ascii_case(b"DOCTYPE") {
                    let Some(closer_at) = strpos(html, b">", at + 9) else {
                        self.state = State::IncompleteInput;
                        return false;
                    };
                    self.state = State::Doctype;
                    self.token_length = closer_at + 1 - token_starts_at;
                    self.text_starts_at = token_starts_at + 9;
                    self.text_length = closer_at - self.text_starts_at;
                    self.bytes_already_parsed = closer_at + 1;
                    return true;
                }
                if self.namespace != Namespace::Html
                    && html.len() > at + 8
                    && &html[at + 2..at + 9] == b"[CDATA["
                {
                    let Some(closer_at) = strpos(html, b"]]>", at + 9) else {
                        self.state = State::IncompleteInput;
                        return false;
                    };
                    self.state = State::CdataNode;
                    self.text_starts_at = at + 9;
                    self.text_length = closer_at - self.text_starts_at;
                    self.token_length = closer_at + 3 - token_starts_at;
                    self.bytes_already_parsed = closer_at + 3;
                    return true;
                }
                let Some(closer_at) = strpos(html, b">", at + 1) else {
                    self.state = State::IncompleteInput;
                    return false;
                };
                self.state = State::Comment;
                self.comment_type = Some(CommentType::InvalidHtml);
                self.token_length = closer_at + 1 - token_starts_at;
                self.text_starts_at = token_starts_at + 2;
                self.text_length = closer_at - self.text_starts_at;
                self.bytes_already_parsed = closer_at + 1;
                if self.token_length >= 10
                    && &html[token_starts_at + 2..token_starts_at + 9] == b"[CDATA["
                    && html[closer_at - 1] == b']'
                    && html[closer_at - 2] == b']'
                {
                    self.comment_type = Some(CommentType::CdataLookalike);
                    self.text_starts_at += 7;
                    self.text_length -= 9;
                }
                return true;
            }
            if html[at + 1] == b'>' {
                if !self.is_closing_tag {
                    at += 1;
                    continue;
                }
                self.state = State::PresumptuousTag;
                self.token_length = at + 2 - token_starts_at;
                self.bytes_already_parsed = at + 2;
                return true;
            }
            if !self.is_closing_tag && html[at + 1] == b'?' {
                let Some(closer_at) = strpos(html, b">", at + 2) else {
                    self.state = State::IncompleteInput;
                    return false;
                };
                let target_at = at + 2;
                let mut target_length = 0;
                let first = html[target_at];
                if first.is_ascii_alphabetic() || first == b'_' {
                    target_length = 1 + strspn(
                        html,
                        target_at + 1,
                        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-",
                    );
                }
                let target = &html[target_at..target_at + target_length];
                let is_valid_pi = target_length != 0
                    && b" \t\x0c\r\n?>".contains(&html[target_at + target_length])
                    && !(target_length == 3 && target.eq_ignore_ascii_case(b"xml"))
                    && !(target_length == 14 && target.eq_ignore_ascii_case(b"xml-stylesheet"));
                if is_valid_pi {
                    let data_at = target_at
                        + target_length
                        + strspn(html, target_at + target_length, WHITESPACE);
                    let mut data_length = closer_at.saturating_sub(data_at);
                    if data_length > 0 && html[closer_at - 1] == b'?' {
                        data_length -= 1;
                    }
                    self.state = State::ProcessingInstruction;
                    self.tag_name_starts_at = Some(target_at);
                    self.tag_name_length = target_length;
                    self.token_length = closer_at + 1 - token_starts_at;
                    self.text_starts_at = data_at;
                    self.text_length = data_length;
                    self.bytes_already_parsed = closer_at + 1;
                    return true;
                }
                self.state = State::Comment;
                self.comment_type = Some(CommentType::InvalidHtml);
                self.token_length = closer_at + 1 - token_starts_at;
                self.text_starts_at = token_starts_at + 2;
                self.text_length = closer_at - self.text_starts_at;
                self.bytes_already_parsed = closer_at + 1;
                if self.token_length >= 5 && html[closer_at - 1] == b'?' {
                    let comment_text =
                        &html[token_starts_at + 2..token_starts_at + self.token_length - 2];
                    let mut pi_target_length = strspn(
                        comment_text,
                        0,
                        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ:_",
                    );
                    if pi_target_length > 0 {
                        pi_target_length += strspn(
                            comment_text,
                            pi_target_length,
                            b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789:_-.",
                        );
                        self.comment_type = Some(CommentType::PiNodeLookalike);
                        self.tag_name_starts_at = Some(token_starts_at + 2);
                        self.tag_name_length = pi_target_length;
                        self.text_starts_at += pi_target_length;
                        self.text_length = self.text_length.wrapping_sub(pi_target_length + 1);
                    }
                }
                return true;
            }
            if self.is_closing_tag {
                if at + 3 > doc_length {
                    self.state = State::IncompleteInput;
                    return false;
                }
                let Some(closer_at) = strpos(html, b">", at + 2) else {
                    self.state = State::IncompleteInput;
                    return false;
                };
                self.state = State::FunkyComment;
                self.token_length = closer_at + 1 - token_starts_at;
                self.text_starts_at = token_starts_at + 2;
                self.text_length = closer_at - self.text_starts_at;
                self.bytes_already_parsed = closer_at + 1;
                return true;
            }
            at += 1;
        }
        self.state = State::TextNode;
        self.token_starts_at = Some(was_at);
        self.token_length = doc_length - was_at;
        self.text_starts_at = was_at;
        self.text_length = self.token_length;
        self.bytes_already_parsed = doc_length;
        true
    }

    /// `parse_next_attribute()`.
    fn parse_next_attribute(&mut self) -> bool {
        let doc_length = self.html.len();
        let skipped = strspn(&self.html, self.bytes_already_parsed, b" \t\x0c\r\n/");
        self.bytes_already_parsed += skipped;
        if self.bytes_already_parsed >= doc_length {
            self.state = State::IncompleteInput;
            return false;
        }
        let at = self.bytes_already_parsed;
        if self.html[at] == b'>' {
            if skipped > 0 && self.html[at - 1] == b'/' {
                self.has_self_closing_flag = true;
            }
            return false;
        }
        let name_length = if self.html[at] == b'=' {
            1 + strcspn(&self.html, at + 1, b"=/> \t\x0c\r\n")
        } else {
            strcspn(&self.html, at, b"=/> \t\x0c\r\n")
        };
        if name_length == 0 || at + name_length >= doc_length {
            return false;
        }
        let attribute_start = at;
        self.bytes_already_parsed += name_length;
        self.skip_whitespace();
        if self.bytes_already_parsed >= doc_length {
            self.state = State::IncompleteInput;
            return false;
        }
        let has_value = self.html[self.bytes_already_parsed] == b'=';
        let (value_start, value_length, attribute_end);
        if has_value {
            self.bytes_already_parsed += 1;
            self.skip_whitespace();
            if self.bytes_already_parsed >= doc_length {
                self.state = State::IncompleteInput;
                return false;
            }
            match self.html[self.bytes_already_parsed] {
                quote @ (b'\'' | b'"') => {
                    value_start = self.bytes_already_parsed + 1;
                    let end_quote_at =
                        strpos(&self.html, &[quote], value_start).unwrap_or(doc_length);
                    value_length = end_quote_at - value_start;
                    attribute_end = end_quote_at + 1;
                    self.bytes_already_parsed = attribute_end;
                }
                _ => {
                    value_start = self.bytes_already_parsed;
                    value_length = strcspn(&self.html, value_start, b"> \t\x0c\r\n");
                    attribute_end = value_start + value_length;
                    self.bytes_already_parsed = attribute_end;
                }
            }
        } else {
            value_start = self.bytes_already_parsed;
            value_length = 0;
            attribute_end = attribute_start + name_length;
        }
        if attribute_end >= doc_length {
            self.state = State::IncompleteInput;
            return false;
        }
        if self.is_closing_tag {
            return true;
        }
        let raw_name = &self.html[attribute_start..attribute_start + name_length];
        let comparable =
            bytes_to_string(replace_nul(raw_name, "\u{fffd}".as_bytes())).to_ascii_lowercase();
        if !self.attributes.iter().any(|(name, _)| *name == comparable) {
            self.attributes.push((
                comparable,
                AttributeToken {
                    value_starts_at: value_start,
                    value_length,
                    start: attribute_start,
                    length: attribute_end - attribute_start,
                    is_true: !has_value,
                },
            ));
        }
        true
    }

    fn skip_whitespace(&mut self) {
        self.bytes_already_parsed += strspn(&self.html, self.bytes_already_parsed, WHITESPACE);
    }

    /// The span of the current token (what `set_bookmark()` records).
    pub fn get_span(&self) -> Option<Span> {
        if matches!(self.state, State::Complete | State::IncompleteInput) {
            return None;
        }
        Some(Span {
            start: self.token_starts_at?,
            length: self.token_length,
        })
    }

    /// `get_tag()`.
    pub fn get_tag(&self) -> Option<String> {
        let at = self.tag_name_starts_at?;
        let name = bytes_to_string(replace_nul(
            &self.html[at..at + self.tag_name_length],
            "\u{fffd}".as_bytes(),
        ));
        match self.state {
            State::MatchedTag => Some(name.to_ascii_uppercase()),
            State::ProcessingInstruction => Some(name),
            State::Comment if self.comment_type == Some(CommentType::PiNodeLookalike) => Some(name),
            _ => None,
        }
    }

    /// `has_self_closing_flag()`.
    pub fn has_self_closing_flag(&self) -> bool {
        self.state == State::MatchedTag && self.has_self_closing_flag
    }

    /// `is_tag_closer()`: `</br>` is not one.
    pub fn is_tag_closer(&self) -> bool {
        self.state == State::MatchedTag
            && self.is_closing_tag
            && self.get_tag().as_deref() != Some("BR")
    }

    /// Whether the tag was written as a closer (`$is_closing_tag`), `</br>` included.
    pub fn is_closing_tag(&self) -> bool {
        self.state == State::MatchedTag && self.is_closing_tag
    }

    /// `get_token_type()`.
    pub fn get_token_type(&self) -> Option<TokenType> {
        Some(match self.state {
            State::MatchedTag => TokenType::Tag,
            State::TextNode => TokenType::Text,
            State::CdataNode => TokenType::CdataSection,
            State::Comment => TokenType::Comment,
            State::Doctype => TokenType::Doctype,
            State::PresumptuousTag => TokenType::PresumptuousTag,
            State::FunkyComment => TokenType::FunkyComment,
            State::ProcessingInstruction => TokenType::ProcessingInstruction,
            State::Ready | State::Complete | State::IncompleteInput => return None,
        })
    }

    /// `get_token_name()`: the tag name in upper case, or `#text`, `#comment`, ...
    pub fn get_token_name(&self) -> Option<String> {
        match self.state {
            State::MatchedTag => self.get_tag(),
            State::TextNode => Some("#text".to_owned()),
            State::CdataNode => Some("#cdata-section".to_owned()),
            State::Comment => Some("#comment".to_owned()),
            State::Doctype => Some("html".to_owned()),
            State::PresumptuousTag => Some("#presumptuous-tag".to_owned()),
            State::FunkyComment => Some("#funky-comment".to_owned()),
            State::ProcessingInstruction => Some("#processing-instruction".to_owned()),
            _ => None,
        }
    }

    /// `get_comment_type()`.
    pub fn get_comment_type(&self) -> Option<CommentType> {
        if self.state != State::Comment {
            return None;
        }
        self.comment_type
    }

    fn attribute(&self, comparable: &str) -> Option<&AttributeToken> {
        self.attributes
            .iter()
            .find(|(name, _)| name == comparable)
            .map(|(_, token)| token)
    }

    /// `get_attribute()`.
    pub fn get_attribute(&self, name: &str) -> Option<AttrValue> {
        if self.state != State::MatchedTag {
            return None;
        }
        let attribute = self.attribute(&name.to_ascii_lowercase())?;
        if attribute.is_true {
            return Some(AttrValue::True);
        }
        let raw = &self.html
            [attribute.value_starts_at..attribute.value_starts_at + attribute.value_length];
        let raw = replace_nul(&normalize_newlines(raw), "\u{fffd}".as_bytes());
        Some(AttrValue::Str(bytes_to_string(decode(
            Context::Attribute,
            &raw,
        ))))
    }

    /// The span of a whole attribute (what `set_attribute()` would replace).
    pub fn attribute_span(&self, name: &str) -> Option<Span> {
        if self.state != State::MatchedTag || self.is_closing_tag {
            return None;
        }
        self.attribute(name).map(|a| Span {
            start: a.start,
            length: a.length,
        })
    }

    /// `get_attribute_names_with_prefix( '' )`: the lower-case names in the order written; `None` on a closer.
    pub fn get_attribute_names(&self) -> Option<Vec<String>> {
        if self.state != State::MatchedTag || self.is_closing_tag {
            return None;
        }
        Some(
            self.attributes
                .iter()
                .map(|(name, _)| name.clone())
                .collect(),
        )
    }

    /// The span of the modifiable text (what `set_modifiable_text()` would replace).
    pub fn text_span(&self) -> Span {
        Span {
            start: self.text_starts_at,
            length: self.text_length,
        }
    }

    /// `get_modifiable_text()` (no updates are ever enqueued here).
    pub fn get_modifiable_text(&self) -> Vec<u8> {
        if self.text_length == 0 {
            return Vec::new();
        }
        let text = normalize_newlines(
            &self.html[self.text_starts_at..self.text_starts_at + self.text_length],
        );
        let fffd = "\u{fffd}".as_bytes();
        if matches!(
            self.state,
            State::CdataNode
                | State::Comment
                | State::Doctype
                | State::FunkyComment
                | State::ProcessingInstruction
        ) {
            return replace_nul(&text, fffd);
        }
        let tag_name = self.get_token_name().unwrap_or_default();
        if matches!(
            tag_name.as_str(),
            "SCRIPT" | "IFRAME" | "NOEMBED" | "NOFRAMES" | "STYLE" | "XMP"
        ) {
            return replace_nul(&text, fffd);
        }
        let mut decoded = decode(Context::Data, &text);
        // `$skip_newline_at` only concerns text nodes, which this port never asks for.
        if decoded.first() == Some(&b'\n') && tag_name == "TEXTAREA" {
            decoded.remove(0);
        }
        if tag_name == "#text" && self.namespace == Namespace::Html {
            decoded.retain(|b| *b != 0);
            decoded
        } else {
            replace_nul(&decoded, fffd)
        }
    }
}

/// `WP_HTML_Processor::is_void()`.
pub fn is_void(tag_name: &str) -> bool {
    matches!(
        tag_name.to_ascii_uppercase().as_str(),
        "AREA"
            | "BASE"
            | "BASEFONT"
            | "BGSOUND"
            | "BR"
            | "COL"
            | "EMBED"
            | "FRAME"
            | "HR"
            | "IMG"
            | "INPUT"
            | "KEYGEN"
            | "LINK"
            | "META"
            | "PARAM"
            | "SOURCE"
            | "TRACK"
            | "WBR"
    )
}

/// `wp_has_noncharacters()`.
pub fn has_noncharacters(text: &str) -> bool {
    text.chars().any(|c| {
        let c = c as u32;
        (0xFDD0..=0xFDEF).contains(&c) || (c & 0xFFFE) == 0xFFFE
    })
}

// ---------------------------------------------------------------------------------------------- WP_Block_Processor

/// The kind of a block delimiter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DelimiterType {
    Opener,
    Closer,
    Void,
}

/// A block comment delimiter as `WP_Block_Processor::next_token()` finds it.
#[derive(Clone, Copy, Debug)]
pub struct Delimiter {
    pub at: usize,
    pub namespace_at: usize,
    pub name_at: usize,
    pub name_length: usize,
    pub json_at: usize,
    pub json_length: usize,
    pub kind: DelimiterType,
}

impl Delimiter {
    /// `get_block_type()`: `core/` is added where the name has no namespace.
    pub fn block_type(&self, text: &[u8]) -> String {
        let name =
            bytes_to_string(text[self.namespace_at..self.name_at + self.name_length].to_vec());
        if name.contains('/') {
            name
        } else {
            format!("core/{name}")
        }
    }
}

/// `WP_Block_Processor::find_html_comment_end()`.
fn find_html_comment_end(text: &[u8], comment_starting_at: usize, search_end: usize) -> usize {
    let span_of_dashes = strspn(text, comment_starting_at + 2, b"-");
    if comment_starting_at + 2 + span_of_dashes < search_end
        && text[comment_starting_at + 2 + span_of_dashes] == b'>'
    {
        return comment_starting_at + 2 + span_of_dashes + 1;
    }
    let mut now_at = comment_starting_at + 4;
    while now_at < search_end {
        let Some(dashes_at) = strpos(text, b"--", now_at) else {
            return search_end;
        };
        let mut closer_must_be_at = dashes_at + 2 + strspn(text, dashes_at + 2, b"-");
        if closer_must_be_at < search_end && text[closer_must_be_at] == b'!' {
            closer_must_be_at += 1;
        }
        if closer_must_be_at < search_end && text[closer_must_be_at] == b'>' {
            return closer_must_be_at + 1;
        }
        now_at = closer_must_be_at;
    }
    search_end
}

/// The first block delimiter of `text` as the scan of `WP_Block_Processor::next_token()` finds it; `None` when it
/// reaches the end, or input that might still become a delimiter, first.
pub fn first_block_delimiter(text: &[u8]) -> Option<Delimiter> {
    let end = text.len();
    let mut at = 0;
    while at < end {
        let comment_opening_at = strpos(text, b"<!--", at)?;
        let opening_whitespace_at = comment_opening_at + 4;
        if opening_whitespace_at >= end {
            return None;
        }
        let opening_whitespace_length = strspn(text, opening_whitespace_at, WHITESPACE);
        let mut wp_prefix_at = opening_whitespace_at + opening_whitespace_length;
        if wp_prefix_at >= end {
            return None;
        }
        if opening_whitespace_length == 0 {
            at = find_html_comment_end(text, comment_opening_at, end);
            continue;
        }
        let mut has_closer = false;
        if text[wp_prefix_at] == b'/' {
            has_closer = true;
            wp_prefix_at += 1;
        }
        if wp_prefix_at < end && text.get(wp_prefix_at..wp_prefix_at + 3) != Some(b"wp:") {
            if (wp_prefix_at + 2 >= end && text.ends_with(b"wp"))
                || (wp_prefix_at + 1 >= end && text.ends_with(b"w"))
            {
                return None;
            }
            at = find_html_comment_end(text, comment_opening_at, end);
            continue;
        }
        let namespace_at = wp_prefix_at + 3;
        if namespace_at >= end {
            return None;
        }
        if !text[namespace_at].is_ascii_lowercase() {
            at = find_html_comment_end(text, comment_opening_at, end);
            continue;
        }
        const NAME: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-_";
        let namespace_length = 1 + strspn(text, namespace_at + 1, NAME);
        let separator_at = namespace_at + namespace_length;
        if separator_at >= end {
            return None;
        }
        let (name_at, name_length);
        if text[separator_at] == b'/' {
            name_at = separator_at + 1;
            if name_at >= end {
                return None;
            }
            if !text[name_at].is_ascii_lowercase() {
                at = find_html_comment_end(text, comment_opening_at, end);
                continue;
            }
            name_length = 1 + strspn(text, name_at + 1, NAME);
        } else {
            name_at = namespace_at;
            name_length = namespace_length;
        }
        if name_at + name_length >= end {
            return None;
        }
        let after_name_whitespace_at = name_at + name_length;
        let after_name_whitespace_length = strspn(text, after_name_whitespace_at, WHITESPACE);
        let json_at = after_name_whitespace_at + after_name_whitespace_length;
        if json_at >= end {
            return None;
        }
        if after_name_whitespace_length == 0 {
            at = find_html_comment_end(text, comment_opening_at, end);
            continue;
        }
        let has_json = text[json_at] == b'{';
        let mut json_length = 0;
        let after_comment_end = find_html_comment_end(text, comment_opening_at, end);
        if after_comment_end >= end && !text.ends_with(b"-->") && !text.ends_with(b"--!>") {
            return None;
        }
        if text[after_comment_end - 2] == b'!' {
            at = after_comment_end;
            continue;
        }
        let comment_closing_at = after_comment_end - 3;
        let has_void_flag = text[comment_closing_at - 1] == b'/';
        let void_flag_length = usize::from(has_void_flag);
        let kind = if has_void_flag {
            DelimiterType::Void
        } else if has_closer {
            DelimiterType::Closer
        } else {
            DelimiterType::Opener
        };
        let found = |json_length| Delimiter {
            at: comment_opening_at,
            namespace_at,
            name_at,
            name_length,
            json_at,
            json_length,
            kind,
        };
        if !has_json {
            if after_name_whitespace_at + after_name_whitespace_length
                == comment_closing_at - void_flag_length
            {
                return Some(found(0));
            }
            at = after_comment_end;
            continue;
        }
        let mut after_json_whitespace_length = 0;
        let mut char_at = comment_closing_at - void_flag_length - 1;
        let mut rejected = false;
        while char_at > json_at {
            match text[char_at] {
                b' ' | b'\t' | 0x0c | b'\r' | b'\n' => {
                    after_json_whitespace_length += 1;
                    char_at -= 1;
                }
                b'}' => {
                    json_length = char_at - json_at + 1;
                    break;
                }
                _ => {
                    rejected = true;
                    break;
                }
            }
        }
        if rejected || json_length == 0 || after_json_whitespace_length == 0 {
            at = after_comment_end;
            continue;
        }
        return Some(found(json_length));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(html: &str) -> Vec<(Option<TokenType>, Option<String>)> {
        let mut p = TagProcessor::new(html.as_bytes());
        let mut out = Vec::new();
        while p.next_token() {
            out.push((p.get_token_type(), p.get_token_name()));
        }
        out
    }

    #[test]
    fn tokenizes_like_the_tag_processor() {
        let t = tokens("a<b>c</b><!-- x --><script>if(a<b)</script>");
        let names: Vec<String> = t.into_iter().filter_map(|(_, n)| n).collect();
        assert_eq!(names, ["#text", "B", "#text", "B", "#comment", "SCRIPT"]);
        // An unfinished tag ends the document.
        assert_eq!(tokens("x <a href=\"y").len(), 1);
    }

    #[test]
    fn decodes_character_references() {
        assert_eq!(
            decode_attribute("a&amp;b&ampc&#x41;&#0;"),
            "a&b&ampcA\u{fffd}"
        );
        assert_eq!(
            bytes_to_string(decode(Context::Data, b"&ampc &notin; &notit;")),
            "&c \u{2209} \u{ac}it;"
        );
    }

    #[test]
    fn finds_block_delimiters() {
        let d = first_block_delimiter(b"<!-- wp:core/image {\"id\":5} /-->").expect("delimiter");
        assert_eq!(d.kind, DelimiterType::Void);
        assert_eq!(
            d.block_type(b"<!-- wp:core/image {\"id\":5} /-->"),
            "core/image"
        );
        assert!(first_block_delimiter(b"<!--wp:image-->").is_none());
        assert!(first_block_delimiter(b"x <!-- /wp:image --> y").is_some());
    }
}
