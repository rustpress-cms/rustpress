//! `block-supports/states.php` and `block-supports/block-visibility.php`: the styles of a block for pseudo-states
//! (`style[':hover']`) and viewports (`style['@mobile']`), and hiding a block.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::env::Env;
use crate::html::{TagEditor, tags};
use crate::registry::BlockType;
use crate::style_engine::get_styles;

type Declarations = Vec<(String, String)>;

/// `WP_Theme_JSON::ELEMENTS`.
const ELEMENTS: [(&str, &str); 13] = [
    ("link", "a:where(:not(.wp-element-button))"),
    ("heading", "h1, h2, h3, h4, h5, h6"),
    ("h1", "h1"),
    ("h2", "h2"),
    ("h3", "h3"),
    ("h4", "h4"),
    ("h5", "h5"),
    ("h6", "h6"),
    ("button", ".wp-element-button, .wp-block-button__link"),
    (
        "caption",
        ".wp-element-caption, .wp-block-audio figcaption, .wp-block-embed figcaption, .wp-block-gallery figcaption, .wp-block-image figcaption, .wp-block-table figcaption, .wp-block-video figcaption",
    ),
    ("cite", "cite"),
    (
        "textInput",
        "textarea, input:where([type=email],[type=number],[type=password],[type=search],[type=text],[type=tel],[type=url])",
    ),
    ("select", "select"),
];

/// `WP_Theme_JSON::VALID_BLOCK_PSEUDO_SELECTORS`.
pub(crate) fn block_pseudo_states(block_name: &str) -> &'static [&'static str] {
    match block_name {
        "core/button" | "core/navigation-link" => {
            &[":hover", ":focus", ":focus-visible", ":active"]
        }
        _ => &[],
    }
}

/// `WP_Theme_JSON::VALID_ELEMENT_PSEUDO_SELECTORS`.
fn element_pseudo_states(element: &str) -> &'static [&'static str] {
    match element {
        "link" | "button" => &[
            ":link",
            ":any-link",
            ":visited",
            ":hover",
            ":focus",
            ":focus-visible",
            ":active",
        ],
        _ => &[],
    }
}

/// `get_viewport_breakpoint_value_in_pixels()`: `None` for anything but a length in `px`, `em` or `rem`.
fn breakpoint_pixels(value: &str) -> Option<f64> {
    let value = value.trim();
    let (number, factor) = match (
        value.strip_suffix("rem"),
        value.strip_suffix("em"),
        value.strip_suffix("px"),
    ) {
        (Some(number), _, _) => (number, 16.0),
        (_, Some(number), _) => (number, 16.0),
        (_, _, Some(number)) => (number, 1.0),
        _ => return None,
    };
    let valid = match number.split_once('.') {
        Some((whole, fraction)) => {
            whole.bytes().all(|b| b.is_ascii_digit())
                && !fraction.is_empty()
                && fraction.bytes().all(|b| b.is_ascii_digit())
        }
        None => !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()),
    };
    valid.then(|| number.parse::<f64>().unwrap_or(0.0) * factor)
}

/// `WP_Theme_JSON::sanitize_viewport_settings()`: the mobile and the tablet breakpoint.
fn viewport_breakpoints(settings: Option<&Value>) -> (Option<String>, Option<String>) {
    let defaults = (Some("480px".to_owned()), Some("782px".to_owned()));
    let Some(settings) = settings.and_then(Value::as_object) else {
        return defaults;
    };
    let read = |key: &str| {
        settings
            .get(key)
            .and_then(Value::as_str)
            .and_then(|value| Some((value.trim().to_owned(), breakpoint_pixels(value)?)))
    };
    match (read("mobile"), read("tablet")) {
        (None, None) => defaults,
        (Some((mobile, _)), None) => (Some(mobile), None),
        (None, Some((tablet, _))) => (None, Some(tablet)),
        (Some((mobile, low)), Some((tablet, high))) => {
            (Some(mobile), (low < high).then_some(tablet))
        }
    }
}

