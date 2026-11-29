//! Block bindings: `WP_Block::process_block_bindings()` and `WP_Block::replace_html()` of `class-wp-block.php`, with
//! the sources of WordPress itself (`wp-includes/block-bindings/`): `core/pattern-overrides`, `core/post-data`,
//! `core/term-data` and `core/post-meta`. Sources of plugins (`register_block_bindings_source()`) are not known, so a
//! binding to one leaves the attribute as it is, as for a source that is not registered.

use serde_json::{Map, Value};

use rustpress_core::formatting::{esc_attr, esc_html, esc_url};

use crate::Result;
use crate::env::{Context, Env};
use crate::html::{self, TagEditor};
use crate::registry::BlockType;

/// `get_block_bindings_supported_attributes()`.
pub fn supported_attributes(block_name: &str) -> &'static [&'static str] {
    match block_name {
        "core/paragraph" | "core/heading" | "core/list-item" => &["content"],
        "core/image" => &["id", "url", "title", "alt", "caption"],
        "core/button" => &["url", "text", "linkTarget", "rel"],
        "core/post-date" => &["datetime"],
        "core/navigation-link" | "core/navigation-submenu" => &["url"],
        _ => &[],
    }
}

/// `uses_context` of the sources (`register_block_bindings_source()`); `None` for a source that is not registered.
fn source_context(source: &str) -> Option<&'static [&'static str]> {
    match source {
        "core/pattern-overrides" => Some(&["pattern/overrides"]),
        "core/post-data" | "core/post-meta" => Some(&["postId", "postType"]),
        "core/term-data" => Some(&["termId", "taxonomy"]),
        _ => None,
    }
}

/// What a bound block renders with: its attributes, the context the sources added, the block's name.
pub struct Bound<'a> {
    pub name: &'a str,
    pub attrs: &'a Map<String, Value>,
    pub context: &'a Context,
}

/// `WP_Block::process_block_bindings()`: the computed attributes, in the order PHP builds the array (an expanded
/// `__default` binding first puts `metadata`). The context the sources use is added to `context`.
pub async fn process(
    env: &Env<'_>,
    name: &str,
    attrs: &Map<String, Value>,
    available: &Context,
    context: &mut Context,
) -> Result<Vec<(String, Value)>> {
    let mut computed = Vec::new();
    let supported = supported_attributes(name);
    let Some(Value::Object(bindings)) = attrs.get("metadata").and_then(|m| m.get("bindings"))
    else {
        return Ok(computed);
    };
    if supported.is_empty() || bindings.is_empty() {
        return Ok(computed);
    }
    let mut bindings = bindings.clone();
    if bindings
        .get("__default")
        .and_then(|d| d.get("source"))
        .and_then(Value::as_str)
        == Some("core/pattern-overrides")
    {
        // Every supported attribute, keeping the bindings to other sources; `__default` goes.
        let mut updated = Map::new();
        for attribute in supported {
            let binding = bindings
                .get(*attribute)
                .cloned()
                .unwrap_or_else(|| serde_json::json!({ "source": "core/pattern-overrides" }));
            updated.insert((*attribute).to_owned(), binding);
        }
        bindings = updated;
        let mut metadata = attrs
            .get("metadata")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        metadata.insert("bindings".into(), Value::Object(bindings.clone()));
        computed.push(("metadata".to_owned(), Value::Object(metadata)));
    }
    for (attribute, binding) in &bindings {
        if !supported.contains(&attribute.as_str()) {
            continue;
        }
        let Some(source) = binding.get("source").and_then(Value::as_str) else {
            continue;
        };
        let Some(uses_context) = source_context(source) else {
            continue;
        };
        for key in uses_context {
            if let Some(value) = available.values.get(*key) {
                context.values.insert((*key).to_owned(), value.clone());
            }
        }
        let args = match binding.get("args") {
            Some(Value::Object(args)) if !args.is_empty() => args.clone(),
            _ => Map::new(),
        };
        let bound = Bound {
            name,
            attrs,
            context,
        };
        let value = match source {
            "core/pattern-overrides" => pattern_overrides(&bound, attribute),
            "core/post-data" => post_data(env, &bound, &args).await?,
            "core/term-data" => term_data(env, &bound, &args).await?,
            "core/post-meta" => post_meta(env, &bound, &args).await?,
            _ => None,
        };
        if let Some(value) = value {
            computed.push((attribute.clone(), value));
        }
    }
    Ok(computed)
}

