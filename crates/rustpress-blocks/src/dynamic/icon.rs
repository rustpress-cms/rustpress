//! `core/icon`: an SVG from the core icon library.

use serde_json::{Map, Value, json};

use crate::Result;
use crate::html::{TagEditor, tags};
use crate::render::BlockCtx;

/// The file of a core icon (`<collection>/<name>`) in the icon library and whether its collection is public
/// (`_wp_register_default_icons()`: each icon of the manifest is registered in every collection it names;
/// `core-admin` is not public).
fn icon_file(includes: &std::path::Path, name: &str) -> Option<(std::path::PathBuf, bool)> {
    let (collection, key) = name.split_once('/')?;
    let manifest =
        rustpress_core::files::read(&includes.join("assets").join("icon-library-manifest.php"))?;
    let anchor = rustpress_core::formatting::cached_plain_regex(&format!(
        r"(?m)^\s*'{}'\s*=>",
        regex::escape(key)
    ));
    let start = anchor.find(&manifest)?.start();
    let rest = &manifest[start..];
    let end = rest
        .find(
            "
\t),",
        )
        .unwrap_or(rest.len());
    let entry = &rest[..end];
    let collections = entry.split("'collections'").nth(1)?;
    let collections = &collections[..collections.find(')')?];
    if !collections.contains(&format!("'{collection}'")) {
        return None;
    }
    let file = entry.split("'filePath'").nth(1)?.split('\'').nth(1)?;
    Some((
        includes.join("images").join("icon-library").join(file),
        collection != "core-admin",
    ))
}

/// `wp_is_valid_icon_name()`: `collection/icon-name`.
pub fn is_valid_icon_name(name: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
            && p.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && p.bytes()
                .last()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    matches!(name.split_once('/'), Some((collection, icon)) if part(collection) && part(icon))
}

/// `WP_Icons_Registry::get_admin_icon_name_for_dashicon()`: the `core-admin` icon of the manifest that replaces a
/// Dashicon.
pub fn admin_icon_name_for_dashicon(includes: &std::path::Path, dashicon: &str) -> Option<String> {
    let manifest =
        rustpress_core::files::read(&includes.join("assets").join("icon-library-manifest.php"))?;
    let needle = format!("'{dashicon}'");
    let mut found = None;
    for entry in manifest.split("\n\t'").skip(1) {
        let Some((name, body)) = entry.split_once("'") else {
            continue;
        };
        let body = body.split("\n\t),").next().unwrap_or(body);
        let Some(dashicons) = body.split("'dashicons'").nth(1) else {
            continue;
        };
        let dashicons = &dashicons[..dashicons.find(')').unwrap_or(dashicons.len())];
        let collections = body.split("'collections'").nth(1).unwrap_or_default();
        let collections = &collections[..collections.find(')').unwrap_or(collections.len())];
        if collections.contains("'core-admin'") && dashicons.contains(&needle) {
            // A later entry replaces an earlier one, as in the PHP array.
            found = Some(format!("core-admin/{name}"));
        }
    }
    found.filter(|name| icon_file(includes, name).is_some())
}

/// `wp_get_icon( $name, array( 'size' => $size, 'class' => $class, 'label' => $label ) )` for the icons of the core
/// manifest (core icons are not sanitized); empty when the icon is not registered.
pub fn wp_get_icon(
    includes: &std::path::Path,
    name: &str,
    size: Option<u32>,
    class: &str,
    label: &str,
) -> String {
    icon_file(includes, name)
        .and_then(|(file, _)| rustpress_core::files::read(&file))
        .and_then(|svg| get_icon(&svg, size, class, label))
        .unwrap_or_default()
}

/// `wp_get_icon()`: the size (width and height), the classes and the accessible label.
fn get_icon(svg: &str, size: Option<u32>, class: &str, label: &str) -> Option<String> {
    let tag = tags(svg, 0)
        .into_iter()
        .find(|t| !t.is_closer && t.name == "svg")?;
    let mut editor = TagEditor::from_tag(svg, tag);
    if let Some(size) = size {
        editor.set_attribute("width", &size.to_string());
        editor.set_attribute("height", &size.to_string());
    }
    for name in class.split_ascii_whitespace() {
        editor.add_class(name);
    }
    if label.is_empty() {
        editor.set_attribute("aria-hidden", "true");
        editor.set_attribute("focusable", "false");
        editor.remove_attribute("role");
        editor.remove_attribute("aria-label");
    } else {
        editor.set_attribute("role", "img");
        editor.set_attribute("aria-label", label);
        editor.remove_attribute("aria-hidden");
        editor.remove_attribute("focusable");
    }
    Some(editor.finish())
}

fn string_attr<'a>(bc: &'a BlockCtx<'_>, key: &str) -> Option<&'a str> {
    bc.raw_attrs.get(key).and_then(Value::as_str)
}