/// `WP_Theme_JSON::get_viewport_media_queries()`.
pub fn viewport_media_queries(
    settings: Option<&Value>,
    include_desktop: bool,
) -> Vec<(&'static str, String)> {
    let (mobile, tablet) = viewport_breakpoints(settings);
    let mut queries = Vec::new();
    if let Some(mobile) = &mobile {
        queries.push(("@mobile", format!("@media (width <= {mobile})")));
    }
    if let Some(tablet) = &tablet {
        queries.push((
            "@tablet",
            match &mobile {
                Some(mobile) => format!("@media ({mobile} < width <= {tablet})"),
                None => format!("@media (width <= {tablet})"),
            },
        ));
    }
    if include_desktop && let Some(desktop) = tablet.as_ref().or(mobile.as_ref()) {
        queries.push(("@desktop", format!("@media (width > {desktop})")));
    }
    queries
}

/// `wp_render_block_visibility_support()`.
pub fn render_visibility_support(
    env: &Env<'_>,
    bt: &BlockType,
    attrs: &Map<String, Value>,
    content: String,
) -> String {
    let visibility = attrs.get("metadata").and_then(|m| m.get("blockVisibility"));
    if visibility == Some(&Value::Bool(false)) {
        return String::new();
    }
    if !bt.has_support(&["visibility"], true) {
        return content;
    }
    let Some(viewports) = visibility
        .and_then(|v| v.get("viewport"))
        .and_then(Value::as_object)
        .filter(|v| !v.is_empty())
    else {
        return content;
    };
    let queries = viewport_media_queries(env.theme.global_settings().get("viewport"), true);
    let mut hidden: Vec<(&str, &str)> = Vec::new();
    for (size, visible) in viewports {
        if *visible == Value::Bool(false)
            && let Some((state, query)) = queries
                .iter()
                .find(|(state, _)| state.trim_start_matches('@') == size)
        {
            hidden.push((state.trim_start_matches('@'), query));
        }
    }
    if hidden.is_empty() {
        return content;
    }
    hidden.sort();
    let classes: Vec<String> = hidden
        .iter()
        .map(|(size, _)| format!("wp-block-hidden-{size}"))
        .collect();
    env.with_state(|s| {
        for (class, (_, query)) in classes.iter().zip(&hidden) {
            s.block_supports_css.add(
                &format!(".{class}"),
                &[("display".to_owned(), "none !important".to_owned())],
                Some(query),
            );
        }
    });
    let Some(mut editor) = TagEditor::first(&content) else {
        return content;
    };
    editor.add_class(&classes.join(" "));
    let mut html = editor.finish();
    // `wp_get_loading_optimization_attributes()` must not count these images.
    let mut from = 0;
    while let Some(img) = tags(&html, from)
        .into_iter()
        .find(|t| !t.is_closer && t.name == "img")
    {
        let mut editor = TagEditor::from_tag(&html, img);
        editor.set_attribute("fetchpriority", "auto");
        let (start, _, tag) = editor.tag_replacement();
        from = start + tag.len();
        html = editor.finish();
    }
    html
}

/// `wp_normalize_state_preset_vars()`.
fn normalize_preset_vars(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), normalize_preset_vars(v)))
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.iter().map(normalize_preset_vars).collect()),
        Value::String(text) if text.starts_with("var:preset|") => {
            let mut parts: Vec<String> =
                text["var:".len()..].split('|').map(str::to_owned).collect();
            // 7.2: the slug is kebab-cased like the custom property of the preset.
            if parts.len() == 3 {
                parts[2] = crate::style_engine::to_kebab_case(&parts[2]);
            }
            Value::String(format!("var(--wp--{})", parts.join("--")))
        }
        other => other.clone(),
    }
}

/// `empty()` of a state: anything but a non-empty array.
fn state_map(value: Option<&Value>) -> Option<&Map<String, Value>> {
    value
        .and_then(Value::as_object)
        .filter(|map| !map.is_empty())
}

