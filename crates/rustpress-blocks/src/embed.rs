//! `WP_Embed`: the `[embed]` shortcode and `autoembed()`, served from the oEmbed cache WordPress keeps in the
//! database (`_oembed_<md5>` post meta, and posts of the type `oembed_cache` outside a post).
//!
//! RustPress makes no requests to other servers, so an address that is not in the cache is not fetched: it stays a
//! link (`[embed]`) or the address (`autoembed()`), as WordPress shows it when the provider does not answer. WordPress
//! would also store `{{unknown}}` for it; RustPress writes nothing while it renders.

use regex::Regex;
use rustpress_core::formatting::{esc_html, esc_url};
use rustpress_core::shortcodes::{self, Atts};
use rustpress_db::PostQuery;

use crate::Result;
use crate::env::Env;

/// A value of the attributes `WP_Embed::shortcode()` hashes: the defaults are integers, the shortcode's are strings.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Int(i64),
    Str(String),
}

/// A key of a PHP array: a decimal integer string becomes an integer key.
fn php_key(key: &str) -> Option<i64> {
    let digits = key.strip_prefix('-').unwrap_or(key);
    let canonical = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'))
        && key != "-0";
    canonical.then(|| key.parse().ok()).flatten()
}

/// `wp_parse_args( $attr, wp_embed_defaults( $url ) )`: `array_merge()` of the defaults and the shortcode's attributes
/// (string keys replace in place, integer keys are numbered again after them).
///
/// [`Atts`] keeps the named attributes apart from the positional ones, so a positional attribute between two named ones
/// is hashed after them; WordPress keeps the order of the text there.
fn merged_attributes(content_width: u64, attr: &Atts) -> Vec<(Option<String>, Value)> {
    let width = if content_width == 0 {
        500
    } else {
        content_width as i64
    };
    let height = ((width as f64 * 1.5).ceil() as i64).min(1000);
    let mut out: Vec<(Option<String>, Value)> = vec![
        (Some("width".into()), Value::Int(width)),
        (Some("height".into()), Value::Int(height)),
    ];
    let mut numbered = Vec::new();
    for (key, value) in &attr.named {
        if php_key(key).is_some() {
            numbered.push(value.clone());
        } else if let Some(slot) = out.iter_mut().find(|(k, _)| k.as_deref() == Some(key)) {
            slot.1 = Value::Str(value.clone());
        } else {
            out.push((Some(key.clone()), Value::Str(value.clone())));
        }
    }
    numbered.extend(attr.positional.iter().cloned());
    out.extend(numbered.into_iter().map(|v| (None, Value::Str(v))));
    out
}

/// PHP's `serialize()` of the merged attributes.
fn serialize(attr: &[(Option<String>, Value)]) -> String {
    let mut out = format!("a:{}:{{", attr.len());
    let mut index = 0;
    for (key, value) in attr {
        match key {
            Some(key) => out.push_str(&format!("s:{}:\"{key}\";", key.len())),
            None => {
                out.push_str(&format!("i:{index};"));
                index += 1;
            }
        }
        match value {
            Value::Int(n) => out.push_str(&format!("i:{n};")),
            Value::Str(s) => out.push_str(&format!("s:{}:\"{s}\";", s.len())),
        }
    }
    out.push('}');
    out
}

/// `WP_Embed::maybe_make_link()`.
fn maybe_make_link(url: &str, linkifunknown: bool) -> String {
    if linkifunknown {
        format!("<a href=\"{}\">{}</a>", esc_url(url), esc_html(url))
    } else {
        url.to_owned()
    }
}

/// The handlers of `wp_maybe_load_embeds()`, in the order of their priorities: `youtube_embed_url` (10), then `audio`
/// and `video` (9999). Each returns what `WP_Embed::get_embed_handler_html()` does, or `None` when none matches.
async fn embed_handler_html(
    env: &Env<'_>,
    post_id: Option<u64>,
    attr: &Atts,
    url: &str,
) -> Result<Option<String>> {
    static YOUTUBE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static AUDIO: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static VIDEO: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let youtube = YOUTUBE.get_or_init(|| {
        Regex::new(r"(?i)https?://(www\.)?youtube\.com/(?:v|embed)/([^/]+)").expect("valid regex")
    });
    if let Some(caps) = youtube.captures(url) {
        // `wp_embed_handler_youtube()`: the watch address, through `autoembed()`.
        let watch = format!("https://youtube.com/watch?v={}", urlencode(&caps[2]));
        return Ok(Some(Box::pin(autoembed(env, post_id, &watch)).await?));
    }
    // `wp_get_audio_extensions()` and `wp_get_video_extensions()`; `.+?` and `$` of PCRE (before a final newline).
    let audio = AUDIO.get_or_init(|| {
        Regex::new(r"(?i)\Ahttps?://.+?\.(mp3|ogg|flac|m4a|wav)\n?\z").expect("valid regex")
    });
    if audio.is_match(url) {
        return Ok(Some(format!("[audio src=\"{}\" /]", esc_url(url))));
    }
    let video = VIDEO.get_or_init(|| {
        Regex::new(r"(?i)\Ahttps?://.+?\.(mp4|m4v|webm|ogv|flv)\n?\z").expect("valid regex")
    });
    if video.is_match(url) {
        // `wp_embed_handler_video()`: the dimensions of the shortcode itself, when it has both.
        let int = |name: &str| attr.non_empty(name).map(php_int);
        let dimensions = match (int("width"), int("height")) {
            (Some(width), Some(height)) => format!("width=\"{width}\" height=\"{height}\" "),
            _ => String::new(),
        };
        return Ok(Some(format!(
            "[video {dimensions}src=\"{}\" /]",
            esc_url(url)
        )));
    }
    Ok(None)
}