/// PHP's `empty()` of a value.
fn is_empty(value: Option<&Value>) -> bool {
    crate::style_engine::is_empty(value.unwrap_or(&Value::Null))
}

/// `_block_bindings_pattern_overrides_get_value()`.
fn pattern_overrides(bound: &Bound<'_>, attribute: &str) -> Option<Value> {
    let name = bound.attrs.get("metadata").and_then(|m| m.get("name"));
    if is_empty(name) {
        return None;
    }
    // `_wp_array_get()` with the name as a key: a number names the key of its string form.
    let key = match name? {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    bound
        .context
        .values
        .get("pattern/overrides")
        .and_then(|o| o.get(&key))
        .and_then(|o| o.get(attribute))
        .filter(|v| !v.is_null())
        .cloned()
}

/// The post of `id` when the viewer may see its data: `is_post_publicly_viewable()` or `current_user_can(
/// 'read_post' )`, and no password required.
async fn readable_post(env: &Env<'_>, id: u64) -> Result<Option<rustpress_db::Post>> {
    let Some(post) = env.site.db.post(id).await? else {
        return Ok(None);
    };
    let viewable = env.site.publicly_viewable(&post).await?;
    let can_read = env.query.viewer.as_ref().is_some_and(|viewer| {
        if post.post_status == "private" {
            viewer.can_read_post(&post)
        } else {
            // `read_post` of a draft, a pending or a scheduled post maps to `edit_post`.
            viewer.can("edit_others_posts")
                || post.post_author == viewer.id && viewer.can("edit_posts")
        }
    });
    if !viewable && !can_read || crate::content::post_password_required(&post) {
        return Ok(None);
    }
    Ok(Some(post))
}

/// The post's date and its modified date as timestamps and `c` (`get_the_date()`, `get_the_modified_date()`), or
/// `None` while a plugin's filter makes them `false`.
async fn post_dates(
    env: &Env<'_>,
    post: &rustpress_db::Post,
) -> Result<Option<((i64, String), (i64, String))>> {
    let site = env.site;
    if site.plugins.hides_date(site, post).await? {
        return Ok(None);
    }
    let stamp = |datetime: &str| site.timezone.local_timestamp(datetime).unwrap_or(0);
    let (date, modified) = (stamp(&post.post_date), stamp(&post.post_modified));
    Ok(Some((
        (date, site.date("c", date)),
        (modified, site.date("c", modified)),
    )))
}

/// `_block_bindings_post_data_get_value()`.
async fn post_data(
    env: &Env<'_>,
    bound: &Bound<'_>,
    args: &Map<String, Value>,
) -> Result<Option<Value>> {
    let field = if is_empty(args.get("field")) {
        // `key`, the name of the argument in the Gutenberg plugin.
        if is_empty(args.get("key")) {
            return Ok(None);
        }
        args.get("key")
    } else {
        args.get("field")
    };
    let field = field.and_then(Value::as_str).unwrap_or_default();
    let post_id = if matches!(
        bound.name,
        "core/navigation-link" | "core/navigation-submenu"
    ) {
        bound.attrs.get("id")
    } else {
        bound.context.values.get("postId")
    };
    let Some(post_id) = post_id.and_then(as_id).filter(|id| *id != 0) else {
        return Ok(None);
    };
    let Some(post) = readable_post(env, post_id).await? else {
        return Ok(None);
    };
    Ok(match field {
        "date" => Some(Value::String(match post_dates(env, &post).await? {
            Some(((_, date), _)) => esc_attr(&date),
            None => String::new(),
        })),
        "modified" => Some(Value::String(match post_dates(env, &post).await? {
            // Only a modified date later than the date of publishing.
            Some(((date, _), (modified, text))) if modified > date => esc_attr(&text),
            _ => String::new(),
        })),
        "link" => Some(Value::String(esc_url(&env.site.permalink(&post).await?))),
        _ => None,
    })
}

/// An id of the context or of an attribute: a number, or a string of digits (`(int)` in the sources' queries).
fn as_id(value: &Value) -> Option<u64> {
    match value {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// `_block_bindings_term_data_get_value()`.
async fn term_data(
    env: &Env<'_>,
    bound: &Bound<'_>,
    args: &Map<String, Value>,
) -> Result<Option<Value>> {
    if is_empty(args.get("field")) {
        return Ok(None);
    }
    let field = args
        .get("field")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (term_id, taxonomy) = if matches!(
        bound.name,
        "core/navigation-link" | "core/navigation-submenu"
    ) {
        let kind = bound
            .attrs
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        (
            bound.attrs.get("id"),
            if kind == "tag" { "post_tag" } else { kind }.to_owned(),
        )
    } else {
        (
            bound.context.values.get("termId"),
            bound
                .context
                .values
                .get("taxonomy")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        )
    };
    let Some(term_id) = term_id.and_then(as_id).filter(|id| *id != 0) else {
        return Ok(None);
    };
    if taxonomy.is_empty() || taxonomy == "0" {
        return Ok(None);
    }
    let Some(term) = env.site.db.term_by_id(Some(&taxonomy), term_id).await? else {
        return Ok(None);
    };
    let queryable = match taxonomy.as_str() {
        "category" | "post_tag" | "post_format" => true,
        other => env
            .site
            .types
            .taxonomies
            .iter()
            .any(|t| t.name == other && t.queryable),
    };
    if !queryable && !env.query.viewer.as_ref().is_some_and(|v| v.can("read")) {
        return Ok(None);
    }
    let text = |s: &str| Some(Value::String(esc_html(s)));
    Ok(match field {
        "id" => text(&term_id.to_string()),
        "name" => text(&term.name),
        "link" => Some(Value::String(esc_url(&env.site.term_link(&term).await?))),
        "slug" => text(&term.slug),
        "description" => Some(Value::String(rustpress_core::kses::kses_post(
            &term.description,
        ))),
        "parent" => text(&term.parent.to_string()),
        "count" => text(&term.count.to_string()),
        _ => None,
    })
}

/// `_block_bindings_post_meta_get_value()`: only meta registered with `show_in_rest` (by a native module, or the
/// core's `footnotes`) and not protected.
async fn post_meta(
    env: &Env<'_>,
    bound: &Bound<'_>,
    args: &Map<String, Value>,
) -> Result<Option<Value>> {
    if is_empty(args.get("key")) {
        return Ok(None);
    }
    let key = match args.get("key") {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => return Ok(None),
    };
    let post_id = bound.context.values.get("postId");
    if is_empty(post_id) {
        return Ok(None);
    }
    let Some(post_id) = post_id.and_then(as_id) else {
        return Ok(None);
    };
    let Some(post) = readable_post(env, post_id).await? else {
        return Ok(None);
    };
    // `is_protected_meta()`: keys that start with `_`.
    if key.starts_with('_') {
        return Ok(None);
    }
    let post_type = bound
        .context
        .values
        .get("postType")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let registered = env
        .site
        .plugins
        .registered_post_meta(post_type)
        .iter()
        .any(|m| m.key == key)
        // `register_post_meta( $post_type, 'footnotes', ... )` for the types with the editor, revisions and custom
        // fields.
        || key == "footnotes" && matches!(post_type, "post" | "page");
    if !registered {
        return Ok(None);
    }
    let value = env
        .site
        .db
        .post_meta(post.id)
        .await?
        .into_iter()
        .find(|m| m.meta_key.as_deref() == Some(key.as_str()))
        .and_then(|m| m.meta_value)
        .unwrap_or_default();
    Ok(Some(Value::String(value)))
}

/// A computed value as PHP would hand it to the HTML: strings as they are, numbers in their string form.
fn as_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) | Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// `WP_Block::replace_html()`: puts one computed attribute into the block's saved HTML, by the `source` of the
/// attribute in block.json. `inner_offsets` are the byte offsets where the rendered inner blocks begin.
pub fn replace_html(
    block_type: &BlockType,
    content: &str,
    attribute: &str,
    value: &Value,
    inner_offsets: &[usize],
) -> String {
    let Some(definition) = block_type.attributes.get(attribute) else {
        return content.to_owned();
    };
    let selector = definition
        .get("selector")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match definition.get("source").and_then(Value::as_str) {
        Some("html" | "rich-text") => {
            let tags = html::tags(content, 0);
            let Some(first) = tags.iter().position(|t| !t.is_closer) else {
                return content.to_owned();
            };
            for selector in selector.split(',') {
                // The first tag itself, or the next start tag of that name.
                let found = if tags[first].name.eq_ignore_ascii_case(selector) {
                    Some(first)
                } else {
                    tags[first + 1..]
                        .iter()
                        .position(|t| !t.is_closer && t.name.eq_ignore_ascii_case(selector))
                        .map(|i| first + 1 + i)
                };
                if let Some(index) = found {
                    let rich_text = rustpress_core::kses::kses_post(&as_text(value));
                    return replace_rich_text(content, &tags, index, &rich_text, inner_offsets)
                        .unwrap_or_else(|| content.to_owned());
                }
            }
            content.to_owned()
        }
        Some("attribute") => {
            let Some(tag) = html::tags(content, 0)
                .into_iter()
                .find(|t| !t.is_closer && t.name.eq_ignore_ascii_case(selector))
            else {
                return content.to_owned();
            };
            let name = definition
                .get("attribute")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let mut editor = TagEditor::from_tag(content, tag);
            match value {
                Value::Bool(true) => editor.set_boolean_attribute(name),
                Value::Bool(false) => editor.remove_attribute(name),
                other => editor.set_attribute(name, &as_text(other)),
            }
            editor.finish()
        }
        _ => content.to_owned(),
    }
}

/// `replace_rich_text()` of the bindings processor: the contents between the start tag at `index` and its matching
/// end tag, up to the first inner block inside it, become `rich_text`. `None` when there is no matching end tag.
fn replace_rich_text(
    content: &str,
    tags: &[html::Tag],
    index: usize,
    rich_text: &str,
    inner_offsets: &[usize],
) -> Option<String> {
    let opener = &tags[index];
    if html::is_void(&opener.name) {
        return None;
    }
    let start = opener.end;
    let mut depth = 0usize;
    let mut end = None;
    for tag in &tags[index + 1..] {
        if tag.is_closer {
            if depth == 0 {
                if tag.name == opener.name {
                    end = Some(tag.start);
                }
                break;
            }
            depth -= 1;
        } else if !html::is_void(&tag.name) {
            depth += 1;
        }
    }
    let mut end = end?;
    if let Some(offset) = inner_offsets.iter().find(|o| **o >= start && **o < end) {
        end = *offset;
    }
    let mut out = String::with_capacity(content.len() + rich_text.len());
    out.push_str(&content[..start]);
    out.push_str(rich_text);
    out.push_str(&content[end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_type(attributes: Value) -> BlockType {
        BlockType {
            name: "core/test".into(),
            attributes: attributes.as_object().cloned().unwrap_or_default(),
            supports: Value::Null,
            uses_context: Vec::new(),
            provides_context: Map::new(),
            selectors: Value::Null,
            dir: Default::default(),
            has_style: false,
            styles: Vec::new(),
        }
    }

    #[test]
    fn rich_text_replaces_the_contents_of_the_selector() {
        let heading = block_type(serde_json::json!({
            "content": { "type": "rich-text", "source": "rich-text", "selector": "h1,h2,h3,h4,h5,h6" }
        }));
        let html = "\n<h2 class=\"wp-block-heading\">Old <em>title</em></h2>\n";
        assert_eq!(
            replace_html(
                &heading,
                html,
                "content",
                &Value::String("New <strong>one</strong><script>x</script>".into()),
                &[]
            ),
            "\n<h2 class=\"wp-block-heading\">New <strong>one</strong>x</h2>\n"
        );
        let list_item = block_type(serde_json::json!({
            "content": { "type": "rich-text", "source": "rich-text", "selector": "li" }
        }));
        // A nested list (an inner block) stays.
        let html = "<li>Item<ul class=\"wp-block-list\"><li>Inner</li></ul></li>";
        assert_eq!(
            replace_html(
                &list_item,
                html,
                "content",
                &Value::String("Bound".into()),
                &[8]
            ),
            "<li>Bound<ul class=\"wp-block-list\"><li>Inner</li></ul></li>"
        );
    }

    #[test]
    fn attributes_are_set_on_the_first_tag_of_the_selector() {
        let button = block_type(serde_json::json!({
            "url": { "type": "string", "source": "attribute", "selector": "a", "attribute": "href" },
            "linkTarget": { "type": "string", "source": "attribute", "selector": "a", "attribute": "target" }
        }));
        let html = "<div class=\"wp-block-button\"><a class=\"wp-block-button__link\" href=\"/old\">Go</a></div>";
        let html = replace_html(
            &button,
            html,
            "url",
            &Value::String("https://example.com/new".into()),
            &[],
        );
        let html = replace_html(
            &button,
            &html,
            "linkTarget",
            &Value::String("_blank".into()),
            &[],
        );
        assert_eq!(
            html,
            "<div class=\"wp-block-button\"><a target=\"_blank\" class=\"wp-block-button__link\" href=\"https://example.com/new\">Go</a></div>"
        );
        // An attribute without a source in block.json is not in the HTML.
        assert_eq!(
            replace_html(&button, "<a>x</a>", "id", &Value::from(3), &[]),
            "<a>x</a>"
        );
    }
}