/// `wp_split_selector_list()`: commas inside parentheses do not separate.
fn split_selector_list(selector: &str) -> Vec<String> {
    let mut selectors = Vec::new();
    let mut current = String::new();
    let mut depth = 0;
    for c in selector.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ',' if depth == 0 => {
                selectors.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    selectors.push(current);
    selectors
}

/// `wp_get_state_selector_ancestor()` (7.2): the ancestor part of a selector that starts with the class of
/// another block (`.wp-block-buttons .wp-block-button__link`), kept in front of the instance class.
fn selector_ancestor<'a>(selector: &'a str, block_name: Option<&str>) -> &'a str {
    static LEADING_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\.(wp-block-[-_a-zA-Z0-9]+)").expect("the pattern is valid")
    });
    let Some(block_name) = block_name.filter(|n| !n.is_empty()) else {
        return "";
    };
    let Some(leading) = LEADING_BLOCK.captures(selector) else {
        return "";
    };
    let default_class = format!(
        "wp-block-{}",
        block_name
            .strip_prefix("core/")
            .unwrap_or(block_name)
            .replace('/', "-")
    );
    if leading[1] == default_class {
        return "";
    }
    const COMBINATORS: &[u8] = b" \t\n\r\x0c>+~";
    let bytes = selector.as_bytes();
    let mut ancestor_length = 0;
    let mut next_compound = Vec::new();
    let mut depth = 0;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'(' || c == b'[' {
            depth += 1;
        } else if (c == b')' || c == b']') && depth > 0 {
            depth -= 1;
        } else if depth == 0 && COMBINATORS.contains(&c) {
            if ancestor_length != 0 {
                break;
            }
            ancestor_length = i + bytes[i..]
                .iter()
                .take_while(|b| COMBINATORS.contains(b))
                .count();
            i = ancestor_length;
            continue;
        } else if depth == 0 && ancestor_length != 0 {
            next_compound.push(c);
        }
        i += 1;
    }
    let next_compound = String::from_utf8_lossy(&next_compound);
    if next_compound.is_empty() || next_compound.contains(".wp-block-") {
        return "";
    }
    &selector[..ancestor_length]
}

/// `wp_build_state_selector()`.
fn build_state_selector(
    base: &str,
    block_selector: Option<&str>,
    state: &str,
    block_name: Option<&str>,
) -> String {
    static LEADING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([.#]?[-_a-zA-Z0-9]+|\[[^\]]+\])").expect("the pattern is valid")
    });
    let Some(block_selector) = block_selector.filter(|s| !s.trim().is_empty()) else {
        return format!("{base}{state}");
    };
    let scoped: Vec<String> = split_selector_list(block_selector)
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|selector| {
            let ancestor = selector_ancestor(selector, block_name);
            let selector = &selector[ancestor.len()..];
            match LEADING.find(selector) {
                Some(leading) => format!("{ancestor}{base}{}{state}", &selector[leading.end()..]),
                None => format!("{ancestor}{base}{state}"),
            }
        })
        .collect();
    if scoped.is_empty() {
        format!("{base}{state}")
    } else {
        scoped.join(", ")
    }
}

/// `wp_add_state_style_group()`.
fn add_group(groups: &mut Vec<(Option<String>, Value)>, selector: Option<&str>, style: Value) {
    let key = selector.unwrap_or_default();
    match groups
        .iter_mut()
        .find(|(s, _)| s.as_deref().unwrap_or_default() == key)
    {
        Some((_, group)) => crate::interactivity::merge(group, style),
        None => groups.push((selector.map(str::to_owned), style)),
    }
}

/// `wp_get_state_style_groups()`.
fn style_groups(
    state_style: &Map<String, Value>,
    selectors: &Value,
) -> Vec<(Option<String>, Value)> {
    let root = selectors.get("root").and_then(Value::as_str);
    let mut groups = Vec::new();
    for (feature, styles) in state_style {
        match selectors.get(feature) {
            Some(Value::String(selector)) => {
                add_group(
                    &mut groups,
                    Some(selector),
                    json!({ feature.as_str(): styles }),
                );
            }
            Some(Value::Object(feature_selectors)) if styles.is_object() => {
                let mut remaining = styles.as_object().cloned().unwrap_or_default();
                for (subfeature, selector) in feature_selectors {
                    let Some(selector) = selector.as_str().filter(|_| subfeature != "root") else {
                        continue;
                    };
                    let Some(value) = styles.get(subfeature) else {
                        continue;
                    };
                    add_group(
                        &mut groups,
                        Some(selector),
                        json!({ feature.as_str(): { subfeature.as_str(): value } }),
                    );
                    remaining.remove(subfeature);
                }
                if !remaining.is_empty() {
                    let selector = feature_selectors
                        .get("root")
                        .and_then(Value::as_str)
                        .or(root);
                    add_group(
                        &mut groups,
                        selector,
                        json!({ feature.as_str(): remaining }),
                    );
                }
            }
            _ => add_group(&mut groups, root, json!({ feature.as_str(): styles })),
        }
    }
    groups
}

