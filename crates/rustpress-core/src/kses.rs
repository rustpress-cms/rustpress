//! `wp_kses()` for the tags WordPress lets the comments of visitors and the descriptions of users have
//! (`$allowedtags`): every tag and attribute that is not listed goes, entities are normalized, the addresses of links
//! keep only allowed protocols. The parts of WordPress this follows: `wp_kses_split2()`, `wp_kses_attr()`,
//! `wp_kses_hair()` (attributes are read as an HTML tokenizer reads them), `wp_kses_bad_protocol()` and
//! `wp_kses_normalize_entities()`.

use std::collections::HashMap;
use std::sync::OnceLock;

use fancy_regex::Regex as FancyRegex;
use regex::Regex;

use crate::html_api::{
    AttrValue, CommentType, Context, DelimiterType, Namespace, TagProcessor, TokenType,
    bytes_to_string, normalize_newlines, read_character_reference,
};
use crate::html_entities::ALLOWED;
use crate::kses_json::{Key, Php};

/// `wp_allowed_protocols()`.
pub const PROTOCOLS: [&str; 22] = [
    "http", "https", "ftp", "ftps", "mailto", "news", "irc", "irc6", "ircs", "gopher", "nntp",
    "feed", "telnet", "mms", "rtsp", "sms", "svn", "tel", "fax", "xmpp", "webcal", "urn",
];

/// `wp_kses_uri_attributes()`.
pub const URI_ATTRIBUTES: [&str; 17] = [
    "action",
    "archive",
    "background",
    "cite",
    "classid",
    "codebase",
    "data",
    "formaction",
    "href",
    "icon",
    "longdesc",
    "manifest",
    "poster",
    "profile",
    "src",
    "usemap",
    "xmlns",
];

/// The elements that are allowed and the attributes each one keeps.
pub struct Allowed {
    tags: HashMap<&'static str, Vec<&'static str>>,
    /// The rules of `wp_kses_allowed_html( 'post' )`: `data-*`, `style` through `safecss_filter_attr()`, a valueless
    /// `download`, `object` only for PDF files.
    post: bool,
}

impl Allowed {
    /// A list of elements with the attributes each keeps (a plugin's own `wp_kses()` rules).
    pub fn tags(tags: &[(&'static str, &[&'static str])]) -> Self {
        Self {
            tags: tags
                .iter()
                .map(|(name, attrs)| (*name, attrs.to_vec()))
                .collect(),
            post: false,
        }
    }

    /// `array()`: no tag at all.
    pub fn none() -> Self {
        Self {
            tags: HashMap::new(),
            post: false,
        }
    }

    /// `wp_kses_allowed_html( 'post' )`: what post content may contain (`wp_kses_post()`).
    pub fn post() -> Self {
        Self {
            tags: crate::kses_post_table::ALLOWED_POST
                .iter()
                .map(|(name, attrs)| (*name, attrs.to_vec()))
                .collect(),
            post: true,
        }
    }

    /// `array_merge( $allowed, $tags )`: the elements of `tags` are added, or replace the ones of the same name.
    pub fn merged(mut self, tags: &[(&'static str, &[&'static str])]) -> Self {
        for (name, attrs) in tags {
            self.tags.insert(name, attrs.to_vec());
        }
        self
    }

    /// Every element also keeps `attrs` (put before its own, as `array_merge( $global, $elm )` does).
    pub fn with_global(mut self, attrs: &[&'static str]) -> Self {
        for permitted in self.tags.values_mut() {
            for attr in attrs {
                if !permitted.contains(attr) {
                    permitted.push(attr);
                }
            }
        }
        self
    }

    /// Whether `name` (lower case) is an attribute the element keeps.
    fn permits(&self, element: &str, name: &str) -> bool {
        let Some(permitted) = self.attributes(element) else {
            return false;
        };
        if permitted.contains(&name) {
            return true;
        }
        static DATA: OnceLock<Regex> = OnceLock::new();
        permitted.contains(&"data-*") && re(&DATA, r"^data-[a-z0-9_-]+$").is_match(name)
    }

    /// `$allowedtags`: what a comment of a visitor may contain.
    pub fn data() -> Self {
        let tags: [(&str, &[&str]); 15] = [
            ("a", &["href", "title"]),
            ("abbr", &["title"]),
            ("acronym", &["title"]),
            ("b", &[]),
            ("blockquote", &["cite"]),
            ("cite", &[]),
            ("code", &[]),
            ("del", &["datetime"]),
            ("em", &[]),
            ("i", &[]),
            ("q", &["cite"]),
            ("s", &[]),
            ("strike", &[]),
            ("strong", &[]),
            ("span", &["class"]),
        ];
        Self {
            tags: tags
                .into_iter()
                .map(|(name, attrs)| (name, attrs.to_vec()))
                .collect(),
            post: false,
        }
    }

    /// The comments of `pre_comment_content` also allow `span` with a `class` (note mentions); other users of
    /// `$allowedtags` do not.
    pub fn data_without_span() -> Self {
        let mut allowed = Self::data();
        allowed.tags.remove("span");
        allowed
    }

    fn attributes(&self, element: &str) -> Option<&Vec<&'static str>> {
        self.tags.get(element.to_lowercase().as_str())
    }

    /// `isset( $allowed_html[ $tag ] )`: the tag as written, without lowering its case.
    pub fn allows_tag(&self, tag: &str) -> bool {
        self.tags.contains_key(tag)
    }
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("a valid pattern"))
}

/// `wp_kses_no_null()`: control characters go; with `remove_slash_zero` also `\0` written out.
pub fn no_null(content: &str, remove_slash_zero: bool) -> String {
    let mut out: String = content
        .chars()
        .filter(|c| !matches!(*c as u32, 0..=8 | 0x0b | 0x0c | 0x0e..=0x1f))
        .collect();
    if remove_slash_zero {
        static CELL: OnceLock<Regex> = OnceLock::new();
        out = re(&CELL, r"\\+0+").replace_all(&out, "").into_owned();
    }
    out
}

/// `valid_unicode()`.
fn valid_unicode(i: u32) -> bool {
    i == 0x9
        || i == 0xa
        || i == 0xd
        || (0x20..=0xd7ff).contains(&i)
        || (0xe000..=0xfffd).contains(&i)
        || (0x10000..=0x10ffff).contains(&i)
}

/// `wp_kses_normalize_entities()`: every `&` is disarmed, then the references that are good come back.
pub fn normalize_entities(content: &str) -> String {
    static DECIMAL: OnceLock<Regex> = OnceLock::new();
    static HEX: OnceLock<Regex> = OnceLock::new();
    static NAMED_RE: OnceLock<Regex> = OnceLock::new();
    let content = content.replace('&', "&amp;");
    let content = re(&DECIMAL, r"&amp;#(0*[1-9][0-9]{0,6});").replace_all(
        &content,
        |caps: &regex::Captures| {
            let digits = &caps[1];
            if valid_unicode(digits.parse::<u32>().unwrap_or(0)) {
                format!("&#{:0>3};", digits.trim_start_matches('0'))
            } else {
                format!("&amp;#{digits};")
            }
        },
    );
    let content = re(&HEX, r"&amp;#[Xx](0*[1-9A-Fa-f][0-9A-Fa-f]{0,5});").replace_all(
        &content,
        |caps: &regex::Captures| {
            let digits = &caps[1];
            if valid_unicode(u32::from_str_radix(digits, 16).unwrap_or(0)) {
                format!("&#x{};", digits.trim_start_matches('0'))
            } else {
                format!("&amp;#x{digits};")
            }
        },
    );
    re(&NAMED_RE, r"&amp;([A-Za-z]{2,8}[0-9]{0,2});")
        .replace_all(&content, |caps: &regex::Captures| {
            if ALLOWED.contains(&&caps[1]) {
                format!("&{};", &caps[1])
            } else {
                format!("&amp;{};", &caps[1])
            }
        })
        .into_owned()
}

