//! Global styles: turns the merged `theme.json` into the stylesheet WordPress
//! prints as `global-styles-inline-css` (a port of the relevant parts of
//! `WP_Theme_JSON::get_stylesheet`).

use rustpress_blocks::Registry;
use rustpress_blocks::custom_css::process_custom_css;
use rustpress_blocks::fluid::fluid_font_size;
use rustpress_blocks::style_engine::to_kebab_case;
use serde_json::{Map, Value};

use crate::theme_json::ThemeJson;

/// `(css property, path in a styles node)` in the order WordPress emits them.
const PROPERTIES: &[(&str, &[&str])] = &[
    ("aspect-ratio", &["dimensions", "aspectRatio"]),
    ("background", &["color", "gradient"]),
    ("background-color", &["color", "background"]),
    ("background-image", &["background", "backgroundImage"]),
    ("background-position", &["background", "backgroundPosition"]),
    ("background-repeat", &["background", "backgroundRepeat"]),
    ("background-size", &["background", "backgroundSize"]),
    (
        "background-attachment",
        &["background", "backgroundAttachment"],
    ),
    ("background-clip", &["background", "backgroundClip"]),
    ("border-radius", &["border", "radius"]),
    ("border-top-left-radius", &["border", "radius", "topLeft"]),
    ("border-top-right-radius", &["border", "radius", "topRight"]),
    (
        "border-bottom-left-radius",
        &["border", "radius", "bottomLeft"],
    ),
    (
        "border-bottom-right-radius",
        &["border", "radius", "bottomRight"],
    ),
    ("border-color", &["border", "color"]),
    ("border-width", &["border", "width"]),
    ("border-style", &["border", "style"]),
    ("border-top-color", &["border", "top", "color"]),
    ("border-top-width", &["border", "top", "width"]),
    ("border-top-style", &["border", "top", "style"]),
    ("border-right-color", &["border", "right", "color"]),
    ("border-right-width", &["border", "right", "width"]),
    ("border-right-style", &["border", "right", "style"]),
    ("border-bottom-color", &["border", "bottom", "color"]),
    ("border-bottom-width", &["border", "bottom", "width"]),
    ("border-bottom-style", &["border", "bottom", "style"]),
    ("border-left-color", &["border", "left", "color"]),
    ("border-left-width", &["border", "left", "width"]),
    ("border-left-style", &["border", "left", "style"]),
    ("color", &["color", "text"]),
    ("text-align", &["typography", "textAlign"]),
    ("column-count", &["typography", "textColumns"]),
    ("font-family", &["typography", "fontFamily"]),
    ("font-size", &["typography", "fontSize"]),
    ("font-style", &["typography", "fontStyle"]),
    ("font-weight", &["typography", "fontWeight"]),
    ("letter-spacing", &["typography", "letterSpacing"]),
    ("line-height", &["typography", "lineHeight"]),
    ("margin", &["spacing", "margin"]),
    ("margin-top", &["spacing", "margin", "top"]),
    ("margin-right", &["spacing", "margin", "right"]),
    ("margin-bottom", &["spacing", "margin", "bottom"]),
    ("margin-left", &["spacing", "margin", "left"]),
    ("min-height", &["dimensions", "minHeight"]),
    ("min-width", &["dimensions", "minWidth"]),
    ("outline-color", &["outline", "color"]),
    ("outline-offset", &["outline", "offset"]),
    ("outline-style", &["outline", "style"]),
    ("outline-width", &["outline", "width"]),
    ("padding", &["spacing", "padding"]),
    ("padding-top", &["spacing", "padding", "top"]),
    ("padding-right", &["spacing", "padding", "right"]),
    ("padding-bottom", &["spacing", "padding", "bottom"]),
    ("padding-left", &["spacing", "padding", "left"]),
    // The `--wp--style--root--padding-*` variables of the root follow here (see `root_styles()`).
    ("text-decoration", &["typography", "textDecoration"]),
    ("text-shadow", &["typography", "textShadow"]),
    ("text-transform", &["typography", "textTransform"]),
    ("text-indent", &["typography", "textIndent"]),
    ("filter", &["filter", "duotone"]),
    ("box-shadow", &["shadow"]),
    ("height", &["dimensions", "height"]),
    ("width", &["dimensions", "width"]),
    ("writing-mode", &["typography", "writingMode"]),
];

struct Preset {
    path: &'static [&'static str],
    value_key: &'static str,
    var: &'static str,
    classes: &'static [(&'static str, &'static str)],
}

const PRESETS: &[Preset] = &[
    Preset {
        path: &["dimensions", "aspectRatios"],
        value_key: "ratio",
        var: "aspect-ratio",
        classes: &[],
    },
    Preset {
        path: &["color", "palette"],
        value_key: "color",
        var: "color",
        classes: &[
            ("color", "color"),
            ("background-color", "background-color"),
            ("border-color", "border-color"),
        ],
    },
    Preset {
        path: &["color", "gradients"],
        value_key: "gradient",
        var: "gradient",
        classes: &[("gradient-background", "background")],
    },
    Preset {
        path: &["typography", "fontSizes"],
        value_key: "size",
        var: "font-size",
        classes: &[("font-size", "font-size")],
    },
    Preset {
        path: &["typography", "fontFamilies"],
        value_key: "fontFamily",
        var: "font-family",
        classes: &[("font-family", "font-family")],
    },
    // 7.2.
    Preset {
        path: &["typography", "textShadowPresets"],
        value_key: "textShadow",
        var: "text-shadow",
        classes: &[("text-shadow", "text-shadow")],
    },
    Preset {
        path: &["spacing", "spacingSizes"],
        value_key: "size",
        var: "spacing",
        classes: &[],
    },
    Preset {
        path: &["shadow", "presets"],
        value_key: "shadow",
        var: "shadow",
        classes: &[],
    },
    Preset {
        path: &["border", "radiusSizes"],
        value_key: "size",
        var: "border-radius",
        classes: &[],
    },
    Preset {
        path: &["dimensions", "dimensionSizes"],
        value_key: "size",
        var: "dimension",
        classes: &[],
    },
];