/// One entry of `$css_rules`.
struct Rule {
    state: String,
    selector: Option<String>,
    declarations: Declarations,
    rules_group: Option<String>,
}

/// PHP's `empty()` of a JSON value.
fn php_empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => !b,
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
        Some(Value::String(s)) => s.is_empty() || s == "0",
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
    }
}

/// `$style[ $a ][ $b ] ?? null`.
fn nested<'a>(style: &'a Value, a: &str, b: &str) -> Option<&'a Value> {
    style.get(a).and_then(|v| v.get(b))
}

/// `wp_merge_state_style_objects()`.
fn merge_style_objects(target: &Value, source: &Value) -> Value {
    let mut merged = target.as_object().cloned().unwrap_or_default();
    if let Some(source) = source.as_object() {
        for (key, value) in source {
            let next = match merged.get(key) {
                Some(existing @ Value::Object(_)) if value.is_object() => {
                    merge_style_objects(existing, value)
                }
                _ => value.clone(),
            };
            merged.insert(key.clone(), next);
        }
    }
    Value::Object(merged)
}

/// `wp_state_paints_own_background()`.
fn paints_own_background(style: &Value) -> bool {
    !php_empty(nested(style, "background", "gradient"))
        || !php_empty(nested(style, "background", "backgroundImage"))
        || !php_empty(nested(style, "color", "gradient"))
}

/// The `backgroundClip` of a state when it is one of `WP_Style_Engine::VALID_BACKGROUND_CLIP_VALUES`.
fn valid_background_clip(style: &Value) -> &str {
    nested(style, "background", "backgroundClip")
        .and_then(Value::as_str)
        .filter(|c| matches!(*c, "border-box" | "padding-box" | "content-box" | "text"))
        .unwrap_or_default()
}

/// `wp_get_state_text_clip_escape()`.
fn text_clip_escape(style: &Value, base_clip: &str) -> Option<(String, String)> {
    let clip = valid_background_clip(style);
    if clip.is_empty() || clip == "text" || base_clip != "text" || paints_own_background(style) {
        return None;
    }
    Some(("background-image".to_owned(), "unset".to_owned()))
}

/// `wp_get_state_text_fill_reset()`.
fn text_fill_reset(style: &Value) -> Option<(String, String)> {
    if !valid_background_clip(style).is_empty()
        || php_empty(nested(style, "color", "text"))
        || paints_own_background(style)
    {
        return None;
    }
    Some((
        "-webkit-text-fill-color".to_owned(),
        "currentColor".to_owned(),
    ))
}

/// `wp_get_state_style_with_fallback_dimension_styles()`.
fn with_fallback_dimension_styles(style: &Value) -> Value {
    let Some(dimensions) = style
        .get("dimensions")
        .and_then(Value::as_object)
        .filter(|d| !d.is_empty())
    else {
        return style.clone();
    };
    let has_length = |key: &str| match dimensions.get(key) {
        Some(Value::String(s)) => !s.trim().is_empty(),
        Some(Value::Number(_)) => true,
        _ => false,
    };
    let fallback: &[(&str, &str)] =
        if crate::dimensions::is_explicit_aspect_ratio(dimensions.get("aspectRatio")) {
            &[("minHeight", "unset"), ("height", "unset")]
        } else if has_length("minHeight") || has_length("height") {
            &[("aspectRatio", "unset")]
        } else {
            return style.clone();
        };
    let mut style = style.clone();
    if let Some(map) = style.get_mut("dimensions").and_then(Value::as_object_mut) {
        for (key, value) in fallback {
            map.insert((*key).to_owned(), json!(value));
        }
    }
    style
}

/// Sets a declaration like a PHP array key: in place when it is there, at the end otherwise.
fn set_declaration(declarations: &mut Declarations, (property, value): (String, String)) {
    match declarations.iter_mut().find(|(p, _)| *p == property) {
        Some(slot) => slot.1 = value,
        None => declarations.push((property, value)),
    }
}