/// `wp_kses_decode_entities()`: only the numeric references, each as the one byte `chr()` makes of it.
pub fn decode_entities(content: &str) -> String {
    static DECIMAL: OnceLock<Regex> = OnceLock::new();
    static HEX: OnceLock<Regex> = OnceLock::new();
    let content = re(&DECIMAL, r"&#([0-9]+);").replace_all(content, |caps: &regex::Captures| {
        char::from((caps[1].parse::<u64>().unwrap_or(0) % 256) as u8).to_string()
    });
    re(&HEX, r"&#[Xx]([0-9A-Fa-f]+);")
        .replace_all(&content, |caps: &regex::Captures| {
            char::from((u64::from_str_radix(&caps[1], 16).unwrap_or(0) % 256) as u8).to_string()
        })
        .into_owned()
}

/// `wp_kses_bad_protocol_once2()`: `scheme:` when the scheme is allowed, nothing otherwise.
fn bad_protocol_once2(scheme: &str, allowed: &[&str]) -> String {
    let scheme = decode_entities(scheme);
    let scheme: String = scheme.chars().filter(|c| !c.is_whitespace()).collect();
    let scheme = no_null(&scheme, true).to_lowercase();
    if allowed.iter().any(|p| p.to_lowercase() == scheme) {
        format!("{scheme}:")
    } else {
        String::new()
    }
}

/// `wp_kses_bad_protocol_once()`.
fn bad_protocol_once(content: &str, allowed: &[&str], count: u32) -> String {
    static COLON_ENTITY: OnceLock<FancyRegex> = OnceLock::new();
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    static QUERY: OnceLock<Regex> = OnceLock::new();
    let colon = COLON_ENTITY.get_or_init(|| {
        crate::formatting::pcre(r"(?i)(&#0*58(?![;0-9])|&#x0*3a(?![;a-f0-9]))").expect("pattern")
    });
    let content = colon.replace_all(content, "${1};").into_owned();
    let split = re(&SPLIT, r"(?i):|&#0*58;|&#x0*3a;|&colon;");
    let Some(found) = split.find(&content) else {
        return content;
    };
    let (head, rest) = (&content[..found.start()], &content[found.end()..]);
    if re(&QUERY, r"/\?").is_match(head) {
        return content;
    }
    let mut remainder = rest.trim().to_owned();
    let protocol = bad_protocol_once2(head, allowed);
    if protocol == "feed:" {
        if count > 2 {
            return String::new();
        }
        remainder = bad_protocol_once(&remainder, allowed, count + 1);
        if remainder.is_empty() {
            return remainder;
        }
    }
    format!("{protocol}{remainder}")
}

/// `wp_kses_bad_protocol()`: a link keeps only a protocol that is allowed.
pub fn bad_protocol(content: &str, allowed: &[&str]) -> String {
    let mut content = no_null(content, true);
    if (content.starts_with("https://") && allowed.contains(&"https"))
        || (content.starts_with("http://") && allowed.contains(&"http"))
    {
        return content;
    }
    let mut iterations = 0;
    loop {
        let original = content.clone();
        content = bad_protocol_once(&content, allowed, 1);
        iterations += 1;
        if original == content {
            return content;
        }
        if iterations >= 6 {
            return String::new();
        }
    }
}

// ---------------------------------------------------------------------------------------------- attributes

pub use crate::html_api::decode_attribute;

/// One attribute as `wp_kses_hair()` returns it: the lower-case name, the value (already encoded for output) and whether it has none.
struct Attribute {
    name: String,
    value: String,
    valueless: bool,
}

/// The attributes of the tag `<wp {attr}>` as a tokenizer reads them; `None` when the tag does not end.
fn read_attributes(attr: &str) -> Option<Vec<(String, Option<String>)>> {
    let chars: Vec<char> = attr.chars().collect();
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\x0c' | '\r');
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let mut i = 0;
    let n = chars.len();
    loop {
        // Before the name of an attribute.
        while i < n && is_space(chars[i]) {
            i += 1;
        }
        if i >= n {
            // The tag is not closed by `>` in the text we were given: it is, because we add it.
            return Some(out);
        }
        if chars[i] == '/' {
            i += 1;
            continue;
        }
        // The name.
        let mut name = String::new();
        if chars[i] == '=' {
            name.push('=');
            i += 1;
        }
        while i < n && !is_space(chars[i]) && chars[i] != '/' && chars[i] != '=' {
            name.push(chars[i]);
            i += 1;
        }
        let name = name.to_lowercase();
        // After the name: spaces, then `=` or the next attribute.
        let mut j = i;
        while j < n && is_space(chars[j]) {
            j += 1;
        }
        let mut value: Option<String> = None;
        if j < n && chars[j] == '=' {
            j += 1;
            while j < n && is_space(chars[j]) {
                j += 1;
            }
            if j >= n {
                // `name=` at the end: the value is empty.
                value = Some(String::new());
            } else if chars[j] == '"' || chars[j] == '\'' {
                let quote = chars[j];
                let start = j + 1;
                let mut end = start;
                while end < n && chars[end] != quote {
                    end += 1;
                }
                if end >= n {
                    // The quote is never closed: the tag is incomplete.
                    return None;
                }
                value = Some(decode_attribute(
                    &chars[start..end].iter().collect::<String>(),
                ));
                j = end + 1;
            } else {
                let start = j;
                while j < n && !is_space(chars[j]) {
                    j += 1;
                }
                value = Some(decode_attribute(
                    &chars[start..j].iter().collect::<String>(),
                ));
            }
            i = j;
        } else {
            i = j;
        }
        if !name.is_empty() && !out.iter().any(|(existing, _)| *existing == name) {
            out.push((name, value));
        }
    }
}

/// `wp_kses_hair()`.
fn hair(attr: &str, allowed_protocols: &[&str]) -> Vec<Attribute> {
    let Some(read) = read_attributes(attr) else {
        return Vec::new();
    };
    read.into_iter()
        .map(|(name, value)| match value {
            None => Attribute {
                name,
                value: String::new(),
                valueless: true,
            },
            Some(mut value) => {
                if URI_ATTRIBUTES.contains(&name.as_str()) {
                    value = bad_protocol(&value, allowed_protocols);
                }
                let recoded = value
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
                    .replace('\'', "&apos;")
                    .replace('"', "&quot;");
                Attribute {
                    name,
                    value: recoded,
                    valueless: false,
                }
            }
        })
        .collect()
}

/// `_wp_kses_directive_binds_value_restricted_attribute()` (7.1.4) for `object`, the one element of post content whose
/// attribute values KSES restricts (`data` and `type`): an Interactivity API binding stays only when it binds an
/// attribute allowed there with any value. Both the whole name and the part before a unique ID (`---`) are checked.
fn binds_restricted_object_attribute(allowed: &Allowed, name_low: &str) -> bool {
    let Some(bound) = name_low.strip_prefix("data-wp-bind--") else {
        return false;
    };
    let mut names = vec![bound];
    if let Some(at) = bound.find("---") {
        names.push(&bound[..at]);
    }
    names
        .iter()
        .any(|name| matches!(*name, "data" | "type") || !allowed.permits("object", name))
}