/// Element selectors (`WP_Theme_JSON::ELEMENTS`) in output order.
const ELEMENTS: &[(&str, &str)] = &[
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

const PSEUDO_ORDER: &[&str] = &[
    ":link",
    ":any-link",
    ":visited",
    ":hover",
    ":focus",
    ":focus-visible",
    ":active",
];

const LAYOUT_TYPES: &[(&str, &str)] = &[
    ("default", "is-layout-flow"),
    ("constrained", "is-layout-constrained"),
    ("flex", "is-layout-flex"),
    ("grid", "is-layout-grid"),
];

/// Whether the rules of block `name` belong on a page whose block style handles are `handles` (all without a list;
/// blocks outside `core/` always).
fn block_on_page(name: &str, handles: Option<&[String]>) -> bool {
    match (handles, name.strip_prefix("core/")) {
        (Some(handles), Some(short)) => handles
            .iter()
            .any(|h| h.strip_prefix("wp-block-") == Some(short)),
        _ => true,
    }
}

/// The global stylesheet of a theme before the blocks of a page are known, computed once per theme
/// ([`Theme::global_style_chunks`](crate::Theme::global_style_chunks)).
pub struct PreparedStyles {
    main: String,
    /// `wp_get_global_stylesheet( array( 'custom-css' ) )`: the theme's `styles.css`.
    custom: String,
    blocks: Vec<(String, Vec<String>)>,
}

impl PreparedStyles {
    /// [`GlobalStyles::stylesheet_chunks`] for the block style handles of a page.
    pub fn chunks(&self, handles: Option<&[String]>) -> Vec<String> {
        self.chunks_with(handles, None)
    }

    /// The chunks with the Additional CSS of the Customizer, which `wp_enqueue_global_styles()` puts between the
    /// stylesheet and the theme's custom CSS (with the newline before it).
    pub fn chunks_with(&self, handles: Option<&[String]>, customizer: Option<&str>) -> Vec<String> {
        let mut main = self.main.clone();
        if let Some(css) = customizer {
            main.push('\n');
            main.push_str(css);
        }
        main.push_str(&self.custom);
        let mut chunks = vec![main];
        for (name, block) in &self.blocks {
            if block_on_page(name, handles) {
                chunks.extend(block.iter().cloned());
            }
        }
        chunks.retain(|c| !c.is_empty());
        chunks
    }
}

pub struct GlobalStyles<'a> {
    json: &'a ThemeJson,
    registry: &'a Registry,
    /// Blocks outside `core/` that are registered (by the native plugins); `styles.blocks` of other blocks (a
    /// theme's WooCommerce styles without WooCommerce) have no node in `get_styles_block_nodes()`.
    other_blocks: Vec<String>,
}

impl<'a> GlobalStyles<'a> {
    pub fn new(json: &'a ThemeJson, registry: &'a Registry) -> Self {
        Self {
            json,
            registry,
            other_blocks: Vec::new(),
        }
    }

    /// The registered blocks outside `core/`.
    pub fn with_other_blocks(mut self, names: Vec<String>) -> Self {
        self.other_blocks = names;
        self
    }

    fn settings(&self) -> Value {
        self.json.settings()
    }

    /// `wp_get_global_stylesheet()`: variables, base layout rules, styles and preset classes.
    /// Block rules are limited to `used_blocks` when given (WordPress only
    /// prints rules for blocks that appear on the page).
    pub fn stylesheet(&self, used_blocks: Option<&[String]>) -> String {
        let handles: Option<Vec<String>> = used_blocks.map(|names| {
            names
                .iter()
                .map(|n| format!("wp-block-{}", n.trim_start_matches("core/")))
                .collect()
        });
        self.stylesheet_chunks(handles.as_deref()).join(
            "
",
        )
    }

    /// The inline styles of the `global-styles` handle, in order: the main sheet, then one chunk
    /// per block or element node whose style handle is on the page
    /// (`wp_add_global_styles_for_blocks()`). Empty chunks are dropped; `print_inline_style()`
    /// joins the rest with newlines.
    pub fn stylesheet_chunks(&self, handles: Option<&[String]>) -> Vec<String> {
        self.prepare().chunks(handles)
    }

    /// The parts of [`GlobalStyles::stylesheet_chunks`] that do not depend on the page, for [`PreparedStyles::chunks`].
    pub fn prepare(&self) -> PreparedStyles {
        let settings = self.settings();
        let styles = self.json.styles();
        let mut main = String::new();
        main.push_str(&self.variables(&settings));
        main.push_str(&self.block_variables(&settings));
        main.push_str(&self.root_rules(&settings, &styles));
        main.push_str(&self.root_styles(&settings, &styles));
        main.push_str(&self.preset_classes(&settings));
        // The theme's custom CSS comes last.
        let custom = styles
            .get("css")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        PreparedStyles {
            main,
            custom,
            blocks: self.block_chunk_groups(&settings, &styles),
        }
    }

    /// The stylesheets of the block editor settings: `wp_get_global_stylesheet( [ 'variables' ] )`,
    /// `[ 'presets' ]` and `[ 'styles' ]` (every block, not only those on a page).
    pub fn editor_stylesheets(&self) -> (String, String, String) {
        let settings = self.settings();
        let styles = self.json.styles();
        let mut variables = self.variables(&settings);
        variables.push_str(&self.block_variables(&settings));
        let presets = self.preset_classes(&settings);
        let mut sheet = String::new();
        sheet.push_str(&self.root_rules(&settings, &styles));
        sheet.push_str(&self.root_styles(&settings, &styles));
        for chunk in self.block_chunks(&settings, &styles, None) {
            sheet.push_str(&chunk);
        }
        if let Some(extra) = styles.get("css").and_then(Value::as_str) {
            sheet.push_str(extra);
        }
        (variables, presets, sheet)
    }