/// `(int) $string`.
fn php_int(s: &str) -> i64 {
    let s = s.trim_start_matches([' ', '\t', '\n', '\r', '\u{b}', '\u{c}']);
    let (sign, digits) = match s.as_bytes().first() {
        Some(b'-') => (-1, &s[1..]),
        Some(b'+') => (1, &s[1..]),
        _ => (1, s),
    };
    let end = digits.bytes().take_while(u8::is_ascii_digit).count();
    sign * digits[..end].parse::<i64>().unwrap_or(0)
}

/// PHP's `urlencode()`.
fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `WP_Embed::shortcode( $attr, $url )` with the cache only. `post_id` is `global $post`; `linkifunknown` is
/// `WP_Embed::$linkifunknown` (off while `autoembed()` asks).
pub async fn shortcode(
    env: &Env<'_>,
    post_id: Option<u64>,
    attr: &Atts,
    url: &str,
    linkifunknown: bool,
) -> Result<String> {
    let url = match attr.non_empty("src") {
        Some(src) if url.is_empty() || url == "0" => src,
        _ => url,
    };
    if url.is_empty() || url == "0" {
        return Ok(String::new());
    }
    let merged = merged_attributes(env.content_width(), attr);
    let url = url.replace("&amp;", "&");
    if let Some(html) = embed_handler_html(env, post_id, attr, &url).await? {
        return Ok(html);
    }
    let key_suffix = format!("{:x}", md5::compute(format!("{url}{}", serialize(&merged))));
    let db = &env.site.db;
    let cache = match post_id.filter(|id| *id != 0) {
        Some(id) => db
            .post_meta_value(id, &format!("_oembed_{key_suffix}"))
            .await?
            .unwrap_or_default(),
        None => db
            .posts(&PostQuery {
                post_types: vec!["oembed_cache".into()],
                statuses: vec!["publish".into()],
                name: Some(key_suffix.clone()),
                limit: Some(1),
                ..Default::default()
            })
            .await?
            .into_iter()
            .next()
            .map(|post| post.post_content)
            .unwrap_or_default(),
    };
    // `WP_Embed::$usecache` is on: a cached answer is served whatever its age, a cached failure too.
    if cache == "{{unknown}}" {
        return Ok(maybe_make_link(&url, linkifunknown));
    }
    if !cache.is_empty() && cache != "0" {
        // `embed_oembed_html`: `wp_maybe_enqueue_oembed_host_js()`.
        static HOST_JS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let host_js = HOST_JS.get_or_init(|| {
            Regex::new(r"<blockquote[\t\n\x0B\x0C\r ][^>]*?wp-embedded-content")
                .expect("valid regex")
        });
        if host_js.is_match(&cache) {
            env.with_state(|s| {
                if !s.scripts.iter().any(|h| h == "wp-embed") {
                    s.scripts.push("wp-embed".into());
                    s.wp_embed_first = !s.mediaelement && !s.playlist;
                }
            });
        }
        return Ok(cache);
    }
    // `wp_oembed_get()` would ask the provider now.
    Ok(maybe_make_link(&url, linkifunknown))
}

/// `WP_Embed::autoembed( $content )`: an address alone on its line or in its paragraph becomes its embed.
pub async fn autoembed(env: &Env<'_>, post_id: Option<u64>, content: &str) -> Result<String> {
    static ANY: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static LINE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static PARAGRAPH: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    // PCRE's `\s` without `/u`: ASCII white space only.
    let any = ANY
        .get_or_init(|| Regex::new(r"(?i)(^|[\t\n\x0B\x0C\r ]|>)https?://").expect("valid regex"));
    let content = rustpress_core::formatting::replace_in_html_tags(
        content,
        &[("\n", "<!-- wp-line-break -->")],
    );
    if !any.is_match(&content) {
        return Ok(content.replace("<!-- wp-line-break -->", "\n"));
    }
    let line = LINE.get_or_init(|| {
        Regex::new(
            r#"(?im)^([\t\n\x0B\x0C\r ]*)(https?://[^\t\n\x0B\x0C\r <>"]+)([\t\n\x0B\x0C\r ]*)$"#,
        )
        .expect("valid regex")
    });
    let paragraph = PARAGRAPH.get_or_init(|| {
        Regex::new(
            r#"(?i)(<p(?: [^>]*)?>[\t\n\x0B\x0C\r ]*)(https?://[^\t\n\x0B\x0C\r <>"]+)([\t\n\x0B\x0C\r ]*</p>)"#,
        )
        .expect("valid regex")
    });
    let content = replace_embeds(env, post_id, line, &content).await?;
    let content = replace_embeds(env, post_id, paragraph, &content).await?;
    Ok(content.replace("<!-- wp-line-break -->", "\n"))
}