/// `wp_pre_kses_less_than()`: a `<` that no `>` closes is text.
pub fn pre_kses_less_than(content: &str) -> String {
    static CELL: OnceLock<FancyRegex> = OnceLock::new();
    let pattern =
        CELL.get_or_init(|| crate::formatting::pcre(r"<[^>]*?((?=<)|>|$)").expect("pattern"));
    pattern
        .replace_all(content, |caps: &fancy_regex::Captures<str>| {
            let found = &caps[0];
            if found.contains('>') {
                found.to_owned()
            } else {
                crate::formatting::esc_html(found)
            }
        })
        .into_owned()
}

// ---------------------------------------------------------------------------------------------- wp_sanitize_html_kses

/// The rules `wp_kses_allowed_html()` gives one attribute of an element.
enum Spec {
    /// `true`: any value.
    Any,
    /// `array( 'valueless' => 'y' )` (`download` of a link).
    Valueless,
    /// `array( 'required' => true, 'value_callback' => '_wp_kses_allow_pdf_objects' )` (`data` of an object).
    RequiredPdf,
    /// `array( 'required' => true, 'values' => array( 'application/pdf' ) )` (`type` of an object).
    RequiredValues(&'static [&'static str]),
}

impl Allowed {
    /// `$allowed_html[ $element ][ $name ]` after the `data-*` names were filled in.
    fn spec(&self, element: &str, name: &str) -> Option<Spec> {
        if !self.permits(element, name) {
            return None;
        }
        if self.post {
            match (element, name) {
                ("a", "download") => return Some(Spec::Valueless),
                ("object", "data") => return Some(Spec::RequiredPdf),
                ("object", "type") => return Some(Spec::RequiredValues(&["application/pdf"])),
                _ => {}
            }
        }
        Some(Spec::Any)
    }

    /// The attributes of `element` that carry `'required' => true`.
    fn required(&self, element: &str) -> Vec<&'static str> {
        if self.post && element == "object" && self.tags.contains_key("object") {
            vec!["data", "type"]
        } else {
            Vec::new()
        }
    }

    /// `_wp_kses_directive_binds_value_restricted_attribute()` for the attribute `name` of `element`.
    fn binds_restricted(&self, element: &str, name: &str) -> bool {
        self.post && element == "object" && binds_restricted_object_attribute(self, name)
    }
}

/// `wp_kses_check_attr_val()` for the rules of `spec`. `_wp_kses_allow_pdf_objects()` needs the upload URL of the
/// site, which is not in reach here, so no `object` passes it.
fn check_spec(spec: &Spec, value: &str, valueless: bool) -> bool {
    match spec {
        Spec::Any => true,
        Spec::Valueless => valueless,
        Spec::RequiredPdf => false,
        Spec::RequiredValues(values) => values.contains(&value.to_ascii_lowercase().as_str()),
    }
}

/// `strspn()` / `strcspn()` limited to `length` bytes from `at`.
fn span_in(text: &[u8], at: usize, length: usize, set: &[u8], inside: bool) -> usize {
    let end = (at + length).min(text.len());
    text.get(at..end).map_or(0, |part| {
        part.iter()
            .take_while(|b| set.contains(b) == inside)
            .count()
    })
}

/// PHP's `trim()` with its default characters.
fn php_trim(s: &str) -> &str {
    s.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
}

/// The `normalize_text()` of `wp_sanitize_html_kses()`: the character references of a span normalized (numeric
/// ones rebuilt, missing semicolons added, a lone `&` escaped) and the syntax characters escaped.
fn normalize_text(context: Context, html: &[u8], start: usize, length: usize) -> Vec<u8> {
    let mut output: Vec<u8> = Vec::new();
    let mut at = start;
    let mut was_at = start;
    let end = start + length;
    while at < end {
        let next_at = at + span_in(html, at, end - at, b"&", false);
        if next_at >= end {
            break;
        }
        let decoded = read_character_reference(context, html, next_at);
        let ref_length = decoded.as_ref().map_or(0, |(_, l)| *l);
        let remaining_length = start + length - next_at;
        if end < html.len()
            && ((decoded.is_some() && ref_length > remaining_length)
                || (decoded.is_none() && context == Context::Attribute && remaining_length <= 7))
        {
            output.extend_from_slice(&html[was_at..next_at]);
            let part = html[next_at..next_at + remaining_length].to_vec();
            output.extend(normalize_text(context, &part, 0, remaining_length));
            was_at = end;
            break;
        }
        let Some((decoded, ref_length)) = decoded else {
            output.extend_from_slice(&html[was_at..next_at]);
            output.extend_from_slice(b"&amp;");
            at = next_at + 1;
            was_at = at;
            continue;
        };
        let has_semicolon = html[next_at + ref_length - 1] == b';';
        if html[next_at + 1] == b'#' {
            let digits_end = next_at + ref_length - usize::from(has_semicolon);
            let hex_sigil = html[next_at + 2];
            let is_hex = hex_sigil == b'x' || hex_sigil == b'X';
            let digits_at = next_at + if is_hex { 3 } else { 2 };
            let zero_count = span_in(html, digits_at, digits_end - digits_at, b"0", true);
            let non_zero_start = digits_at + zero_count;
            let digit_count = digits_end - non_zero_start;
            let has_no_lowers =
                span_in(html, non_zero_start, digit_count, b"abcdef", false) == digit_count;
            // `substr_compare( $html, 'FFFD' or '65533', ..., $digit_count, true )`.
            let needle: &[u8] = if is_hex { b"FFFD" } else { b"65533" };
            let compared = {
                let hay = &html[non_zero_start..];
                let n = hay.len().min(needle.len()).min(digit_count);
                hay[..n].eq_ignore_ascii_case(&needle[..n])
                    && digit_count.min(hay.len()) == digit_count.min(needle.len())
            };
            if decoded == "\u{fffd}" && (digit_count == 0 || !compared) {
                output.extend_from_slice(&html[was_at..next_at]);
                output.extend_from_slice("\u{fffd}".as_bytes());
                at = next_at + ref_length;
                was_at = at;
                continue;
            }
            if zero_count == 0 && has_semicolon && (!is_hex || (hex_sigil == b'x' && has_no_lowers))
            {
                at = next_at + ref_length;
                continue;
            }
            output.extend_from_slice(&html[was_at..next_at]);
            output.extend_from_slice(b"&#");
            if is_hex {
                output.push(b'x');
            }
            output.extend(html[non_zero_start..non_zero_start + digit_count].to_ascii_uppercase());
            output.push(b';');
            at = next_at + ref_length;
            was_at = at;
            continue;
        }
        if has_semicolon {
            at = next_at + ref_length;
            continue;
        }
        output.extend_from_slice(&html[was_at..next_at + ref_length]);
        output.push(b';');
        at = next_at + ref_length;
        was_at = at;
    }
    if was_at == start {
        output = html[start..start + length].to_vec();
    } else if was_at < end {
        output.extend_from_slice(&html[was_at..end]);
    }
    let mut escaped = Vec::with_capacity(output.len());
    for b in output {
        match b {
            b'<' => escaped.extend_from_slice(b"&lt;"),
            b'>' => escaped.extend_from_slice(b"&gt;"),
            b'"' if context == Context::Attribute => escaped.extend_from_slice(b"&quot;"),
            b'\'' if context == Context::Attribute => escaped.extend_from_slice(b"&apos;"),
            b => escaped.push(b),
        }
    }
    escaped
}

/// `strtr()` with one-byte keys.
fn strtr_bytes(text: &[u8], map: &[(u8, &str)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match map.iter().find(|(k, _)| *k == b) {
            Some((_, r)) => out.extend_from_slice(r.as_bytes()),
            None => out.push(b),
        }
    }
    out
}

