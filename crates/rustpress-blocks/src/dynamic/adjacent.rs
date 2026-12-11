//! `core/post-navigation-link`.

use rustpress_core::formatting::esc_url;
use rustpress_core::kses::kses_post;
use rustpress_db::Post;
use serde_json::{Map, Value, json};

use crate::Result;
use crate::content::the_title_for;
use crate::render::BlockCtx;

use super::global_post;

/// `get_adjacent_post()` within the same post type, by publication date (then ID).
async fn adjacent(bc: &BlockCtx<'_>, post: &Post, previous: bool) -> Result<Option<Post>> {
    let db = &bc.env.site.db;
    match db
        .adjacent_post_id(&post.post_type, &post.post_date, post.id, previous)
        .await?
    {
        Some(id) => Ok(db.post(id).await?),
        None => Ok(None),
    }
}

pub(super) async fn render(bc: &BlockCtx<'_>) -> Result<String> {
    let q = bc.env.query;
    if !q.flags.is_singular() {
        return Ok(String::new());
    }
    let kind = bc.attr_str("type").unwrap_or("next");
    if kind != "next" && kind != "previous" {
        return Ok(String::new());
    }
    let mut classes = format!("post-navigation-link-{kind}");
    if let Some(a) = bc.attr_str("textAlign") {
        classes.push_str(&format!(" has-text-align-{a}"));
    }

    let mut format = "%link".to_owned();
    let site = bc.env.site;
    let mut link = if kind == "next" {
        site.trx("Next", "label for next post link")
    } else {
        site.trx("Previous", "label for previous post link")
    };
    let mut label = String::new();
    if let Some(l) = bc.attr_str("label").filter(|l| !l.is_empty()) {
        label = l.to_owned();
        link = kses_post(&label);
    }
    let show_title = bc.attr_bool("showTitle");
    let link_label = bc
        .attrs
        .get("linkLabel")
        .is_some_and(|v| !crate::style_engine::is_empty(v));
    if show_title {
        if !link_label {
            if !label.is_empty() {
                format =
                    format!("<span class=\"post-navigation-link__label\">{label}</span> %link");
            }
            link = "%title".to_owned();
        } else if !label.is_empty() {
            link = format!(
                "<span class=\"post-navigation-link__label\">{label}</span> <span class=\"post-navigation-link__title\">%title</span>"
            );
        } else {
            let label = if kind == "next" {
                site.trx("Next:", "label before the title of the next post")
            } else {
                site.trx("Previous:", "label before the title of the previous post")
            };
            link = format!(
                "<span class=\"post-navigation-link__label\">{label}</span> <span class=\"post-navigation-link__title\">%title</span>"
            );
        }
    }
    if let Some(arrow) = bc.attr_str("arrow").filter(|a| *a != "none") {
        let glyph = match (arrow, kind) {
            ("arrow", "next") => Some("→"),
            ("arrow", _) => Some("←"),
            ("chevron", "next") => Some("»"),
            ("chevron", _) => Some("«"),
            _ => None,
        };
        if let Some(glyph) = glyph {
            format = if kind == "next" {
                format!(
                    "%link<span class=\"wp-block-post-navigation-link__arrow-next is-arrow-{arrow}\" aria-hidden=\"true\">{glyph}</span>"
                )
            } else {
                format!(
                    "<span class=\"wp-block-post-navigation-link__arrow-previous is-arrow-{arrow}\" aria-hidden=\"true\">{glyph}</span>%link"
                )
            };
        }
    }

    let Some(post) = global_post(bc).await? else {
        return Ok(String::new());
    };
    let content = match adjacent(bc, &post, kind == "previous").await? {
        None => String::new(),
        Some(other) => {
            let title = if other.post_title.is_empty() {
                if kind == "next" {
                    site.tr("Next Post")
                } else {
                    site.tr("Previous Post")
                }
            } else {
                the_title_for(
                    site,
                    &Post {
                        post_password: String::new(),
                        ..other.clone()
                    },
                )
            };
            let inlink = link.replace("%title", &title);
            let permalink = bc.env.site.permalink(&other).await?;
            let rel = if kind == "next" { "next" } else { "prev" };
            let anchor = format!(
                "<a href=\"{}\" rel=\"{rel}\">{inlink}</a>",
                esc_url(&permalink)
            );
            format.replace("%link", &anchor)
        }
    };
    // The block skips the serialization of these supports, so an empty wrapper (no adjacent post) has no styles.
    let (support_class, support_style) = if content.is_empty() {
        (String::new(), String::new())
    } else {
        support_styles(bc)
    };
    if !support_class.is_empty() {
        classes.push(' ');
        classes.push_str(&support_class);
    }
    let wrapper = bc.wrapper_attributes(&[("class", classes), ("style", support_style)]);
    Ok(format!("<div {wrapper}>{content}</div>"))
}