/// `wp_add_block_state_style_rule()`.
fn add_rule(
    rules: &mut Vec<Rule>,
    state: &str,
    selector: Option<&str>,
    style: &Value,
    rules_group: Option<&str>,
    base_style: Option<&Value>,
) {
    if !style.as_object().is_some_and(|s| !s.is_empty()) {
        return;
    }
    let style = &with_fallback_dimension_styles(style);
    let mut prepared = style.clone();
    if let Some(map) = prepared.as_object_mut() {
        // Layout is processed by `wp_render_layout_support_flag()`.
        map.shift_remove("layout");
    }
    let mut declarations = get_styles(&normalize_preset_vars(&prepared), false).declarations;
    // Base text alignment is class-based, so state styles need a declaration.
    if let Some(align) = style
        .get("typography")
        .and_then(|t| t.get("textAlign"))
        .and_then(Value::as_str)
        .filter(|a| !a.trim().is_empty())
    {
        set_declaration(
            &mut declarations,
            ("text-align".to_owned(), align.to_owned()),
        );
    }
    // Only block states pass a base; element states match the editor and skip it.
    if let Some(base) = base_style {
        let base_clip = nested(base, "background", "backgroundClip")
            .and_then(Value::as_str)
            .unwrap_or_default();
        for declaration in [text_clip_escape(style, base_clip), text_fill_reset(style)]
            .into_iter()
            .flatten()
        {
            set_declaration(&mut declarations, declaration);
        }
    }
    if declarations.is_empty() {
        return;
    }
    rules.push(Rule {
        state: state.to_owned(),
        selector: selector.map(str::to_owned),
        declarations,
        rules_group: rules_group.map(str::to_owned),
    });
}

/// `wp_get_block_state_style_rules()` for one state.
fn add_state_rules(
    rules: &mut Vec<Rule>,
    state: &str,
    state_style: &Map<String, Value>,
    bt: &BlockType,
    rules_group: Option<&str>,
    base_style: Option<&Value>,
) {
    // Only a block that supports the clip can sit under a text clip to escape.
    let base_style =
        base_style.filter(|_| bt.has_support(&["background", "backgroundClip"], false));
    for (selector, style) in style_groups(state_style, &bt.selectors) {
        add_rule(
            rules,
            state,
            selector.as_deref(),
            &style,
            rules_group,
            base_style,
        );
    }
}

/// `wp_get_block_css_selector( $block_type )`.
fn block_root_selector(bt: &BlockType) -> String {
    if let Some(root) = bt.selectors.get("root").and_then(Value::as_str) {
        return root.to_owned();
    }
    if let Some(selector) = bt
        .support(&["__experimentalSelector"])
        .and_then(Value::as_str)
    {
        return selector.to_owned();
    }
    format!(
        ".wp-block-{}",
        bt.name.replace("core/", "").replace('/', "-")
    )
}