/// `WP_HTML_Tag_Processor::get_script_content_type()` for the `type` and `language` a new SCRIPT tag gets.
fn script_content_type(attributes: &[(String, String)]) -> Option<&'static str> {
    // `get_enqueued_attribute_value()`: `true` without `=`, else the decoded value between the quotes.
    let enqueued = |name: &str| {
        attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, text)| match text.find('=') {
                None => AttrValue::True,
                Some(eq) => AttrValue::Str(crate::html_api::decode_attribute(
                    &text[eq + 2..text.len() - 1],
                )),
            })
    };
    let kind = enqueued("type");
    let lang = enqueued("language");
    let empty = |v: &Option<AttrValue>| match v {
        Some(AttrValue::True) => true,
        Some(AttrValue::Str(s)) => s.is_empty(),
        None => false,
    };
    if empty(&kind) {
        return Some("javascript");
    }
    if kind.is_none() && (lang.is_none() || empty(&lang)) {
        return Some("javascript");
    }
    let type_string = match (&kind, &lang) {
        (Some(AttrValue::Str(t)), _) => t.trim_matches([' ', '\t', '\x0c', '\r', '\n']).to_owned(),
        (_, Some(AttrValue::Str(l))) => format!("text/{l}"),
        _ => "text/1".to_owned(),
    };
    match type_string.to_ascii_lowercase().as_str() {
        "application/ecmascript"
        | "application/javascript"
        | "application/x-ecmascript"
        | "application/x-javascript"
        | "text/ecmascript"
        | "text/javascript"
        | "text/javascript1.0"
        | "text/javascript1.1"
        | "text/javascript1.2"
        | "text/javascript1.3"
        | "text/javascript1.4"
        | "text/javascript1.5"
        | "text/jscript"
        | "text/livescript"
        | "text/x-ecmascript"
        | "text/x-javascript"
        | "module" => Some("javascript"),
        "importmap" | "speculationrules" | "application/json" | "text/json" => Some("json"),
        _ => None,
    }
}

/// `WP_HTML_Tag_Processor::escape_javascript_script_contents()`.
fn escape_javascript_script_contents(source: &[u8]) -> Vec<u8> {
    let end = source.len();
    let (mut at, mut was_at) = (0, 0);
    let mut escaped: Vec<u8> = Vec::new();
    while at < end {
        let Some(tag_at) = crate::html_api::strpos(source, b"<", at) else {
            break;
        };
        let mut tag_name_at = tag_at + 1;
        if tag_name_at < end && source[tag_name_at] == b'/' {
            tag_name_at += 1;
        }
        if !source
            .get(tag_name_at..tag_name_at + 6)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"script"))
        {
            at = tag_at + 1;
            continue;
        }
        if !source
            .get(tag_name_at + 6)
            .is_some_and(|b| b" \t\x0c\r\n/>".contains(b))
        {
            at = tag_name_at + 6;
            continue;
        }
        escaped.extend_from_slice(&source[was_at..tag_name_at]);
        escaped.extend_from_slice(if source[tag_name_at] == b's' {
            b"\\u0073"
        } else {
            b"\\u0053"
        });
        was_at = tag_name_at + 1;
        at = tag_name_at + 7;
    }
    if escaped.is_empty() {
        return source.to_vec();
    }
    if was_at < end {
        escaped.extend_from_slice(&source[was_at..]);
    }
    escaped
}

/// `set_modifiable_text()` of a new SCRIPT, STYLE, IFRAME, NOEMBED, NOFRAMES or XMP tag; `None` where it refuses.
fn atomic_text(tag: &str, attributes: &[(String, String)], text: &[u8]) -> Option<Vec<u8>> {
    match tag {
        "SCRIPT" => {
            if script_content_type(attributes).is_some() {
                return Some(escape_javascript_script_contents(text));
            }
            static SCRIPT: OnceLock<regex::bytes::Regex> = OnceLock::new();
            let pattern = SCRIPT.get_or_init(|| {
                regex::bytes::Regex::new(r"(?i-u)</?script[ \t\x0c\r\n/>]").expect("pattern")
            });
            (!pattern.is_match(text)).then(|| text.to_vec())
        }
        "STYLE" => {
            static STYLE: OnceLock<regex::bytes::Regex> = OnceLock::new();
            let pattern = STYLE
                .get_or_init(|| regex::bytes::Regex::new(r"(?i-u)</(style)").expect("pattern"));
            Some(pattern.replace_all(text, &b"\\3c\\2f${1}"[..]).into_owned())
        }
        _ => {
            let closer = format!(r"(?i-u)</{}[ \t\x0c\r\n/>]", regex::escape(tag));
            let pattern = regex::bytes::Regex::new(&closer).ok()?;
            (!pattern.is_match(text)).then(|| text.to_vec())
        }
    }
}

/// `filter_block_kses_value()`: every string, keys included, through `wp_kses()`; the `tagName` of a template part
/// must be an allowed element.
fn filter_block_kses_value(value: Php, allowed: &Allowed, block_name: &str) -> Php {
    match value {
        Php::Str(s) => Php::Str(sanitize(&s, allowed)),
        Php::Arr(array) => {
            let mut out = array.clone();
            for (key, inner) in array {
                let filtered_key = match &key {
                    Key::Str(s) => Key::from_string(sanitize(s, allowed)),
                    Key::Int(_) => key.clone(),
                };
                let mut filtered = filter_block_kses_value(inner, allowed, block_name);
                if block_name == "core/template-part"
                    && filtered_key == Key::Str("tagName".to_owned())
                {
                    filtered = template_part_tag_name(filtered, allowed);
                }
                if filtered_key != key {
                    out.retain(|(k, _)| *k != key);
                }
                crate::kses_json::array_set(&mut out, filtered_key, filtered);
            }
            Php::Arr(out)
        }
        other => other,
    }
}

/// `filter_block_core_template_part_attributes()` for a `tagName`.
fn template_part_tag_name(value: Php, allowed: &Allowed) -> Php {
    let empty = match &value {
        Php::Null => true,
        Php::Bool(b) => !b,
        Php::Int(n) => *n == 0,
        Php::Float(f) => *f == 0.0,
        Php::Str(s) => s.is_empty() || s == "0",
        Php::Arr(a) => a.is_empty(),
    };
    if empty {
        return value;
    }
    match &value {
        Php::Str(s) if allowed.allows_tag(s) => value,
        _ => Php::Str(String::new()),
    }
}

/// The elements whose start tag may leave foreign content (`could_escape_foreign_content()`).
const FOREIGN_BREAKOUTS: [&str; 44] = [
    "B",
    "BIG",
    "BLOCKQUOTE",
    "BODY",
    "BR",
    "CENTER",
    "CODE",
    "DD",
    "DIV",
    "DL",
    "DT",
    "EM",
    "EMBED",
    "H1",
    "H2",
    "H3",
    "H4",
    "H5",
    "H6",
    "HEAD",
    "HR",
    "I",
    "IMG",
    "LI",
    "LISTING",
    "MENU",
    "META",
    "NOBR",
    "OL",
    "P",
    "PRE",
    "RUBY",
    "S",
    "SMALL",
    "SPAN",
    "STRONG",
    "STRIKE",
    "SUB",
    "SUP",
    "TABLE",
    "TT",
    "U",
    "UL",
    "VAR",
];

/// The special atomic elements of `wp_sanitize_html_kses()`.
const SPECIAL_ATOMIC: [&str; 8] = [
    "IFRAME", "NOEMBED", "NOFRAMES", "SCRIPT", "STYLE", "TEXTAREA", "TITLE", "XMP",
];