    /// `wp_get_global_stylesheet( array( 'styles' ) )` for a theme without `theme.json`.
    pub fn classic_styles(&self) -> String {
        let settings = self.settings();
        let styles = self.json.styles();
        let mut sheet = String::from(":where(body) { margin: 0; }");
        sheet.push_str(":where(.is-layout-flex){gap: 0.5em;}:where(.is-layout-grid){gap: 0.5em;}");
        sheet.push_str("body .is-layout-flex{display: flex;}.is-layout-flex{flex-wrap: wrap;align-items: center;}.is-layout-flex > :is(*, div){margin: 0;}");
        sheet.push_str(
            "body .is-layout-grid{display: grid;}.is-layout-grid > :is(*, div){margin: 0;}",
        );
        sheet.push_str(&self.root_styles(&settings, &styles));
        // Blocks with a default block gap of their own get layout rules for it, in the order of
        // `get_blocks_metadata()`: before the pull quote, whose rule comes from `theme.json`.
        let mut gaps = String::new();
        for short in [
            "gallery",
            "latest-posts",
            "post-template",
            "term-template",
            "columns",
        ] {
            let Some(block) = self.registry.get(&format!("core/{short}")) else {
                continue;
            };
            if let Some(gap) = block
                .supports
                .get("spacing")
                .and_then(|s| s.get("blockGap"))
                .and_then(|g| g.get("__experimentalDefault"))
                .and_then(Value::as_str)
            {
                gaps.push_str(&format!(":where(.wp-block-{short}.is-layout-flex){{gap: {gap};}}:where(.wp-block-{short}.is-layout-grid){{gap: {gap};}}"));
            }
        }
        let blocks: String = self.block_chunks(&settings, &styles, None).concat();
        match blocks.find(":root :where(.wp-block-pullquote)") {
            Some(at) => {
                sheet.push_str(&blocks[..at]);
                sheet.push_str(&gaps);
                sheet.push_str(&blocks[at..]);
            }
            None => {
                sheet.push_str(&blocks);
                sheet.push_str(&gaps);
            }
        }
        sheet
    }

    /// `wp_get_global_stylesheet()` for a theme without `theme.json`: the variables, the layout
    /// rules WordPress needs without block gap support, the root styles of the core defaults and
    /// the preset classes, then the chunks of the blocks on the page.
    pub fn classic_chunks(&self, handles: Option<&[String]>) -> Vec<String> {
        let settings = self.settings();
        let styles = self.json.styles();
        let mut main = String::new();
        main.push_str(&self.variables(&settings));
        main.push_str(&self.block_variables(&settings));
        main.push_str(":where(body) { margin: 0; }");
        main.push_str(":where(.is-layout-flex){gap: 0.5em;}:where(.is-layout-grid){gap: 0.5em;}");
        main.push_str("body .is-layout-flex{display: flex;}.is-layout-flex{flex-wrap: wrap;align-items: center;}.is-layout-flex > :is(*, div){margin: 0;}");
        main.push_str(
            "body .is-layout-grid{display: grid;}.is-layout-grid > :is(*, div){margin: 0;}",
        );
        main.push_str(&self.root_styles(&settings, &styles));
        main.push_str(&self.preset_classes(&settings));
        let mut groups: Vec<(String, Vec<String>)> = self
            .block_chunk_groups(&settings, &styles)
            .into_iter()
            .filter(|(name, _)| block_on_page(name, handles))
            .collect();
        // Blocks with a default block gap of their own (the gallery, the latest posts) get layout rules for it, in
        // their place among the block nodes (the order the blocks were registered in).
        let order = self.registry.registration_order();
        let position = |name: &str| order.iter().position(|n| n == name).unwrap_or(usize::MAX);
        for handle in handles.unwrap_or_default() {
            let Some(short) = handle.strip_prefix("wp-block-") else {
                continue;
            };
            let name = format!("core/{short}");
            let Some(block) = self.registry.get(&name) else {
                continue;
            };
            let gap = block
                .supports
                .get("spacing")
                .and_then(|s| s.get("blockGap"))
                .and_then(|g| g.get("__experimentalDefault"))
                .and_then(Value::as_str);
            if let Some(gap) = gap {
                let chunk = format!(
                    ":where(.wp-block-{short}.is-layout-flex){{gap: {gap};}}:where(.wp-block-{short}.is-layout-grid){{gap: {gap};}}"
                );
                let at = groups
                    .iter()
                    .position(|(other, _)| position(other) > position(&name))
                    .unwrap_or(groups.len());
                groups.insert(at, (name, vec![chunk]));
            }
        }
        let mut chunks = vec![main];
        chunks.extend(groups.into_iter().flat_map(|(_, chunks)| chunks));
        chunks.retain(|c| !c.is_empty());
        chunks
    }

    // ----------------------------------------------------------- presets

    /// Preset items merged across origins by slug (core, theme, user).
    fn presets(&self, settings_path: &[&str], block: Option<&str>) -> Vec<(String, Value)> {
        let mut merged: Vec<(String, Value)> = Vec::new();
        for layer in [&self.json.core, &self.json.theme, &self.json.user] {
            let mut node = layer.get("settings");
            if let Some(block) = block {
                node = node
                    .and_then(|s| s.get("blocks"))
                    .and_then(|b| b.get(block));
            }
            for key in settings_path {
                node = node.and_then(|n| n.get(*key));
            }
            let items = match node {
                Some(Value::Array(items)) => items.clone(),
                Some(Value::Object(map)) => {
                    // Origin-keyed form: {"theme": [...], "default": [...]}.
                    ["default", "theme", "custom"]
                        .iter()
                        .filter_map(|o| map.get(*o).and_then(Value::as_array))
                        .flatten()
                        .cloned()
                        .collect()
                }
                _ => continue,
            };
            for item in items {
                let Some(slug) = item.get("slug").and_then(Value::as_str) else {
                    continue;
                };
                match merged.iter_mut().find(|(s, _)| s == slug) {
                    Some(slot) => slot.1 = item.clone(),
                    None => merged.push((slug.to_owned(), item.clone())),
                }
            }
        }
        merged
    }

    fn preset_value(&self, preset: &Preset, item: &Value, settings: &Value) -> Option<String> {
        let raw = item.get(preset.value_key)?;
        let text = match raw {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => return None,
        };
        if preset.var == "font-size" {
            return Some(fluid_font_size(&text, item.get("fluid"), settings));
        }
        Some(text)
    }

    fn variables(&self, settings: &Value) -> String {
        let mut vars = String::new();
        for preset in PRESETS {
            for (slug, item) in self.presets(preset.path, None) {
                if let Some(value) = self.preset_value(preset, &item, settings) {
                    vars.push_str(&format!(
                        "--wp--preset--{}--{}: {};",
                        preset.var,
                        to_kebab_case(&slug),
                        value
                    ));
                }
            }
        }
        if let Some(custom) = settings.get("custom").and_then(Value::as_object) {
            flatten_custom(custom, "--wp--custom", &mut vars);
        }
        if vars.is_empty() {
            String::new()
        } else {
            format!(":root{{{vars}}}")
        }
    }

