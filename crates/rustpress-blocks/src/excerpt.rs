//! Post excerpts: `get_the_excerpt()` through `wp_trim_excerpt()`.

use std::sync::Arc;

use rustpress_db::Post;

use crate::Result;
use crate::content::{
    context_for_post, has_blocks, post_password_required, the_content_for_excerpt,
};
use crate::env::{Context, Env};
use crate::parser::{Block, parse_blocks};

const INNER: &[&str] = &[
    "core/freeform",
    "core/heading",
    "core/html",
    "core/list",
    "core/list-item",
    "core/media-text",
    "core/paragraph",
    "core/preformatted",
    "core/pullquote",
    "core/quote",
    "core/table",
    "core/verse",
];
const WRAPPERS: &[&str] = &["core/columns", "core/column", "core/group", "core/list"];

/// `get_the_excerpt()`: the explicit excerpt, else the first 55 words of the content.
/// The result is plain text/HTML before any output filters (`the_excerpt`, `the_excerpt_rss`).
pub async fn get_the_excerpt(env: &Env<'_>, post: &Arc<Post>) -> Result<String> {
    get_the_excerpt_of_length(env, post, env.site.excerpt_length()).await
}

/// [`get_the_excerpt`] with another `excerpt_length` (`block_core_post_excerpt_excerpt_length()` makes it 101 in the
/// administration, so the preloads of the editors trim there).
pub async fn get_the_excerpt_of_length(
    env: &Env<'_>,
    post: &Arc<Post>,
    length: usize,
) -> Result<String> {
    let more = match env.theme.excerpt_more() {
        Some(template) => {
            let permalink = rustpress_core::formatting::esc_url(&env.site.permalink(post).await?);
            rustpress_core::i18n::sprintf(
                &template,
                &[&permalink, &crate::content::the_title_for(env.site, post)],
            )
        }
        None => " [&hellip;]".to_owned(),
    };
    get_the_excerpt_with(env, post, length, &more).await
}

/// [`get_the_excerpt`] with the `excerpt_length` and `excerpt_more` filters applied.
pub async fn get_the_excerpt_with(
    env: &Env<'_>,
    post: &Arc<Post>,
    length: usize,
    more: &str,
) -> Result<String> {
    if post_password_required(post) {
        return Ok(env
            .site
            .tr("There is no excerpt because this is a protected post."));
    }
    if !post.post_excerpt.trim().is_empty() {
        return Ok(post.post_excerpt.clone());
    }
    // `wp_trim_excerpt()` calls `get_the_content( '' )`; `$more` is on for single posts, pages and feeds only.
    let on = env.query.flags.is_singular() || env.query.flags.is_feed;
    // `generate_postdata()` takes the page from the query (`page` of `/post/2/`), for every post.
    let page = env.query.vars.u64("page").filter(|p| *p > 0).unwrap_or(1);
    let content = crate::content::get_the_content_with(env, post, page, on, true).await?;
    let content = env.site.strip_shortcodes(&content);
    let content = excerpt_remove_blocks(env, post, &content).await?;
    let content = excerpt_remove_footnotes(&content);
    // An attachment's content starts with its player or image (`prepend_attachment()`).
    let prefix = if post.post_type == "attachment" {
        let (meta, file) = crate::images::load_metadata(env.site, post).await?;
        let alt = crate::images::attachment_alt(env, post.id).await?;
        crate::content::attachment_prefix(env, post, meta.as_ref(), file.as_deref(), &alt).await?
    } else {
        String::new()
    };
    let html = the_content_for_excerpt(env, post, &content, &prefix)
        .await?
        .replace("]]>", "]]&gt;");
    Ok(rustpress_core::formatting::wp_trim_words_with(
        &html,
        length,
        more,
        env.site.locale_data().word_count_type,
    ))
}

/// `excerpt_remove_footnotes()`: the numbered references vanish from generated excerpts. Since 7.2 WordPress walks
/// the tokens with the HTML API: `<sup>` with `data-fn` and `class`, optional whitespace, `<a>` with `href` and `id`
/// around a text of digits only, `</a>`, optional whitespace, `</sup>` (attributes in any order).
pub fn excerpt_remove_footnotes(content: &str) -> String {
    if !content.contains("data-fn") {
        return content.to_owned();
    }
    let tags = crate::html::tags(content, 0);
    // The text between two tags: `None` when there is none, which the tokens of WordPress also see.
    let text = |from: usize, to: usize| &content[from..to];
    let whitespace = |t: &str| {
        t.bytes()
            .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c'))
    };
    let mut output = String::new();
    let mut at = 0;
    let mut i = 0;
    while i < tags.len() {
        let sup = &tags[i];
        i += 1;
        if sup.is_closer
            || sup.name != "sup"
            || sup.attr("data-fn").is_none()
            || sup.attr("class").is_none()
        {
            continue;
        }
        let Some(a) = tags.get(i) else { break };
        if !whitespace(text(sup.end, a.start))
            || a.is_closer
            || a.name != "a"
            || a.attr("href").is_none()
            || a.attr("id").is_none()
        {
            continue;
        }
        let Some(a_close) = tags.get(i + 1) else {
            break;
        };
        let number = text(a.end, a_close.start);
        if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if !a_close.is_closer || a_close.name != "a" {
            continue;
        }
        let Some(sup_close) = tags.get(i + 2) else {
            break;
        };
        if !whitespace(text(a_close.end, sup_close.start))
            || !sup_close.is_closer
            || sup_close.name != "sup"
        {
            continue;
        }
        output.push_str(&content[at..sup.start]);
        at = sup_close.end;
        i += 3;
    }
    if at == 0 {
        return content.to_owned();
    }
    output.push_str(&content[at..]);
    output
}

fn allowed(name: &Option<String>) -> bool {
    name.as_deref()
        .is_none_or(|n| INNER.contains(&n) || WRAPPERS.contains(&n))
}

fn hidden(block: &Block) -> bool {
    block
        .attrs
        .get("metadata")
        .and_then(|m| m.get("blockVisibility"))
        == Some(&serde_json::Value::Bool(false))
}

/// `excerpt_remove_blocks()`: only text-like blocks survive.
pub async fn excerpt_remove_blocks(
    env: &Env<'_>,
    post: &Arc<Post>,
    content: &str,
) -> Result<String> {
    if !has_blocks(content) {
        return Ok(content.to_owned());
    }
    let context = context_for_post(post);
    let mut output = String::new();
    for block in parse_blocks(content) {
        if hidden(&block) || !allowed(&block.name) {
            continue;
        }
        if !block.inner_blocks.is_empty() {
            if block.name.as_deref().is_some_and(|n| WRAPPERS.contains(&n)) {
                output.push_str(&render_inner(env, &block, &context).await?);
                continue;
            }
            // Skip blocks with disallowed or nested inner blocks.
            if block.inner_blocks.iter().any(|b| {
                !b.name.as_deref().is_none_or(|n| INNER.contains(&n)) || !b.inner_blocks.is_empty()
            }) {
                continue;
            }
        }
        output.push_str(&env.render_block(&block, &context, None).await?);
    }
    Ok(output)
}

/// `_excerpt_render_inner_blocks()`.
async fn render_inner(env: &Env<'_>, block: &Block, context: &Context) -> Result<String> {
    let mut out = String::new();
    for child in &block.inner_blocks {
        if hidden(child) || !allowed(&child.name) {
            continue;
        }
        if child.inner_blocks.is_empty() {
            out.push_str(&env.render_block(child, context, None).await?);
        } else {
            out.push_str(&Box::pin(render_inner(env, child, context)).await?);
        }
    }
    Ok(out)
}