struct Sanitizer<'a> {
    p: TagProcessor,
    allowed: &'a Allowed,
    foreign_content_stack: Vec<String>,
    math_annotation_xml_depth: usize,
    template_column_groups: Vec<Option<bool>>,
}

impl Sanitizer<'_> {
    /// `next_token()` of the sanitizer: a template whose contents a browser parses as a column group does not
    /// insert special atomic elements.
    fn next_token(&mut self) -> bool {
        self.p.inserts_special_atomic_elements =
            self.template_column_groups.last() != Some(&Some(true));
        self.p.next_token()
    }

    /// `note_written_start_tag()`.
    fn note_written_start_tag(&mut self, token_name: &str, namespace: Namespace) {
        let Some(innermost) = self.template_column_groups.last_mut() else {
            return;
        };
        if innermost.is_some() {
            return;
        }
        if namespace == Namespace::Html
            && matches!(
                token_name,
                "BASE"
                    | "BASEFONT"
                    | "BGSOUND"
                    | "LINK"
                    | "META"
                    | "NOFRAMES"
                    | "SCRIPT"
                    | "STYLE"
                    | "TEMPLATE"
                    | "TITLE"
            )
        {
            return;
        }
        *innermost = Some(namespace == Namespace::Html && token_name == "COL");
    }

    /// `could_escape_foreign_content()`.
    fn could_escape_foreign_content(&self, in_mathml_text: bool, in_svg_html: bool) -> bool {
        let token_name = self.p.get_token_name().unwrap_or_default();
        let is_closer = self.p.is_tag_closer();
        let namespace = self.p.get_namespace();
        let self_closing = !is_closer && self.p.has_self_closing_flag();
        if !is_closer && in_svg_html {
            return true;
        }
        if !is_closer && in_mathml_text {
            return !(self_closing && (token_name == "MGLYPH" || token_name == "MALIGNMARK"));
        }
        if !is_closer
            && token_name == "FONT"
            && (self.p.get_attribute("color").is_some()
                || self.p.get_attribute("face").is_some()
                || self.p.get_attribute("size").is_some())
        {
            return true;
        }
        if (!is_closer && FOREIGN_BREAKOUTS.contains(&token_name.as_str()))
            || (is_closer && (token_name == "BR" || token_name == "P"))
        {
            return true;
        }
        if namespace == Namespace::Math && !is_closer && !self_closing {
            if token_name == "ANNOTATION-XML"
                && let Some(AttrValue::Str(encoding)) = self.p.get_attribute("encoding")
                && (encoding.eq_ignore_ascii_case("text/html")
                    || encoding.eq_ignore_ascii_case("application/xhtml+xml"))
            {
                return true;
            }
            if token_name == "SVG" && self.math_annotation_xml_depth > 0 {
                return true;
            }
        }
        false
    }

    /// `sanitize()`.
    fn sanitize(&mut self) -> Vec<u8> {
        let mut template_depth = 0usize;
        let mut output: Vec<u8> = Vec::new();
        let mut input_special_newline_at: Option<usize> = None;
        let mut special_newline_at: Option<usize> = None;
        let mut foreign_content_starts_at = usize::MAX;
        let mut open_blocks: Vec<String> = Vec::new();
        let mut open_blocks_at: Vec<usize> = Vec::new();
        let mut foreign_closed_blocks: Vec<String> = Vec::new();
        let mut in_mathml_text = false;
        let mut in_svg_html = false;

        'tokens: while self.next_token() {
            let token_name = self.p.get_token_name().unwrap_or_default();
            let Some(token_type) = self.p.get_token_type() else {
                break;
            };
            let mut namespace = self.p.get_namespace();
            let is_closer = self.p.is_tag_closer();
            let Some(here) = self.p.get_span() else {
                break;
            };

            if !is_closer
                && namespace == Namespace::Html
                && (token_name == "PRE" || token_name == "LISTING")
            {
                input_special_newline_at = Some(here.start + here.length);
            }
            if token_name == "NOSCRIPT" && !is_closer {
                break;
            }
            if token_name == "FRAMESET" && namespace == Namespace::Html {
                continue;
            }
            if token_name == "PLAINTEXT" && namespace == Namespace::Html && !is_closer {
                if template_depth > 0 && !self.allowed.allows_tag("template") {
                    break;
                }
                let text = &self.p.html()[here.start + here.length..];
                if special_newline_at == Some(output.len())
                    && text.first().is_some_and(|b| *b == b'\n' || *b == b'\r')
                {
                    output.push(b'\n');
                }
                let text = normalize_newlines(text);
                output.extend(strtr_bytes(
                    &text,
                    &[
                        (0, "\u{fffd}"),
                        (b'<', "&lt;"),
                        (b'&', "&amp;"),
                        (b'>', "&gt;"),
                    ],
                ));
                break;
            }

            let in_text_integration_point = in_mathml_text || (!is_closer && in_svg_html);
            let mut text = if token_type == TokenType::Text {
                Vec::new()
            } else {
                self.p.get_modifiable_text()
            };

            let is_svg_or_math = token_name == "MATH" || token_name == "SVG";
            let has_self_closing_flag = !is_closer && self.p.has_self_closing_flag();
            if is_svg_or_math && !is_closer && namespace == Namespace::Html {
                self.p.change_parsing_namespace(if token_name == "MATH" {
                    Namespace::Math
                } else {
                    Namespace::Svg
                });
                namespace = self.p.get_namespace();
            }

            if namespace != Namespace::Html && token_type == TokenType::Tag {
                if is_closer {
                    let open_element = self.foreign_content_stack.pop();
                    if open_element.as_deref() != Some(token_name.as_str()) {
                        break;
                    }
                    if namespace == Namespace::Math && token_name == "ANNOTATION-XML" {
                        self.math_annotation_xml_depth =
                            self.math_annotation_xml_depth.saturating_sub(1);
                    }
                    if self.foreign_content_stack.is_empty() {
                        foreign_content_starts_at = usize::MAX;
                    }
                } else {
                    if self.foreign_content_stack.is_empty() {
                        foreign_content_starts_at = output.len();
                    }
                    self.foreign_content_stack.push(token_name.clone());
                    if namespace == Namespace::Math && token_name == "ANNOTATION-XML" {
                        self.math_annotation_xml_depth += 1;
                    }
                }
            }

            if token_name == "TEMPLATE" && namespace == Namespace::Html && !is_closer {
                template_depth += 1;
                self.template_column_groups.push(None);
            }

            let skip_token = (template_depth > 0 && !self.allowed.allows_tag("template"))
                || self
                    .foreign_content_stack
                    .first()
                    .is_some_and(|root| !self.allowed.allows_tag(&root.to_ascii_lowercase()));

            match token_type {
                TokenType::Text => 'text: {
                    if skip_token {
                        break 'text;
                    }
                    let html = self.p.html();
                    let mut text = normalize_newlines(&normalize_text(
                        Context::Data,
                        html,
                        here.start,
                        here.length,
                    ));
                    let mut special_newline: Vec<u8> = b"\n".to_vec();
                    if input_special_newline_at == Some(here.start) {
                        let (starting, newline_length) = match text.first() {
                            Some(b'&') => match read_character_reference(Context::Data, &text, 0) {
                                Some((c, l)) => (c.into_bytes(), l),
                                None => (Vec::new(), 1),
                            },
                            Some(b) => (vec![*b], 1),
                            None => (Vec::new(), 1),
                        };
                        if starting == b"\n" {
                            special_newline = text[..newline_length].to_vec();
                            text = text[newline_length..].to_vec();
                        }
                    }
                    let text = if namespace == Namespace::Html || in_text_integration_point {
                        text.into_iter().filter(|b| *b != 0).collect::<Vec<u8>>()
                    } else {
                        strtr_bytes(&text, &[(0, "\u{fffd}")])
                    };
                    if special_newline_at == Some(output.len()) && !text.is_empty() {
                        let starting: Vec<u8> = if text[0] == b'&' {
                            read_character_reference(Context::Data, &text, 0)
                                .map(|(c, _)| c.into_bytes())
                                .unwrap_or_default()
                        } else {
                            vec![text[0]]
                        };
                        if starting.first().is_some_and(|b| *b == b'\r' || *b == b'\n') {
                            output.extend_from_slice(&special_newline);
                        }
                    }
                    output.extend(text);
                }
                TokenType::Doctype
                | TokenType::PresumptuousTag
                | TokenType::ProcessingInstruction => {}
                TokenType::FunkyComment => {
                    if !skip_token && !text.contains(&b'<') {
                        output.extend_from_slice(
                            &self.p.html()[here.start..here.start + here.length],
                        );
                    }
                }
                TokenType::Comment => 'comment: {
                    if skip_token || self.p.get_comment_type() != Some(CommentType::HtmlComment) {
                        break 'comment;
                    }
                    let comment = self.p.html()[here.start..here.start + here.length].to_vec();
                    if comment[comment.len() - 2] == b'!' {
                        break 'comment;
                    }
                    if let Some(delimiter) =
                        crate::html_api::first_block_delimiter(&comment).filter(|d| d.at == 0)
                    {
                        let block_type = delimiter.block_type(&comment);
                        let implicit = block_type
                            .strip_prefix("core/")
                            .unwrap_or(&block_type)
                            .to_owned();
                        match delimiter.kind {
                            DelimiterType::Opener => {
                                open_blocks.push(implicit.clone());
                                open_blocks_at.push(output.len());
                            }
                            DelimiterType::Closer => {
                                if open_blocks.is_empty() {
                                    break 'comment;
                                }
                                let closed_block = open_blocks.pop().unwrap_or_default();
                                let closed_block_at = open_blocks_at.pop().unwrap_or(0);
                                if namespace != Namespace::Html
                                    && closed_block_at < foreign_content_starts_at
                                {
                                    foreign_closed_blocks.push(closed_block);
                                }
                            }
                            DelimiterType::Void => {}
                        }
                        // `allocate_and_return_parsed_attributes()`, then `filter_block_kses_value()` for openers.
                        let mut attributes = if delimiter.kind == DelimiterType::Closer
                            || delimiter.json_length == 0
                        {
                            None
                        } else {
                            crate::kses_json::decode(
                                &comment
                                    [delimiter.json_at..delimiter.json_at + delimiter.json_length],
                            )
                            .filter(|v| matches!(v, Php::Arr(_)))
                        };
                        if delimiter.kind != DelimiterType::Closer
                            && let Some(value) = attributes.take()
                        {
                            attributes =
                                Some(filter_block_kses_value(value, self.allowed, &block_type));
                        }
                        let voider = if delimiter.kind == DelimiterType::Void {
                            "/"
                        } else {
                            ""
                        };
                        let has_attributes =
                            matches!(&attributes, Some(Php::Arr(a)) if !a.is_empty());
                        text = if delimiter.kind == DelimiterType::Closer {
                            format!(" /wp:{implicit} ").into_bytes()
                        } else if has_attributes {
                            let serialized = crate::kses_json::serialize_block_attributes(
                                attributes.as_ref().unwrap_or(&Php::Null),
                            );
                            format!(" wp:{implicit} {serialized} {voider}").into_bytes()
                        } else {
                            format!(" wp:{implicit} {voider}").into_bytes()
                        };
                    }
                    output.extend_from_slice(b"<!--");
                    output.extend(strtr_bytes(&text, &[(b'<', "&lt;")]));
                    output.extend_from_slice(b"-->");
                }
                TokenType::CdataSection => {
                    if !skip_token {
                        output.extend(strtr_bytes(
                            &text,
                            &[
                                (0, "\u{fffd}"),
                                (b'<', "&lt;"),
                                (b'&', "&amp;"),
                                (b'>', "&gt;"),
                            ],
                        ));
                    }
                }
                TokenType::Tag => 'tag: {
                    if namespace != Namespace::Html
                        && self.could_escape_foreign_content(in_mathml_text, in_svg_html)
                    {
                        break 'tokens;
                    }
                    if skip_token {
                        break 'tag;
                    }
                    let tag_name = token_name.to_ascii_lowercase();
                    if !self.allowed.allows_tag(&tag_name) {
                        break 'tag;
                    }
                    if is_closer {
                        output.extend_from_slice(format!("</{tag_name}>").as_bytes());
                        break 'tag;
                    }
                    let is_special_atomic_element = namespace == Namespace::Html
                        && SPECIAL_ATOMIC.contains(&token_name.as_str());
                    if is_special_atomic_element && !self.p.inserts_special_atomic_elements {
                        break 'tag;
                    }
                    let expects_closer = !if namespace == Namespace::Html {
                        crate::html_api::is_void(&token_name) || is_special_atomic_element
                    } else {
                        has_self_closing_flag
                    };
                    let self_closer = if namespace != Namespace::Html && has_self_closing_flag {
                        " /"
                    } else {
                        ""
                    };
                    let mut required = self.allowed.required(&tag_name);
                    // The attributes the new tag gets: name and the text `set_attribute()` enqueues.
                    let mut new_attributes: Vec<(String, String)> = Vec::new();
                    for name in self.p.get_attribute_names().unwrap_or_default() {
                        let Some(spec) = self.allowed.spec(&tag_name, &name) else {
                            continue;
                        };
                        if name.starts_with("data-wp-bind--")
                            && self.allowed.binds_restricted(&tag_name, &name)
                        {
                            continue;
                        }
                        let raw_value = self.p.get_attribute(&name);
                        let mut value = match &raw_value {
                            Some(AttrValue::Str(s)) => s.clone(),
                            _ => String::new(),
                        };
                        let given_value = value.clone();
                        if name == "style" {
                            if !matches!(raw_value, Some(AttrValue::Str(_))) {
                                continue;
                            }
                            value = crate::safe_css::safecss_filter_attr(&value);
                            if php_trim(&value).is_empty() {
                                continue;
                            }
                        }
                        if URI_ATTRIBUTES.contains(&name.as_str()) {
                            value = bad_protocol(&value, &PROTOCOLS);
                        }
                        let is_true = raw_value == Some(AttrValue::True);
                        if !check_spec(&spec, &value, is_true) {
                            continue;
                        }
                        // `set_attribute()` refuses names with syntax or control characters or noncharacters.
                        if name.is_empty()
                            || name.bytes().any(|b| b"\"'>&</ =".contains(&b) || b < 0x20)
                            || crate::html_api::has_noncharacters(&name)
                        {
                            continue;
                        }
                        let attribute_text = if is_true && value.is_empty() {
                            format!(" {name}")
                        } else {
                            let mut escaped: Option<Vec<u8>> = None;
                            if matches!(raw_value, Some(AttrValue::Str(_)))
                                && given_value == value
                                && let Some(original) = self.p.attribute_span(&name)
                            {
                                let html = self.p.html();
                                let original_at = original.start;
                                let original_end = original.start + original.length;
                                let equals_at = original_at
                                    + 1
                                    + span_in(
                                        html,
                                        original_at + 1,
                                        original.length - 1,
                                        b"=",
                                        false,
                                    );
                                if equals_at < original_end
                                    && matches!(html[original_end - 1], b'"' | b'\'')
                                {
                                    let quoting_at = equals_at
                                        + 1
                                        + span_in(
                                            html,
                                            equals_at + 1,
                                            original_end - equals_at - 1,
                                            WHITESPACE,
                                            true,
                                        );
                                    if html[original_end - 1] == html[quoting_at] {
                                        let inner = normalize_text(
                                            Context::Attribute,
                                            html,
                                            quoting_at + 1,
                                            (original_end - quoting_at).saturating_sub(2),
                                        );
                                        escaped = Some(strtr_bytes(
                                            &normalize_newlines(&inner),
                                            &[(0, "\u{fffd}")],
                                        ));
                                    }
                                }
                            }
                            let escaped = escaped.unwrap_or_else(|| {
                                strtr_bytes(
                                    value.as_bytes(),
                                    &[
                                        (b'\r', "&#xD;"),
                                        (b'"', "&quot;"),
                                        (b'\'', "&apos;"),
                                        (b'<', "&lt;"),
                                        (b'&', "&amp;"),
                                        (b'>', "&gt;"),
                                        (b'[', "&#x5B;"),
                                        (b']', "&#x5D;"),
                                    ],
                                )
                            });
                            format!(" {name}=\"{}\"", bytes_to_string(escaped))
                        };
                        new_attributes.push((name.clone(), attribute_text));
                        required.retain(|r| *r != name);
                    }

                    let needs_special_newline = namespace == Namespace::Html
                        && (token_name == "PRE" || token_name == "LISTING");
                    if !required.is_empty() {
                        if !expects_closer {
                            break 'tag;
                        }
                        output.extend_from_slice(format!("<{tag_name}>").as_bytes());
                        self.note_written_start_tag(&token_name, namespace);
                        if needs_special_newline {
                            special_newline_at = Some(output.len());
                        }
                        break 'tag;
                    }

                    let mut contents: Vec<u8> = Vec::new();
                    if is_special_atomic_element {
                        contents = match token_name.as_str() {
                            "IFRAME" => Vec::new(),
                            "TEXTAREA" | "TITLE" => {
                                let span = self.p.text_span();
                                let normalized = normalize_text(
                                    Context::Data,
                                    self.p.html(),
                                    span.start,
                                    span.length,
                                );
                                strtr_bytes(&normalized, &[(0, "\u{fffd}"), (b'\r', "&#xD;")])
                            }
                            "NOEMBED" | "NOFRAMES" | "XMP" => {
                                let degraded =
                                    strtr_bytes(&text, &[(b'<', "\u{27e8}"), (b'>', "\u{27e9}")]);
                                atomic_text(&token_name, &new_attributes, &degraded)
                                    .unwrap_or_default()
                            }
                            _ => {
                                if contains_a_block_delimiter(&text) {
                                    Vec::new()
                                } else {
                                    atomic_text(&token_name, &new_attributes, &text)
                                        .unwrap_or_default()
                                }
                            }
                        };
                    }

                    // `get_updated_html()` of the new tag: the attributes, all inserted at one place, come out in
                    // the order of `sort_start_ascending()`, which compares their text.
                    new_attributes.sort_by(|a, b| a.1.as_bytes().cmp(b.1.as_bytes()));
                    output.push(b'<');
                    output.extend_from_slice(tag_name.as_bytes());
                    for (_, attribute) in &new_attributes {
                        output.extend_from_slice(attribute.as_bytes());
                    }
                    output.extend_from_slice(self_closer.as_bytes());
                    output.push(b'>');
                    if is_special_atomic_element {
                        output.extend(contents);
                        output.extend_from_slice(format!("</{tag_name}>").as_bytes());
                    }
                    self.note_written_start_tag(&token_name, namespace);
                    if needs_special_newline {
                        special_newline_at = Some(output.len());
                    }
                }
            }

            // Re-enter the HTML namespace.
            if namespace != Namespace::Html {
                if has_self_closing_flag {
                    self.foreign_content_stack.pop();
                    if namespace == Namespace::Math && token_name == "ANNOTATION-XML" {
                        self.math_annotation_xml_depth =
                            self.math_annotation_xml_depth.saturating_sub(1);
                    }
                }
                if self.foreign_content_stack.is_empty() {
                    in_mathml_text = false;
                    in_svg_html = false;
                    self.p.change_parsing_namespace(Namespace::Html);
                    foreign_content_starts_at = usize::MAX;
                    foreign_closed_blocks.clear();
                } else if token_type == TokenType::Tag && !has_self_closing_flag {
                    match token_name.as_str() {
                        "MI" | "MN" | "MO" | "MS" | "MTEXT" => {
                            in_mathml_text = !is_closer && namespace == Namespace::Math;
                        }
                        "DESC" | "FOREIGNOBJECT" | "TITLE" => {
                            in_svg_html = !is_closer && namespace == Namespace::Svg;
                        }
                        _ => {}
                    }
                }
            }

            if token_name == "TEMPLATE"
                && template_depth > 0
                && is_closer
                && namespace == Namespace::Html
            {
                template_depth -= 1;
                self.template_column_groups.pop();
            }
        }

        let mut sanitized = output[..foreign_content_starts_at.min(output.len())].to_vec();
        if template_depth > 0 && self.allowed.allows_tag("template") {
            sanitized.extend("</template>".repeat(template_depth).into_bytes());
        }
        for block_name in &foreign_closed_blocks {
            sanitized.extend_from_slice(format!("<!-- /wp:{block_name} -->").as_bytes());
        }
        for i in (0..open_blocks.len()).rev() {
            if open_blocks_at[i] >= foreign_content_starts_at {
                continue;
            }
            sanitized.extend_from_slice(format!("<!-- /wp:{} -->", open_blocks[i]).as_bytes());
        }
        sanitized
    }
}