/// `render_block_core_icon()`.
pub(super) fn icon(bc: &BlockCtx<'_>) -> Result<String> {
    let Some(name) = string_attr(bc, "icon").filter(|n| !n.is_empty()) else {
        return Ok(String::new());
    };
    let Some(block_type) = bc.block_type.as_deref() else {
        return Ok(String::new());
    };
    let Some(includes) = block_type.dir.parent().and_then(std::path::Path::parent) else {
        return Ok(String::new());
    };
    let Some((file, public)) = icon_file(includes, name) else {
        return Ok(String::new());
    };
    // Icons in non-public collections are not available in the editor, so they are not rendered either.
    if !public {
        return Ok(String::new());
    }
    let style = bc.raw_attrs.get("style");
    let nested = |path: &[&str]| -> Value {
        let mut current = style;
        for key in path {
            current = current.and_then(|v| v.get(*key));
        }
        current.cloned().unwrap_or(Value::Null)
    };
    let preset = |key: &str| {
        bc.raw_attrs.contains_key(key).then(|| {
            format!(
                "var:preset|color|{}",
                string_attr(bc, key).unwrap_or_default()
            )
        })
    };

    let text = preset("textColor")
        .map(Value::from)
        .unwrap_or_else(|| nested(&["color", "text"]));
    let background = preset("backgroundColor")
        .map(Value::from)
        .unwrap_or_else(|| nested(&["color", "background"]));
    let mut border = Map::new();
    for key in ["radius", "style", "width"] {
        let value = nested(&["border", key]);
        if !value.is_null() {
            border.insert(key.into(), value);
        }
    }
    border.insert(
        "color".into(),
        preset("borderColor")
            .map(Value::from)
            .unwrap_or_else(|| nested(&["border", "color"])),
    );
    for side in ["top", "right", "bottom", "left"] {
        border.insert(side.into(), json!({ "color": nested(&["border", side, "color"]), "style": nested(&["border", side, "style"]), "width": nested(&["border", side, "width"]) }));
    }
    // Background image, size and gradient; the defaults mirror the background block support.
    let mut background_styles = Map::new();
    if let Some(Value::Object(background)) = style.and_then(|s| s.get("background")) {
        for key in [
            "backgroundImage",
            "backgroundSize",
            "backgroundPosition",
            "backgroundRepeat",
            "backgroundAttachment",
            "gradient",
        ] {
            if let Some(value) = background.get(key) {
                background_styles.insert(key.into(), value.clone());
            }
        }
    }
    let has_background_image = background_styles
        .get("backgroundImage")
        .is_some_and(|v| !crate::style_engine::is_empty(v));
    if has_background_image {
        if background_styles
            .get("backgroundSize")
            .is_none_or(Value::is_null)
        {
            background_styles.insert("backgroundSize".into(), "cover".into());
        }
        if background_styles.get("backgroundSize") == Some(&Value::from("contain"))
            && !background_styles
                .get("backgroundPosition")
                .is_some_and(|v| !crate::style_engine::is_empty(v))
        {
            background_styles.insert("backgroundPosition".into(), "50% 50%".into());
        }
    }
    let shadow = nested(&["shadow"]);
    let mut spacing = Map::new();
    if !nested(&["spacing", "padding"]).is_null() {
        spacing.insert("padding".into(), nested(&["spacing", "padding"]));
    }
    let mut dimensions = Map::new();
    for key in ["width", "minWidth", "minHeight"] {
        if !nested(&["dimensions", key]).is_null() {
            dimensions.insert(key.into(), nested(&["dimensions", key]));
        }
    }
    let styles = crate::style_engine::get_styles(
        &json!({ "color": { "text": text, "background": background }, "background": Value::Object(background_styles), "border": Value::Object(border), "shadow": shadow, "spacing": Value::Object(spacing), "dimensions": Value::Object(dimensions) }),
        false,
    );

    // Core icons are trusted: WordPress 7.2 no longer sanitizes them.
    let Some(raw) = rustpress_core::files::read(&file) else {
        return Ok(String::new());
    };
    let label = string_attr(bc, "ariaLabel").unwrap_or_default();
    let Some(mut svg) = get_icon(&raw, None, &styles.classnames, label) else {
        return Ok(String::new());
    };

    if let Some(tag) = tags(&svg, 0)
        .into_iter()
        .find(|t| !t.is_closer && t.name == "svg")
    {
        let mut editor = TagEditor::from_tag(&svg, tag);
        // Merged with the SVG's own style (`fill: none` of stroke icons); the block styles come last.
        let merge = |existing: Option<&str>, css: &str| {
            let trimmed = existing
                .unwrap_or("")
                .trim()
                .trim_end_matches(';')
                .to_owned();
            if trimmed.is_empty() {
                css.to_owned()
            } else {
                format!("{trimmed}; {css}")
            }
        };
        if !styles.css.is_empty() {
            let merged = merge(editor.get_attribute("style"), &styles.css);
            editor.set_attribute("style", &merged);
        }
        // The style engine only adds `has-background` for a gradient.
        if has_background_image {
            editor.add_class("has-background");
        }
        let flag = |key: &str| {
            bc.raw_attrs
                .get(key)
                .is_some_and(|v| v.as_bool().unwrap_or(false))
        };
        if flag("flipHorizontal") {
            editor.add_class("is-flip-horizontal");
        }
        if flag("flipVertical") {
            editor.add_class("is-flip-vertical");
        }
        let rotation = bc
            .raw_attrs
            .get("rotation")
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .unwrap_or(0);
        if rotation != 0 {
            let rotate = format!("rotate: {rotation}deg;");
            let merged = merge(editor.get_attribute("style"), &rotate);
            editor.set_attribute("style", &merged);
        }
        svg = editor.finish();
    }
    Ok(format!("<div {}>{svg}</div>", bc.wrapper_attributes(&[])))
}