/// `block_core_post_navigation_link_get_support_styles()` (7.2): the background, border, dimensions, shadow and
/// spacing classes and inline styles the block supports would serialize.
fn support_styles(bc: &BlockCtx<'_>) -> (String, String) {
    let null = Value::Null;
    let style = bc.attrs.get("style").unwrap_or(&null);
    let get = |path: &[&str]| -> Value {
        crate::style_engine::path_get(style, path)
            .cloned()
            .unwrap_or(Value::Null)
    };
    // `is_numeric()`: unitless numbers of the original implementation get `px`.
    let px = |value: Value| match &value {
        Value::Number(n) => Value::from(format!("{n}px")),
        Value::String(s) if is_numeric(s) => Value::from(format!("{s}px")),
        _ => value,
    };
    let mut border = Map::new();
    if !get(&["border", "radius"]).is_null() {
        border.insert("radius".into(), px(get(&["border", "radius"])));
    }
    if !get(&["border", "width"]).is_null() {
        border.insert("width".into(), px(get(&["border", "width"])));
    }
    if !get(&["border", "style"]).is_null() {
        border.insert("style".into(), get(&["border", "style"]));
    }
    border.insert(
        "color".into(),
        match bc.attrs.get("borderColor").filter(|v| !v.is_null()) {
            Some(color) => Value::from(format!(
                "var:preset|color|{}",
                color
                    .as_str()
                    .map_or_else(|| color.to_string(), str::to_owned)
            )),
            None => get(&["border", "color"]),
        },
    );
    for side in ["top", "right", "bottom", "left"] {
        border.insert(
            side.into(),
            json!({
                "width": get(&["border", side, "width"]),
                "color": get(&["border", side, "color"]),
                "style": get(&["border", side, "style"]),
            }),
        );
    }
    let mut background = Map::new();
    for key in [
        "backgroundImage",
        "backgroundSize",
        "backgroundPosition",
        "backgroundRepeat",
        "backgroundAttachment",
        "gradient",
    ] {
        background.insert(key.into(), get(&["background", key]));
    }
    let has_image = !crate::style_engine::is_empty(&background["backgroundImage"]);
    if has_image {
        if background["backgroundSize"].is_null() {
            background.insert("backgroundSize".into(), "cover".into());
        }
        if background["backgroundSize"] == "contain"
            && crate::style_engine::is_empty(&background["backgroundPosition"])
        {
            background.insert("backgroundPosition".into(), "50% 50%".into());
        }
    }
    let styles = crate::style_engine::get_styles(
        &json!({
            "background": Value::Object(background),
            "border": Value::Object(border),
            "dimensions": {
                "minHeight": get(&["dimensions", "minHeight"]),
                "minWidth": get(&["dimensions", "minWidth"]),
            },
            "shadow": get(&["shadow"]),
            "spacing": {
                "margin": get(&["spacing", "margin"]),
                "padding": get(&["spacing", "padding"]),
            },
        }),
        false,
    );
    let mut class_names = styles.classnames;
    // The style engine adds `has-background` only for a gradient; the background support also for an image.
    if has_image && !class_names.split(' ').any(|c| c == "has-background") {
        class_names = format!("{class_names} has-background").trim().to_owned();
    }
    (class_names, styles.css)
}

/// `is_numeric()` of a string (leading and trailing whitespace allowed, as in PHP 8).
fn is_numeric(text: &str) -> bool {
    let t = text.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let t = t.strip_prefix(['+', '-']).unwrap_or(t);
    let (mantissa, exponent) = match t.find(['e', 'E']) {
        Some(i) => (&t[..i], Some(&t[i + 1..])),
        None => (t, None),
    };
    let (int, frac) = match mantissa.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (mantissa, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    digits(int)
        && frac.is_none_or(digits)
        && (!int.is_empty() || frac.is_some_and(|f| !f.is_empty()))
        && exponent.is_none_or(|e| {
            let e = e.strip_prefix(['+', '-']).unwrap_or(e);
            !e.is_empty() && digits(e)
        })
}