/// `preg_replace_callback()` with `WP_Embed::autoembed_callback()`.
async fn replace_embeds(
    env: &Env<'_>,
    post_id: Option<u64>,
    pattern: &Regex,
    content: &str,
) -> Result<String> {
    let found: Vec<(usize, usize, String, String, String)> = pattern
        .captures_iter(content)
        .map(|c| {
            let whole = c.get(0).expect("the whole match");
            (
                whole.start(),
                whole.end(),
                c[1].to_owned(),
                c[2].to_owned(),
                c[3].to_owned(),
            )
        })
        .collect();
    if found.is_empty() {
        return Ok(content.to_owned());
    }
    let mut out = String::with_capacity(content.len());
    let mut at = 0;
    for (start, end, before, url, after) in found {
        out.push_str(&content[at..start]);
        out.push_str(&before);
        out.push_str(&shortcode(env, post_id, &Atts::default(), &url, false).await?);
        out.push_str(&after);
        at = end;
    }
    out.push_str(&content[at..]);
    Ok(out)
}

/// `global $post` where no post is being rendered: the post of the context, or else the first post of the main query
/// (`WP::register_globals()`).
pub fn global_post_id(env: &Env<'_>, context: &crate::env::Context) -> Option<u64> {
    context
        .post
        .as_ref()
        .map(|p| p.id)
        .or_else(|| env.query.posts.first().map(|p| p.id))
}

/// `$wp_embed->run_shortcode()` and `$wp_embed->autoembed()`, as `get_the_block_template_html()`, the pattern and
/// synced pattern blocks and `widget_block_content` run them before `do_blocks()`.
pub async fn embed_filters(
    env: &Env<'_>,
    context: &crate::env::Context,
    content: &str,
) -> Result<String> {
    let post_id = global_post_id(env, context);
    let content = run_shortcode(env, post_id, content).await?;
    autoembed(env, post_id, &content).await
}

/// `WP_Embed::run_shortcode( $content )`: `do_shortcode()` with only `[embed]` registered.
pub async fn run_shortcode(env: &Env<'_>, post_id: Option<u64>, content: &str) -> Result<String> {
    if !content.contains("[embed") {
        return Ok(content.to_owned());
    }
    let tags = ["embed"];
    let content = shortcodes::protect_html(content, true);
    let mut out = String::with_capacity(content.len());
    let mut at = 0;
    while let Some(m) = shortcodes::find(&content, at, &tags) {
        out.push_str(&content[at..m.start]);
        if m.open_escape && m.close_escape {
            out.push_str(&content[m.start + 1..m.end - 1]);
        } else {
            let attr = shortcodes::parse_atts(&m.atts);
            let html = shortcode(
                env,
                post_id,
                &attr,
                m.content.as_deref().unwrap_or(""),
                true,
            )
            .await?;
            out.push_str(&format!(
                "{}{html}{}",
                if m.open_escape { "[" } else { "" },
                if m.close_escape { "]" } else { "" }
            ));
        }
        at = m.end;
    }
    out.push_str(&content[at..]);
    Ok(shortcodes::unescape_invalid(&out))
}

/// `_oembed_filter_feed_content()` (`the_content_feed`): the `style` that hides an embedded post until its script has
/// sized it goes, since feed readers run no scripts.
pub fn filter_feed_content(content: &str) -> String {
    let mut html = content.to_owned();
    let mut from = 0;
    while let Some(tag) = crate::html::tags(&html, from)
        .into_iter()
        .find(|t| !t.is_closer && t.name == "iframe")
    {
        let mut editor = crate::html::TagEditor::from_tag(&html, tag);
        if editor.has_class("wp-embedded-content") {
            editor.remove_attribute("style");
        }
        let (start, _, text) = editor.tag_replacement();
        from = start + text.len();
        html = editor.finish();
    }
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_key_hashes_the_attributes_like_php() {
        let attr = merged_attributes(0, &Atts::default());
        assert_eq!(
            serialize(&attr),
            r#"a:2:{s:5:"width";i:500;s:6:"height";i:750;}"#
        );
        let attr = merged_attributes(
            580,
            &Atts {
                named: vec![("width".into(), "400".into()), ("class".into(), "x".into())],
                positional: vec!["a".into()],
            },
        );
        assert_eq!(
            serialize(&attr),
            r#"a:4:{s:5:"width";s:3:"400";s:6:"height";i:870;s:5:"class";s:1:"x";i:0;s:1:"a";}"#
        );
        assert_eq!(urlencode("a b/ü"), "a+b%2F%C3%BC");
    }
}