/// `contains_a_block_delimiter()`.
fn contains_a_block_delimiter(text: &[u8]) -> bool {
    !text.is_empty() && crate::html_api::first_block_delimiter(text).is_some()
}

const WHITESPACE: &[u8] = b" \t\x0c\r\n";

/// `wp_sanitize_html_kses()`, the `wp_kses()` of WordPress 7.2: the content is tokenized with the HTML API and
/// written again, element by element, with only what `allowed` permits. The `pre_kses` filters of WordPress
/// (`wp_pre_kses_less_than()`, `wp_pre_kses_block_attributes()`) do not run in this mode; block delimiters are
/// normalized and their attributes filtered here instead.
fn sanitize(content: &str, allowed: &Allowed) -> String {
    // Preserve legacy behavior of stripping unwanted C0 control characters.
    let content: Vec<u8> = content
        .bytes()
        .filter(|b| !matches!(*b, 0x01..=0x08 | 0x0b | 0x0c | 0x0e..=0x1f))
        .collect();
    let mut sanitizer = Sanitizer {
        p: TagProcessor::new(&content),
        allowed,
        foreign_content_stack: Vec::new(),
        math_annotation_xml_depth: 0,
        template_column_groups: Vec::new(),
    };
    bytes_to_string(sanitizer.sanitize())
}