    /// The block nodes of `get_css_variables()`: per block of `settings.blocks`, the presets under the block's root
    /// selector or, when the block declares a selector for the preset's feature (`selectors.dimensions`), under that
    /// one, then the block's `custom` values under the root selector; one ruleset per selector, the root selector first.
    fn block_variables(&self, settings: &Value) -> String {
        let mut out = String::new();
        let Some(blocks) = self
            .json
            .merged
            .get("settings")
            .and_then(|s| s.get("blocks"))
            .and_then(Value::as_object)
        else {
            return out;
        };
        for (name, node) in blocks {
            let (root, selectors) = self.block_selector(name);
            let mut by_selector: Vec<(String, String)> = vec![(root.clone(), String::new())];
            for preset in PRESETS {
                let items = self.presets(preset.path, Some(name));
                if items.is_empty() {
                    continue;
                }
                let target = match selectors.get(preset.path[0]) {
                    Some(Value::String(feature)) => feature.clone(),
                    Some(Value::Object(feature)) => feature
                        .get("root")
                        .and_then(Value::as_str)
                        .map_or_else(|| root.clone(), str::to_owned),
                    _ => root.clone(),
                };
                let index = match by_selector.iter().position(|(s, _)| *s == target) {
                    Some(i) => i,
                    None => {
                        by_selector.push((target, String::new()));
                        by_selector.len() - 1
                    }
                };
                for (slug, item) in items {
                    if let Some(value) = self.preset_value(preset, &item, settings) {
                        by_selector[index].1.push_str(&format!(
                            "--wp--preset--{}--{}: {};",
                            preset.var,
                            to_kebab_case(&slug),
                            value
                        ));
                    }
                }
            }
            if let Some(custom) = node.get("custom").and_then(Value::as_object) {
                flatten_custom(custom, "--wp--custom", &mut by_selector[0].1);
            }
            for (selector, vars) in by_selector {
                if !vars.is_empty() {
                    out.push_str(&format!("{selector}{{{vars}}}"));
                }
            }
        }
        out
    }

    /// `get_preset_classes()`: `compute_preset_classes()` for the root and then for each block of `settings.blocks`,
    /// whose classes are prefixed with `:where(<block selector>)`.
    fn preset_classes(&self, settings: &Value) -> String {
        let mut out = String::new();
        let blocks = self
            .json
            .merged
            .get("settings")
            .and_then(|s| s.get("blocks"))
            .and_then(Value::as_object);
        let nodes = std::iter::once(None).chain(
            blocks
                .into_iter()
                .flat_map(|b| b.keys().map(|k| Some(k.as_str()))),
        );
        for block in nodes {
            let prefix = block
                .map(|name| format!(":where({})", self.block_selector(name).0))
                .unwrap_or_default();
            for preset in PRESETS {
                for (suffix, property) in preset.classes {
                    for (slug, item) in self.presets(preset.path, block) {
                        if self.preset_value(preset, &item, settings).is_none() {
                            continue;
                        }
                        let slug = to_kebab_case(&slug);
                        out.push_str(&format!("{prefix}.has-{slug}-{suffix}{{{property}: var(--wp--preset--{}--{slug}) !important;}}", preset.var));
                    }
                }
            }
        }
        out
    }

    // --------------------------------------------------------- root layout