/// `wp_get_block_state_element_selectors()`: the selector of an element inside the block.
fn element_selector(root_selector: &str, element: &str) -> Option<String> {
    if root_selector.trim().is_empty() {
        return None;
    }
    let (_, element_selector) = ELEMENTS.iter().find(|(name, _)| *name == element)?;
    let mut selectors = Vec::new();
    for block_selector in split_selector_list(root_selector) {
        let block_selector = block_selector.trim();
        if block_selector.is_empty() {
            continue;
        }
        if block_selector == *element_selector {
            selectors = vec![(*element_selector).to_owned()];
            break;
        }
        if !element_selector.contains(',') {
            selectors.push(format!("{block_selector} {element_selector}"));
            continue;
        }
        selectors.push(
            split_selector_list(element_selector)
                .iter()
                .map(|s| format!("{block_selector} {s}"))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    (!selectors.is_empty()).then(|| selectors.join(","))
}

/// `wp_get_state_declarations_with_background_resets()`.
fn with_background_resets(declarations: &Declarations) -> Declarations {
    let has = |property: &str| {
        declarations
            .iter()
            .any(|(p, v)| p == property && !v.is_empty())
    };
    let mut result = declarations.clone();
    if has("background-color") && !has("background") && !has("background-image") {
        match result.iter_mut().find(|(p, _)| p == "background-image") {
            Some(slot) => slot.1 = "unset".to_owned(),
            None => result.push(("background-image".to_owned(), "unset".to_owned())),
        }
    }
    result
}

/// `wp_get_state_declarations_with_fallback_border_styles()`, without the declarations that were there.
fn fallback_border_styles(declarations: &Declarations) -> Declarations {
    let has = |property: &str| {
        declarations
            .iter()
            .any(|(p, v)| p == property && !v.is_empty())
    };
    let has_style = has("border-style");
    let mut result = Vec::new();
    if !has_style && (has("border-color") || has("border-width")) {
        result.push(("border-style".to_owned(), "solid".to_owned()));
    }
    for side in ["top", "right", "bottom", "left"] {
        let style = format!("border-{side}-style");
        if !has_style
            && !has(&style)
            && (has(&format!("border-{side}-color")) || has(&format!("border-{side}-width")))
        {
            result.push((style, "solid".to_owned()));
        }
    }
    result.retain(|(property, _)| !declarations.iter().any(|(p, _)| p == property));
    result
}

/// `wp_get_block_state_unique_class()`.
fn unique_class(block_name: &str, rules: &[Rule]) -> String {
    let rules: Vec<Value> = rules
        .iter()
        .map(|rule| {
            let declarations: Map<String, Value> = rule.declarations.iter().map(|(p, v)| (p.clone(), Value::String(v.clone()))).collect();
            let mut entry = json!({ "state": rule.state, "selector": rule.selector, "declarations": declarations });
            if let (Some(group), Some(map)) = (&rule.rules_group, entry.as_object_mut()) {
                map.insert("rules_group".to_owned(), Value::String(group.clone()));
            }
            entry
        })
        .collect();
    let digest = format!(
        "{:x}",
        md5::compute(
            crate::php_json::encode(&json!({ "blockName": block_name, "rules": rules })).as_bytes()
        )
    );
    format!("wp-states-{}", &digest[..8])
}

/// The rules of `wp_render_block_states_support()`.
fn state_rules(
    bt: &BlockType,
    style: &Map<String, Value>,
    queries: &[(&'static str, String)],
) -> Vec<Rule> {
    let pseudo_states = block_pseudo_states(&bt.name);
    let mut rules = Vec::new();
    // `wp_get_root_state_style()` of the block's own style: the base the states are drawn over (7.2).
    let default_root = Value::Object(
        style
            .iter()
            .filter(|(key, _)| *key != "elements" && !pseudo_states.contains(&key.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    for state in pseudo_states {
        if let Some(state_style) = state_map(style.get(*state)) {
            add_state_rules(
                &mut rules,
                state,
                state_style,
                bt,
                None,
                Some(&default_root),
            );
        }
    }
    for (breakpoint, query) in queries {
        let Some(viewport) = state_map(style.get(*breakpoint)) else {
            continue;
        };
        let root: Map<String, Value> = viewport
            .iter()
            .filter(|(key, _)| *key != "elements" && !pseudo_states.contains(&key.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !root.is_empty() {
            add_state_rules(&mut rules, "", &root, bt, Some(query), Some(&default_root));
        }
        if let Some(elements) = state_map(viewport.get("elements")) {
            let root_selector = block_root_selector(bt);
            for (element, element_style) in elements {
                let Some(element_style) = state_map(Some(element_style)) else {
                    continue;
                };
                let Some(selector) = element_selector(&root_selector, element) else {
                    continue;
                };
                let states = element_pseudo_states(element);
                let root_style: Map<String, Value> = element_style
                    .iter()
                    .filter(|(key, _)| !states.contains(&key.as_str()))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                add_rule(
                    &mut rules,
                    "",
                    Some(&selector),
                    &Value::Object(root_style),
                    Some(query),
                    None,
                );
                for state in states {
                    if let Some(state_style) = state_map(element_style.get(*state)) {
                        add_rule(
                            &mut rules,
                            state,
                            Some(&selector),
                            &Value::Object(state_style.clone()),
                            Some(query),
                            None,
                        );
                    }
                }
            }
        }
        let base = merge_style_objects(&default_root, &Value::Object(root));
        for state in pseudo_states {
            if let Some(state_style) = state_map(viewport.get(*state)) {
                add_state_rules(&mut rules, state, state_style, bt, Some(query), Some(&base));
            }
        }
    }
    rules
}

/// `wp_render_block_states_support()`.
pub fn render_states_support(
    env: &Env<'_>,
    bt: &BlockType,
    attrs: &Map<String, Value>,
    content: String,
) -> String {
    if content.is_empty() || content == "0" {
        return content;
    }
    let Some(style) = state_map(attrs.get("style")) else {
        return content;
    };
    let queries = viewport_media_queries(env.theme.global_settings().get("viewport"), false);
    let rules = state_rules(bt, style, &queries);
    if rules.is_empty() {
        return content;
    }
    let class = unique_class(&bt.name, &rules);
    env.with_state(|s| {
        for rule in &rules {
            let selector = build_state_selector(
                &format!(".{class}"),
                rule.selector.as_deref(),
                &rule.state,
                Some(&bt.name),
            );
            let important: Declarations = with_background_resets(&rule.declarations)
                .into_iter()
                .map(|(p, v)| (p, format!("{v} !important")))
                .collect();
            s.block_supports_css
                .add(&selector, &important, rule.rules_group.as_deref());
            let fallback = fallback_border_styles(&rule.declarations);
            if !fallback.is_empty() {
                s.block_supports_css
                    .add(&selector, &fallback, rule.rules_group.as_deref());
            }
        }
    });
    let Some(mut editor) = TagEditor::first(&content) else {
        return content;
    };
    editor.add_class(&class);
    editor.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_breakpoints_follow_the_settings() {
        let defaults = viewport_media_queries(None, false);
        assert_eq!(
            defaults[0],
            ("@mobile", "@media (width <= 480px)".to_owned())
        );
        assert_eq!(
            defaults[1],
            ("@tablet", "@media (480px < width <= 782px)".to_owned())
        );
        assert_eq!(
            viewport_media_queries(None, true)[2],
            ("@desktop", "@media (width > 782px)".to_owned())
        );
        assert_eq!(
            viewport_media_queries(Some(&json!({"tablet": " 50em "})), false),
            vec![("@tablet", "@media (width <= 50em)".to_owned())]
        );
        // A tablet width below the mobile one is dropped.
        assert_eq!(
            viewport_media_queries(Some(&json!({"mobile": "800px", "tablet": "700px"})), false),
            vec![("@mobile", "@media (width <= 800px)".to_owned())]
        );
        assert_eq!(
            viewport_media_queries(Some(&json!({"mobile": "wide"})), false),
            defaults
        );
    }

    #[test]
    fn selectors_are_scoped_to_the_class_of_the_state() {
        // Expected values from `wp_build_state_selector()` of WordPress 7.2.
        let cases = [
            (None, ":hover", "core/button", ".c:hover"),
            (
                Some(".wp-block-button .wp-block-button__link"),
                ":hover",
                "core/button",
                ".c .wp-block-button__link:hover",
            ),
            (
                Some(".wp-block-buttons a"),
                ":hover",
                "core/button",
                ".wp-block-buttons .c:hover",
            ),
            (
                Some(".wp-block-group > p.x"),
                "",
                "core/paragraph",
                ".wp-block-group > .c.x",
            ),
            (
                Some(".wp-block-group>[data-x=\"a b\"] .y"),
                ":focus",
                "core/paragraph",
                ".c>[data-x=\"a b\"] .y:focus",
            ),
            (
                Some(".wp-block-a .b, .wp-block-c .wp-block-d"),
                "",
                "core/x",
                ".wp-block-a .c, .c .wp-block-d",
            ),
            (Some(".a, .b:is(.x,.y)"), "", "core/x", ".c, .c:is(.x,.y)"),
            (Some(":root .a"), ":hover", "core/button", ".c:hover"),
        ];
        for (selector, state, block, expected) in cases {
            assert_eq!(
                build_state_selector(".c", selector, state, Some(block)),
                expected,
                "{selector:?}"
            );
        }
    }

    #[test]
    fn preset_references_become_variables() {
        assert_eq!(
            normalize_preset_vars(&json!({"color": {"text": "var:preset|color|contrast"}})),
            json!({"color": {"text": "var(--wp--preset--color--contrast)"}})
        );
        assert_eq!(
            normalize_preset_vars(&json!("var:preset|font-size|3xl")),
            json!("var(--wp--preset--font-size--3-xl)")
        );
    }

    #[test]
    fn borders_get_a_style_only_where_none_is_set() {
        let declarations = vec![
            ("border-color".to_owned(), "red".to_owned()),
            ("border-top-width".to_owned(), "1px".to_owned()),
        ];
        assert_eq!(
            fallback_border_styles(&declarations),
            vec![
                ("border-style".to_owned(), "solid".to_owned()),
                ("border-top-style".to_owned(), "solid".to_owned())
            ]
        );
    }
}