/// `wp_kses( $content, $allowed )`.
pub fn kses(content: &str, allowed: &Allowed) -> String {
    sanitize(content, allowed)
}

/// `wp_kses_post()`: what post content may contain, block delimiters included.
pub fn kses_post(content: &str) -> String {
    static POST: OnceLock<Allowed> = OnceLock::new();
    kses(content, POST.get_or_init(Allowed::post))
}

/// `wp_filter_kses()` / `wp_kses_data()`: what a visitor may write.
pub fn kses_data(content: &str) -> String {
    kses(content, &Allowed::data_without_span())
}

/// The `pre_comment_content` filters of a visitor: `convert_invalid_entities`, `wp_filter_kses`, the classes of
/// note mentions, `wp_rel_ugc`. `home` is the address of the site (a link to it is not "nofollow").
pub fn comment_content_filter(content: &str, home: &str, strict: bool) -> String {
    let content = convert_invalid_entities(content);
    // Somebody who may write any HTML (`unfiltered_html`) has no kses filter.
    if !strict {
        return rel_ugc(&content, home);
    }
    let content = kses(&content, &Allowed::data());
    let content = sanitize_note_mention_classes(&content);
    rel_ugc(&content, home)
}

/// `convert_invalid_entities()`: the numeric references of the Windows-1252 range name the character they were meant to.
pub fn convert_invalid_entities(content: &str) -> String {
    static CELL: OnceLock<Regex> = OnceLock::new();
    const TABLE: [(u32, &str); 27] = [
        (128, "&#8364;"),
        (130, "&#8218;"),
        (131, "&#402;"),
        (132, "&#8222;"),
        (133, "&#8230;"),
        (134, "&#8224;"),
        (135, "&#8225;"),
        (136, "&#710;"),
        (137, "&#8240;"),
        (138, "&#352;"),
        (139, "&#8249;"),
        (140, "&#338;"),
        (142, "&#381;"),
        (145, "&#8216;"),
        (146, "&#8217;"),
        (147, "&#8220;"),
        (148, "&#8221;"),
        (149, "&#8226;"),
        (150, "&#8211;"),
        (151, "&#8212;"),
        (152, "&#732;"),
        (153, "&#8482;"),
        (154, "&#353;"),
        (155, "&#8250;"),
        (156, "&#339;"),
        (158, "&#382;"),
        (159, "&#376;"),
    ];
    re(&CELL, r"&#(1[2-5][0-9]);")
        .replace_all(content, |caps: &regex::Captures| {
            let code: u32 = caps[1].parse().unwrap_or(0);
            TABLE
                .iter()
                .find(|(c, _)| *c == code)
                .map_or_else(|| caps[0].to_owned(), |(_, text)| (*text).to_owned())
        })
        .into_owned()
}