    fn root_rules(&self, settings: &Value, styles: &Value) -> String {
        let mut css = String::new();
        let layout = settings.get("layout");
        let content = layout
            .and_then(|l| l.get("contentSize"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        let wide = layout
            .and_then(|l| l.get("wideSize"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        if content.is_some() || wide.is_some() {
            css.push_str(":root {");
            if let Some(c) = content {
                css.push_str(&format!(" --wp--style--global--content-size: {c};"));
            }
            if let Some(w) = wide {
                css.push_str(&format!("--wp--style--global--wide-size: {w};"));
            }
            css.push_str(" }");
        }
        css.push_str(":where(body) { margin: 0; }");

        let aware = settings
            .get("useRootPaddingAwareAlignments")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if aware {
            css.push_str(".wp-site-blocks { padding-top: var(--wp--style--root--padding-top); padding-bottom: var(--wp--style--root--padding-bottom); }");
            css.push_str(".has-global-padding { padding-right: var(--wp--style--root--padding-right); padding-left: var(--wp--style--root--padding-left); }");
            css.push_str(".has-global-padding > .alignfull { margin-right: calc(var(--wp--style--root--padding-right) * -1); margin-left: calc(var(--wp--style--root--padding-left) * -1); }");
            css.push_str(".has-global-padding :where(:not(.alignfull.is-layout-flow) > .has-global-padding:not(.wp-block-block, .alignfull)) { padding-right: 0; padding-left: 0; }");
            css.push_str(".has-global-padding :where(:not(.alignfull.is-layout-flow) > .has-global-padding:not(.wp-block-block, .alignfull)) > .alignfull { margin-left: 0; margin-right: 0; }");
        }
        css.push_str(".wp-site-blocks > .alignleft { float: left; margin-right: 2em; }");
        css.push_str(".wp-site-blocks > .alignright { float: right; margin-left: 2em; }");
        css.push_str(".wp-site-blocks > .aligncenter { justify-content: center; margin-left: auto; margin-right: auto; }");

        let has_gap_support = settings
            .get("spacing")
            .and_then(|s| s.get("blockGap"))
            .is_some_and(|v| !v.is_null());
        let gap = styles
            .get("spacing")
            .and_then(|s| s.get("blockGap"))
            .and_then(Value::as_str);
        if let (true, Some(gap)) = (has_gap_support, gap) {
            css.push_str(&format!(
                ":where(.wp-site-blocks) > * {{ margin-block-start: {gap}; margin-block-end: 0; }}"
            ));
            css.push_str(":where(.wp-site-blocks) > :first-child { margin-block-start: 0; }");
            css.push_str(":where(.wp-site-blocks) > :last-child { margin-block-end: 0; }");
            css.push_str(&format!(":root {{ --wp--style--block-gap: {gap}; }}"));
            for (kind, class) in LAYOUT_TYPES {
                css.push_str(&layout_spacing_rules(kind, &format!(".{class}"), gap));
            }
        }
        // Base styles of each layout type.
        css.push_str(&base_layout_styles());
        css
    }

    // -------------------------------------------------------------- styles

    fn root_styles(&self, settings: &Value, styles: &Value) -> String {
        let mut css = String::new();
        let aware = settings
            .get("useRootPaddingAwareAlignments")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        // The root node (`body`) without elements/blocks.
        let mut declarations = self.declarations(styles, settings, aware);
        if aware {
            let padding = styles
                .get("spacing")
                .and_then(|s| s.get("padding"))
                .and_then(Value::as_object);
            let side = |name: &str| {
                padding
                    .and_then(|p| p.get(name))
                    .and_then(Value::as_str)
                    .unwrap_or("0px")
                    .to_owned()
            };
            // In `PROPERTIES_METADATA` the variables come right after `padding-left`.
            let after_padding = PROPERTIES
                .iter()
                .position(|(p, _)| *p == "padding-left")
                .map_or(PROPERTIES.len(), |i| i + 1);
            let at = declarations
                .iter()
                .position(|(p, _)| {
                    PROPERTIES
                        .iter()
                        .position(|(q, _)| q == p)
                        .is_some_and(|i| i >= after_padding)
                })
                .unwrap_or(declarations.len());
            let vars: Vec<(String, String)> = ["top", "right", "bottom", "left"]
                .iter()
                .map(|name| (format!("--wp--style--root--padding-{name}"), side(name)))
                .collect();
            declarations.splice(at..at, vars);
        }
        if !declarations.is_empty() {
            css.push_str(&format!("body{{{}}}", ruleset(&declarations)));
        }

        // Root elements.
        if let Some(elements) = styles.get("elements").and_then(Value::as_object) {
            for (name, selector) in ELEMENTS {
                let Some(node) = elements.get(*name).filter(|n| n.is_object()) else {
                    continue;
                };
                css.push_str(&self.element_rules(
                    node,
                    selector,
                    settings,
                    name_is_plain(name),
                    None,
                ));
            }
        }
        css
    }

    /// Rules for one element node: its own declarations, pseudo-classes and nested `css`.
    fn element_rules(
        &self,
        node: &Value,
        selector: &str,
        settings: &Value,
        plain: bool,
        scope: Option<&str>,
    ) -> String {
        let scoped = |sel: &str| match scope {
            Some(scope) => sel
                .split(',')
                .map(|s| format!("{scope} {}", s.trim()))
                .collect::<Vec<_>>()
                .join(", "),
            None => sel.to_owned(),
        };
        let wrap = |sel: String| {
            if plain && scope.is_none() {
                sel
            } else {
                format!(":root :where({sel})")
            }
        };
        let mut css = String::new();
        let declarations = self.declarations(node, settings, false);
        if !declarations.is_empty() {
            css.push_str(&format!(
                "{}{{{}}}",
                wrap(scoped(selector)),
                ruleset(&declarations)
            ));
        }
        for pseudo in PSEUDO_ORDER {
            let Some(pseudo_node) = node.get(*pseudo) else {
                continue;
            };
            let declarations = self.declarations(pseudo_node, settings, false);
            if declarations.is_empty() {
                continue;
            }
            let with_pseudo = scoped(selector)
                .split(',')
                .map(|s| format!("{}{pseudo}", s.trim()))
                .collect::<Vec<_>>()
                .join(", ");
            css.push_str(&format!(
                ":root :where({with_pseudo}){{{}}}",
                ruleset(&declarations)
            ));
        }
        if let Some(extra) = node.get("css").and_then(Value::as_str) {
            css.push_str(&process_custom_css(extra, &scoped(selector)));
        }
        css
    }

    fn block_selector(&self, name: &str) -> (String, Map<String, Value>) {
        let bt = self.registry.get(name);
        let selectors = bt
            .as_ref()
            .and_then(|b| b.selectors.as_object().cloned())
            .unwrap_or_default();
        let root = selectors
            .get("root")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                bt.as_ref()
                    .and_then(|b| b.support(&["__experimentalSelector"]))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| block_class(name));
        // `supports.<feature>.__experimentalSelector` is a selector relative to the block (calendar: `table, th`).
        // Blocks that declare `selectors` (API version 2) use those only.
        let mut selectors = selectors;
        let legacy = selectors.is_empty();
        if let Some(bt) = bt.as_ref().filter(|_| legacy) {
            for feature in ["color", "typography", "spacing", "border"] {
                if selectors.contains_key(feature) {
                    continue;
                }
                if let Some(relative) = bt
                    .support(&[feature, "__experimentalSelector"])
                    .and_then(Value::as_str)
                {
                    let block = block_class(name);
                    let scoped = relative
                        .split(',')
                        .map(|part| format!("{block} {}", part.trim()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    selectors.insert(feature.to_owned(), Value::from(scoped));
                }
            }
        }
        (root, selectors)
    }

    /// The block nodes of `styles.blocks` as separate chunks: the block itself, then each element
    /// and each pseudo-class of an element (`get_styles_block_nodes()`).
    fn block_chunks(
        &self,
        settings: &Value,
        styles: &Value,
        handles: Option<&[String]>,
    ) -> Vec<String> {
        self.block_chunk_groups(settings, styles)
            .into_iter()
            .filter(|(name, _)| block_on_page(name, handles))
            .flat_map(|(_, chunks)| chunks)
            .collect()
    }

    /// The chunks of every styled block, grouped by block name in the order of `styles.blocks`.
    fn block_chunk_groups(&self, settings: &Value, styles: &Value) -> Vec<(String, Vec<String>)> {
        let mut groups = Vec::new();
        let Some(blocks) = styles.get("blocks").and_then(Value::as_object) else {
            return groups;
        };
        for (name, node) in blocks {
            if !node.is_object()
                || (!name.starts_with("core/") && !self.other_blocks.contains(name))
            {
                continue;
            }
            let (selector, _) = self.block_selector(name);
            let mut chunks = vec![self.block_rules(name, node, settings, None)];
            if let Some(elements) = node.get("elements").and_then(Value::as_object) {
                for (element, element_node) in elements {
                    let Some((_, element_selector)) = ELEMENTS.iter().find(|(n, _)| n == element)
                    else {
                        continue;
                    };
                    if !element_node.is_object() {
                        continue;
                    }
                    let combined = element_selector
                        .split(',')
                        .map(|s| format!("{selector} {}", s.trim()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    chunks.extend(self.element_chunks(element_node, &combined, settings));
                }
            }
            groups.push((name.clone(), chunks));
        }
        groups
    }

    /// An element node followed by its pseudo-class nodes, one chunk each.
    fn element_chunks(&self, node: &Value, selector: &str, settings: &Value) -> Vec<String> {
        let mut chunks = Vec::new();
        let mut base = String::new();
        let declarations = self.declarations(node, settings, false);
        if !declarations.is_empty() {
            base.push_str(&format!(
                ":root :where({selector}){{{}}}",
                ruleset(&declarations)
            ));
        }
        if let Some(extra) = node.get("css").and_then(Value::as_str) {
            base.push_str(&process_custom_css(extra, selector));
        }
        chunks.push(base);
        for pseudo in PSEUDO_ORDER {
            let Some(pseudo_node) = node.get(*pseudo) else {
                continue;
            };
            let declarations = self.declarations(pseudo_node, settings, false);
            if declarations.is_empty() {
                continue;
            }
            let with_pseudo = selector
                .split(',')
                .map(|s| format!("{}{pseudo}", s.trim()))
                .collect::<Vec<_>>()
                .join(", ");
            chunks.push(format!(
                ":root :where({with_pseudo}){{{}}}",
                ruleset(&declarations)
            ));
        }
        chunks
    }

    /// The rules of the block itself: declarations by feature selector, block gap layouts and custom CSS.
    fn block_rules(
        &self,
        name: &str,
        node: &Value,
        settings: &Value,
        scope: Option<&str>,
    ) -> String {
        let mut css = String::new();
        let (root_selector, feature_selectors) = self.block_selector(name);
        let selector_root = root_selector.clone();
        let selector = scope
            .map(|s| scoped_selector(s, &root_selector))
            .unwrap_or(root_selector);

        // Declarations grouped by the selector of their feature.
        let declarations = self.declarations_with_features(node, settings);
        let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for (feature, property, value) in declarations {
            let own = feature_selectors.get(&feature).and_then(|s| {
                s.as_str()
                    .map(str::to_owned)
                    .or_else(|| s.get("root").and_then(Value::as_str).map(str::to_owned))
            });
            let target = match (scope, own) {
                // A variation's instance class goes right behind the first compound of each feature selector.
                (Some(scope), Some(own)) => variation_selector(scope, &own),
                // The block's own declarations: the class joins the first compound of the block selector
                // (`.wp-block-group.is-style-x`); nested blocks are scoped by a complete selector.
                (Some(scope), None) => scoped_selector(scope, &selector_root),
                (None, own) => own.unwrap_or_else(|| selector.clone()),
            };
            match groups.iter_mut().find(|(s, _)| *s == target) {
                Some((_, list)) => list.push((property, value)),
                None => groups.push((target, vec![(property, value)])),
            }
        }
        // `get_styles_for_block()`: the rules of the general selector, then the block gap layouts, then the feature
        // selectors' rules. (A variation's rules keep the order of their first declaration.)
        let feature_rules: Vec<(String, Vec<(String, String)>)> = if scope.is_none() {
            let (general, features): (Vec<_>, Vec<_>) = groups
                .into_iter()
                .partition(|(target, _)| *target == selector);
            groups = general;
            features
        } else {
            Vec::new()
        };
        for (target, declarations) in groups {
            css.push_str(&format!(
                ":root :where({target}){{{}}}",
                ruleset(&declarations)
            ));
        }

        // Block gap becomes layout rules for the block's layout classes.
        if let Some((gap, row_gap)) =
            block_gap_values(node.get("spacing").and_then(|s| s.get("blockGap")))
        {
            let class_base = block_class(name);
            let base = class_base.trim_start_matches('.');
            for (kind, class) in LAYOUT_TYPES {
                css.push_str(&layout_spacing_rules(
                    kind,
                    &format!(".{base}-{class}"),
                    layout_gap(kind, &gap, &row_gap),
                ));
            }
        }
        for (target, declarations) in feature_rules {
            css.push_str(&format!(
                ":root :where({target}){{{}}}",
                ruleset(&declarations)
            ));
        }
        if let Some(extra) = node.get("css").and_then(Value::as_str) {
            css.push_str(&process_custom_css(extra, &selector));
        }
        css
    }

    /// All rules for one block node of `styles.blocks`: the block and its elements. `scope` replaces the
    /// block selector (used for style variations).
    pub fn block_node(
        &self,
        name: &str,
        node: &Value,
        settings: &Value,
        scope: Option<&str>,
    ) -> String {
        let mut css = self.block_rules(name, node, settings, scope);
        let (root_selector, _) = self.block_selector(name);
        let selector = scope
            .map(|s| scoped_selector(s, &root_selector))
            .unwrap_or(root_selector);
        if let Some(elements) = node.get("elements").and_then(Value::as_object) {
            for (element, element_selector) in ELEMENTS {
                let Some(element_node) = elements.get(*element).filter(|n| n.is_object()) else {
                    continue;
                };
                let combined = element_selector
                    .split(',')
                    .map(|s| format!("{selector} {}", s.trim()))
                    .collect::<Vec<_>>()
                    .join(", ");
                css.push_str(&self.element_rules(element_node, &combined, settings, false, None));
            }
        }
        css
    }

    /// Rules for a style variation: elements below `scope` plus block nodes.
    pub fn variation_stylesheet(&self, block_name: &str, variation: &Value, scope: &str) -> String {
        let settings = self.settings();
        let mut css = String::new();
        let mut data = variation.clone();
        let elements = data.as_object_mut().and_then(|o| o.remove("elements"));
        let blocks = data.as_object_mut().and_then(|o| o.remove("blocks"));
        if let Some(Value::Object(elements)) = elements {
            for (name, selector) in ELEMENTS {
                let Some(node) = elements.get(*name).filter(|n| n.is_object()) else {
                    continue;
                };
                css.push_str(&self.element_rules(node, selector, &settings, false, Some(scope)));
            }
        }
        // WordPress adds the variation to the block nodes after the ones the variation brings along.
        if let Some(Value::Object(blocks)) = blocks {
            for (name, node) in &blocks {
                let (selector, _) = self.block_selector(name);
                let scoped = format!("{scope} {selector}");
                css.push_str(&self.block_node(name, node, &settings, Some(&scoped)));
            }
        }
        // The variation's own declarations apply to the scoped block.
        css.push_str(&self.block_node(block_name, &data, &settings, Some(scope)));
        css
    }

    // ------------------------------------------------------- declarations

    fn declarations(
        &self,
        node: &Value,
        settings: &Value,
        aware_root: bool,
    ) -> Vec<(String, String)> {
        self.declarations_with_features(node, settings)
            .into_iter()
            .filter(|(_, property, _)| {
                !(aware_root
                    && matches!(
                        property.as_str(),
                        "padding-top" | "padding-right" | "padding-bottom" | "padding-left"
                    ))
            })
            .map(|(_, p, v)| (p, v))
            .collect()
    }

    /// `(feature, property, value)` for every property set on the node.
    fn declarations_with_features(
        &self,
        node: &Value,
        settings: &Value,
    ) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for (property, path) in PROPERTIES {
            let mut current = Some(node);
            for key in *path {
                current = current.and_then(|c| c.get(*key));
            }
            let Some(value) = current else { continue };
            let text = match value {
                Value::String(s) if !s.is_empty() => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => continue,
            };
            let text = if *property == "font-size"
                && !text.starts_with("var(")
                && !text.starts_with("calc(")
                && !text.starts_with("clamp(")
            {
                fluid_font_size(&text, None, settings)
            } else {
                text
            };
            let feature = path[0].to_owned();
            // 7.2: background clipping needs the vendor prefixed properties.
            let clip: &[(&str, &str)] = match (*property, text.as_str()) {
                ("background-clip", "text") => &[
                    ("-webkit-background-clip", "text"),
                    ("-webkit-text-fill-color", "transparent"),
                ],
                ("background-clip", "border-box" | "padding-box" | "content-box") => {
                    &[("-webkit-text-fill-color", "currentColor")]
                }
                _ => &[],
            };
            out.push((feature.clone(), (*property).to_owned(), text));
            for (name, value) in clip {
                out.push((feature.clone(), (*name).to_owned(), (*value).to_owned()));
            }
        }
        out
    }
}

/// Top-level element rules keep their element-only selector unless the element is class based
/// (`__EXPERIMENTAL_ELEMENT_CLASS_NAMES`).
fn name_is_plain(name: &str) -> bool {
    !matches!(name, "button" | "caption")
}

/// `.wp-block-post-title` for `core/post-title`.
fn block_class(name: &str) -> String {
    let short = match name.split_once('/') {
        Some(("core", rest)) => rest.to_owned(),
        _ => name.replace('/', "-"),
    };
    format!(".wp-block-{short}")
}

/// `WP_Theme_JSON::get_block_style_variation_selector()`: `class` is appended to the first
/// compound selector (up to a space or `:`) of each part of a selector list.
fn variation_selector(class: &str, selector: &str) -> String {
    selector
        .split(',')
        .map(|part| {
            let part = part.trim();
            let start = part
                .find(|c: char| !(c.is_whitespace() || c == ':'))
                .unwrap_or(part.len());
            let end = part[start..]
                .find(|c: char| c.is_whitespace() || c == ':')
                .map_or(part.len(), |i| start + i);
            format!("{}{class}{}", &part[..end], &part[end..])
        })
        .collect::<Vec<_>>()
        .join(", ")
}
/// The selector of a block's own rules inside a variation: the instance class joins the first compound of the
/// block selector (`.wp-block-group.is-style-x`); nested blocks are scoped by a complete selector already.
fn scoped_selector(scope: &str, root_selector: &str) -> String {
    if scope.starts_with(".is-style-") && !scope.contains(' ') {
        variation_selector(scope, root_selector)
    } else {
        scope.to_owned()
    }
}

/// `prop: value;prop: value;`
fn ruleset(declarations: &[(String, String)]) -> String {
    declarations
        .iter()
        .map(|(p, v)| format!("{p}: {v};"))
        .collect()
}

fn flatten_custom(map: &Map<String, Value>, prefix: &str, out: &mut String) {
    for (key, value) in map {
        let name = format!("{prefix}--{}", to_kebab_case(key));
        match value {
            Value::Object(inner) => flatten_custom(inner, &name, out),
            Value::String(s) => out.push_str(&format!("{name}: {s};")),
            Value::Number(n) => out.push_str(&format!("{name}: {n};")),
            _ => {}
        }
    }
}

/// Spacing rules of one layout type below `selector` (e.g. `.is-layout-flow`).
/// The block gap of a styles node for `get_layout_styles()`: `(gap, row gap)`. A split value (`top`/`left`, 7.2:
/// either one, the other `0`) becomes the shorthand `row column`; the flow layouts use the row gap alone.
fn block_gap_values(value: Option<&Value>) -> Option<(String, String)> {
    let text = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    match value? {
        Value::Object(sides) => {
            let row = sides.get("top").filter(|v| !v.is_null());
            let column = sides.get("left").filter(|v| !v.is_null());
            if row.is_none() && column.is_none() {
                return None;
            }
            let row = row.map_or(Some("0".to_owned()), text)?;
            let column = column.map_or(Some("0".to_owned()), text)?;
            let gap = if row == column {
                row.clone()
            } else {
                format!("{row} {column}")
            };
            (!gap.is_empty()).then_some((gap, row))
        }
        other => text(other)
            .filter(|s| !s.is_empty())
            .map(|s| (s.clone(), s)),
    }
}

/// The gap a layout type uses: the row gap for the flow layouts (7.2), the whole value otherwise.
fn layout_gap<'a>(kind: &str, gap: &'a str, row_gap: &'a str) -> &'a str {
    if matches!(kind, "default" | "constrained") {
        row_gap
    } else {
        gap
    }
}

fn layout_spacing_rules(kind: &str, selector: &str, gap: &str) -> String {
    let wrap = |extra: &str| format!(":root :where({selector}){extra}");
    match kind {
        "default" | "constrained" => format!(
            "{}{{margin-block-start: 0;}}{}{{margin-block-end: 0;}}{}{{margin-block-start: {gap};margin-block-end: 0;}}",
            wrap(" > :first-child"),
            wrap(" > :last-child"),
            wrap(" > *")
        ),
        _ => format!("{}{{gap: {gap};}}", wrap("")),
    }
}

fn base_layout_styles() -> String {
    let mut css = String::new();
    for class in ["is-layout-flow", "is-layout-constrained"] {
        css.push_str(&format!(
            ".{class} > .alignleft{{float: left;margin-left: 0;margin-right: 2em;}}"
        ));
        css.push_str(&format!(
            ".{class} > .alignright{{float: right;margin-left: 2em;margin-right: 0;}}"
        ));
        css.push_str(&format!(
            ".{class} > .aligncenter{{margin-left: auto !important;margin-right: auto !important;}}"
        ));
        if class == "is-layout-constrained" {
            css.push_str(".is-layout-constrained > :where(:not(.alignleft):not(.alignright):not(.alignfull)){max-width: var(--wp--style--global--content-size);margin-left: auto !important;margin-right: auto !important;}");
            css.push_str(".is-layout-constrained > .alignwide{max-width: var(--wp--style--global--wide-size);}");
        }
    }
    css.push_str("body .is-layout-flex{display: flex;}.is-layout-flex{flex-wrap: wrap;align-items: center;}.is-layout-flex > :is(*, div){margin: 0;}");
    css.push_str("body .is-layout-grid{display: grid;}.is-layout-grid > :is(*, div){margin: 0;}");
    css
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn fluid_sizes_use_the_wide_size_as_maximum_viewport() {
        let settings = json!({"typography": {"fluid": true}, "layout": {"wideSize": "1340px"}});
        let fluid = json!({"min": "1rem", "max": "1.125rem"});
        assert_eq!(
            fluid_font_size("1rem", Some(&fluid), &settings),
            "clamp(1rem, 1rem + ((1vw - 0.2rem) * 0.196), 1.125rem)"
        );
        let fluid = json!({"min": "1.125rem", "max": "1.375rem"});
        assert_eq!(
            fluid_font_size("1.38rem", Some(&fluid), &settings),
            "clamp(1.125rem, 1.125rem + ((1vw - 0.2rem) * 0.392), 1.375rem)"
        );
        let fluid = json!({"min": "2.15rem", "max": "3rem"});
        assert_eq!(
            fluid_font_size("2.15rem", Some(&fluid), &settings),
            "clamp(2.15rem, 2.15rem + ((1vw - 0.2rem) * 1.333), 3rem)"
        );
    }

    #[test]
    fn fluid_can_be_switched_off_per_size() {
        let settings = json!({"typography": {"fluid": true}});
        assert_eq!(
            fluid_font_size("0.875rem", Some(&json!(false)), &settings),
            "0.875rem"
        );
        assert_eq!(
            fluid_font_size("1rem", None, &json!({"typography": {}})),
            "1rem"
        );
    }

    #[test]
    fn small_sizes_stay_fixed_and_large_ones_get_a_range() {
        let settings = json!({"typography": {"fluid": true}});
        assert_eq!(fluid_font_size("13px", None, &settings), "13px");
        assert!(fluid_font_size("36px", None, &settings).starts_with("clamp("));
    }

    #[test]
    fn custom_css_is_scoped_like_wordpress() {
        assert_eq!(
            process_custom_css("& li{margin-top: 0.5rem;}", ".wp-block-list"),
            ":root :where(.wp-block-list li){margin-top: 0.5rem;}"
        );
        assert_eq!(
            process_custom_css(
                "&.has-text-align-right { border-width: 0 2px 0 0; } &.has-text-align-center { border-width: 0; }",
                ".q"
            ),
            ":root :where(.q.has-text-align-right ){border-width: 0 2px 0 0;}:root :where(.q.has-text-align-center ){border-width: 0;}"
        );
        assert_eq!(
            process_custom_css(
                "& textarea, input:not([type=submit]){a:b;} & label {c:d; }",
                ".f"
            ),
            ":root :where(.f textarea, .f input:not([type=submit])){a:b;}:root :where(.f label){c:d;}"
        );
    }

    #[test]
    fn split_block_gaps_use_the_row_gap_in_flow_layouts() {
        // `WP_Theme_JSON::get_layout_styles()` of WordPress 7.2.
        let gaps = |v: Value| super::block_gap_values(Some(&v));
        assert_eq!(
            gaps(serde_json::json!({"left": "2rem"})),
            Some(("0 2rem".to_owned(), "0".to_owned()))
        );
        assert_eq!(
            gaps(serde_json::json!({"top": "1rem", "left": "3rem"})),
            Some(("1rem 3rem".to_owned(), "1rem".to_owned()))
        );
        assert_eq!(
            gaps(serde_json::json!({"top": "1rem", "left": "1rem"})),
            Some(("1rem".to_owned(), "1rem".to_owned()))
        );
        assert_eq!(gaps(serde_json::json!({"right": "1rem"})), None);
        assert_eq!(
            gaps(serde_json::json!("2em")),
            Some(("2em".to_owned(), "2em".to_owned()))
        );
        assert_eq!(super::layout_gap("constrained", "0 2rem", "0"), "0");
        assert_eq!(super::layout_gap("grid", "0 2rem", "0"), "0 2rem");
    }

    #[test]
    fn layout_spacing_rules_per_type() {
        assert_eq!(
            layout_spacing_rules("default", ".is-layout-flow", "1.2rem"),
            ":root :where(.is-layout-flow) > :first-child{margin-block-start: 0;}:root :where(.is-layout-flow) > :last-child{margin-block-end: 0;}:root :where(.is-layout-flow) > *{margin-block-start: 1.2rem;margin-block-end: 0;}"
        );
        assert_eq!(
            layout_spacing_rules("flex", ".is-layout-flex", "1rem"),
            ":root :where(.is-layout-flex){gap: 1rem;}"
        );
    }

    #[test]
    fn block_class_names() {
        assert_eq!(block_class("core/post-title"), ".wp-block-post-title");
        assert_eq!(block_class("my/plugin"), ".wp-block-my-plugin");
    }

    #[test]
    fn variation_classes_follow_the_first_compound_selector() {
        assert_eq!(
            variation_selector(
                ".is-style-r--2",
                ".wp-block-image img, .wp-block-image .crop"
            ),
            ".wp-block-image.is-style-r--2 img, .wp-block-image.is-style-r--2 .crop"
        );
        assert_eq!(
            variation_selector(".is-style-x", ".wp-block-button:hover"),
            ".wp-block-button.is-style-x:hover"
        );
    }

    #[test]
    fn nested_custom_css_appends_or_scopes_and_handles_pseudo_elements() {
        // A selector list that does not start with a space is appended as a whole.
        assert_eq!(
            process_custom_css("&.a, .b .c{x:y;}", ".q"),
            ":root :where(.q.a, .b .c){x:y;}"
        );
        assert_eq!(
            process_custom_css("& li::before{a:b;}", ".l"),
            ":root :where(.l li)::before{a:b;}"
        );
        // Text without braces applies to the block itself, even when it is only whitespace.
        assert_eq!(
            process_custom_css(" &:not(.w){width:1px}", ".s"),
            ":root :where(.s){}:root :where(.s:not(.w)){width:1px}"
        );
    }
}