/// `_wp_kses_sanitize_note_mention_classes()`: a `span` keeps only the classes of a mention.
fn sanitize_note_mention_classes(content: &str) -> String {
    static SPAN: OnceLock<Regex> = OnceLock::new();
    static USER: OnceLock<Regex> = OnceLock::new();
    re(&SPAN, r#"(?i)<span\s+class="([^"]*)"([^>]*)>"#)
        .replace_all(content, |caps: &regex::Captures| {
            let kept: Vec<&str> = caps[1]
                .split_whitespace()
                .filter(|token| {
                    *token == "wp-note-mention" || re(&USER, r"^user-[1-9][0-9]*$").is_match(token)
                })
                .collect();
            if kept.is_empty() {
                format!("<span{}>", &caps[2])
            } else {
                format!("<span class=\"{}\"{}>", kept.join(" "), &caps[2])
            }
        })
        .into_owned()
}

/// `wp_is_internal_link()`.
fn is_internal_link(link: &str, home: &str) -> bool {
    let lower = link.to_lowercase();
    let scheme = lower.split_once(':').map(|(s, _)| s);
    scheme.is_some_and(|s| PROTOCOLS.contains(&s)) && lower.starts_with(&home.to_lowercase())
}

/// `wp_rel_ugc()`: links get `rel="nofollow ugc"`, links to the site `rel="ugc"`.
pub fn rel_ugc(content: &str, home: &str) -> String {
    static LINK: OnceLock<Regex> = OnceLock::new();
    re(&LINK, r"(?i)<a (.+?)>")
        .replace_all(content, |caps: &regex::Captures| {
            let text = caps[1].to_owned();
            let attrs = hair(&text, &PROTOCOLS);
            let mut rel = "nofollow ugc".to_owned();
            if attrs
                .iter()
                .find(|a| a.name == "href")
                .is_some_and(|href| !href.value.is_empty() && is_internal_link(&href.value, home))
            {
                rel = rel.replace("nofollow", "").trim().to_owned();
            }
            let mut text = text;
            if let Some(existing) = attrs
                .iter()
                .find(|a| a.name == "rel")
                .filter(|a| !a.value.is_empty())
            {
                let mut parts: Vec<String> = existing
                    .value
                    .split(' ')
                    .map(|p| p.trim().to_owned())
                    .collect();
                for part in rel.split(' ').map(|p| p.trim().to_owned()) {
                    if !parts.contains(&part) {
                        parts.push(part);
                    }
                }
                rel = parts.join(" ");
                let mut html = String::new();
                for attribute in attrs.iter().filter(|a| a.name != "rel") {
                    if attribute.valueless {
                        html.push_str(&format!("{} ", attribute.name));
                    } else {
                        html.push_str(&format!(
                            "{}=\"{}\" ",
                            attribute.name,
                            crate::formatting::esc_attr(&attribute.value)
                        ));
                    }
                }
                text = html.trim().to_owned();
            }
            let rel_attr = if rel.is_empty() {
                String::new()
            } else {
                format!(" rel=\"{}\"", crate::formatting::esc_attr(&rel))
            };
            format!("<a {text}{rel_attr}>")
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_attributes_are_filtered() {
        assert_eq!(
            // The contents of a SCRIPT element go with it (7.2).
            kses_data("<b onclick=x>t</b> <script>x</script>"),
            "<b>t</b> "
        );
        assert_eq!(
            kses_data("<a href=\"javascript:alert(1)\" title=x>hi</a>"),
            "<a href=\"alert(1)\" title=\"x\">hi</a>"
        );
        assert_eq!(
            kses_data("Tom & Jerry <3 &copy; &bogus;"),
            "Tom &amp; Jerry &lt;3 &copy; &amp;bogus;"
        );
        assert_eq!(
            kses_data("<a href=\"http://example.com/?a=1&b=2\">x</a>"),
            "<a href=\"http://example.com/?a=1&amp;b=2\">x</a>"
        );
    }

    #[test]
    fn object_bindings_of_restricted_attributes_are_dropped() {
        let post = Allowed::post();
        for kept in [
            "data-wp-bind--class",
            "data-wp-bind--aria-label",
            "data-wp-bind--data-x",
            "data-wp-context",
        ] {
            assert!(!binds_restricted_object_attribute(&post, kept), "{kept}");
        }
        // `data` and `type` have restricted values, `width` and `onload` are not allowed on `object` at all, and a
        // unique ID makes the whole name one that is not allowed.
        for dropped in [
            "data-wp-bind--data",
            "data-wp-bind--type---x",
            "data-wp-bind--title---id",
            "data-wp-bind--width",
            "data-wp-bind--onload",
        ] {
            assert!(
                binds_restricted_object_attribute(&post, dropped),
                "{dropped}"
            );
        }
    }

    #[test]
    fn comments_get_rel_ugc() {
        assert_eq!(
            comment_content_filter(
                "<a href=\"http://example.org/\">x</a>",
                "http://localhost",
                true
            ),
            "<a href=\"http://example.org/\" rel=\"nofollow ugc\">x</a>"
        );
        assert_eq!(
            comment_content_filter(
                "<a href=\"http://localhost/page/\">x</a>",
                "http://localhost",
                true
            ),
            "<a href=\"http://localhost/page/\" rel=\"ugc\">x</a>"
        );
    }
}
