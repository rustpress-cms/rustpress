//! `rustpress check`: tells whether RustPress can serve a site, before it takes the site over.
//!
//! It reads the active theme and plugins from the database and looks at the theme's files: a block theme
//! (`templates/index.html`, as `wp_is_block_theme()` checks) runs as it is, a classic theme only when it has a
//! Rust port, and a plugin only when a native module stands in for it. Then it scans the content: blocks and
//! shortcodes an active plugin or the theme registers in PHP that no native module renders, and embeds without a
//! stored answer from their provider. Nothing is written.

use std::fmt::Write;
use std::path::Path;

use crate::Config;

/// How well RustPress covers one part of the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// Runs as in WordPress.
    Yes,
    /// Runs, with a difference the site owner should know about.
    Note,
    /// Does not run; the site would look or behave differently.
    No,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub what: String,
    pub support: Support,
    pub detail: String,
}

/// Plugins that need no module because RustPress does their job itself or because they only matter to PHP.
const NOT_NEEDED: &[(&str, &str)] = &[
    (
        "wp-super-cache/wp-cache.php",
        "not needed: a page cache for PHP",
    ),
    (
        "w3-total-cache/w3-total-cache.php",
        "not needed: a page cache for PHP",
    ),
    (
        "wp-fastest-cache/wpFastestCache.php",
        "not needed: a page cache for PHP",
    ),
    (
        "litespeed-cache/litespeed-cache.php",
        "not needed: a page cache for PHP",
    ),
    ("hello.php", "not needed: it only shows a line in wp-admin"),
    (
        "sg-cachepress/sg-cachepress.php",
        "not needed: a page cache and optimizer for PHP",
    ),
    (
        "updraftplus/updraftplus.php",
        "not needed to serve the site: backups run in PHP; back up the database and wp-content yourself",
    ),
    (
        "all-in-one-wp-migration/all-in-one-wp-migration.php",
        "not needed to serve the site: export and import run in PHP",
    ),
    (
        "duplicator/duplicator.php",
        "not needed to serve the site: packages and migrations run in PHP",
    ),
    (
        "wordpress-importer/wordpress-importer.php",
        "not needed to serve the site: the importer runs in PHP",
    ),
    (
        "loco-translate/loco.php",
        "not needed to serve the site: its translation files in wp-content/languages are read as they are",
    ),
];

/// Plugins the site runs without, but whose work is missing under RustPress: the site looks the same, so they do not
/// stop it from running, but the note says what is lost.
const MISSING_BEHIND_THE_SCENES: &[(&str, &str)] = &[
    (
        "wordfence/wordfence.php",
        "its firewall, scans and login protection do not run; protect the site in the web server instead",
    ),
    (
        "limit-login-attempts-reloaded/limit-login-attempts-reloaded.php",
        "sign-in attempts are not limited; do that in the web server instead",
    ),
    (
        "wps-hide-login/wps-hide-login.php",
        "the sign-in address is not hidden: wp-login.php answers as usual",
    ),
    (
        "really-simple-ssl/rlrsssl-really-simple-ssl.php",
        "the redirect to HTTPS and the security headers are the web server's job",
    ),
    (
        "akismet/akismet.php",
        "comments are not checked for spam (Akismet needs outgoing HTTP)",
    ),
    (
        "duplicate-post/duplicate-post.php",
        "its copy actions are missing in wp-admin",
    ),
    (
        "duplicate-page/duplicatepage.php",
        "its copy actions are missing in wp-admin",
    ),
];

/// Multilingual plugins: the site's languages live in their own taxonomies, rewrite rules and filters.
const MULTILINGUAL: &[&str] = &[
    "polylang/polylang.php",
    "polylang-pro/polylang.php",
    "sitepress-multilingual-cms/sitepress.php",
    "translatepress-multilingual/index.php",
];

/// Checks the theme, a child theme's parent and the active plugins of the site.
pub async fn check(config: &Config) -> Result<Vec<Item>, String> {
    rustpress_plugins::register();
    let db = rustpress_db::Db::connect(&config.database_url, &config.table_prefix)
        .await
        .map_err(|e| format!("cannot connect to the database: {e}"))?;
    let options = db
        .options_named(&[
            "template",
            "stylesheet",
            "active_plugins",
            "db_version",
            "home",
        ])
        .await
        .map_err(|e| e.to_string())?;
    let option = |name: &str| {
        options
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let mut items = Vec::new();

    let network_tables = db.has_table("blogs").await.unwrap_or(false);
    if network_tables
        || config
            .wp_config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .is_some_and(|text| is_multisite(&text))
    {
        items.push(Item {
            what: "Multisite".into(),
            support: Support::No,
            detail: "a network of sites is not supported".into(),
        });
    }

    items.extend(version_items(&config.wp_root, &option("db_version")));
    let constants = config.address_constants();
    items.push(address_item(&option("home"), constants.home.as_deref()));

    let themes = config.wp_root.join("wp-content/themes");
    let (template, stylesheet) = (option("template"), option("stylesheet"));
    items.push(theme_item(&themes, &template, &template));
    if !stylesheet.is_empty() && stylesheet != template {
        let mut child = theme_item(&themes, &stylesheet, &template);
        child.what = format!("Child theme {stylesheet}");
        items.push(child);
    }

    let active = rustpress_phpser::unserialize(option("active_plugins").as_bytes())
        .unwrap_or(rustpress_phpser::Value::Null);
    let files: Vec<String> = active
        .as_array()
        .unwrap_or_default()
        .iter()
        .filter_map(|(_, v)| v.as_str().map(str::to_owned))
        .collect();
    if files.is_empty() {
        items.push(Item {
            what: "Plugins".into(),
            support: Support::Yes,
            detail: "none active".into(),
        });
    }
    let plugins = config.wp_root.join("wp-content/plugins");
    for file in &files {
        items.push(plugin_item(&plugins, file));
    }

    let mut owners = Vec::new();
    for file in &files {
        let path = plugins.join(file);
        let root = match file.split_once('/') {
            Some((dir, _)) => plugins.join(dir),
            None => path,
        };
        owners.push(Owner::scan(format!("plugin {file}"), &root));
    }
    for slug in [&template, &stylesheet] {
        if !slug.is_empty() && !owners.iter().any(|o| o.name == format!("theme {slug}")) {
            owners.push(Owner::scan(format!("theme {slug}"), &themes.join(slug)));
        }
    }
    items.extend(content_items(&db, config, &owners).await);
    Ok(items)
}

/// What an active plugin or the theme registers in its PHP: `add_shortcode()` tags and block names (`block.json`
/// files and `register_block_type()` with a literal name).
#[derive(Debug, Default)]
struct Owner {
    name: String,
    shortcodes: Vec<String>,
    blocks: Vec<String>,
}

impl Owner {
    fn scan(name: String, root: &Path) -> Self {
        let mut owner = Self {
            name,
            ..Self::default()
        };
        let mut files = Vec::new();
        source_files(root, 0, &mut files);
        for path in files {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if path.file_name().is_some_and(|n| n == "block.json") {
                if let Some(name) = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(str::to_owned))
                {
                    owner.blocks.push(name);
                }
                continue;
            }
            owner.add_registrations(&text);
        }
        owner.shortcodes.sort();
        owner.shortcodes.dedup();
        owner.blocks.sort();
        owner.blocks.dedup();
        owner
    }

    fn add_registrations(&mut self, php: &str) {
        static SHORTCODE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        static BLOCK: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        let shortcode = SHORTCODE.get_or_init(|| {
            regex::Regex::new(r#"add_shortcode\s*\(\s*['"]([^'"\s\[\]<>&/=]+)['"]"#)
                .expect("valid regex")
        });
        let block = BLOCK.get_or_init(|| {
            regex::Regex::new(r#"register_block_type\s*\(\s*['"]([a-z0-9-]+/[a-z0-9-]+)['"]"#)
                .expect("valid regex")
        });
        self.shortcodes
            .extend(shortcode.captures_iter(php).map(|c| c[1].to_owned()));
        self.blocks
            .extend(block.captures_iter(php).map(|c| c[1].to_owned()));
    }
}

/// The PHP files and `block.json` files under `path` (or `path` itself), without dependencies and build tools.
fn source_files(path: &Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    if path.is_file() {
        let wanted = path.extension().is_some_and(|e| e == "php")
            || path.file_name().is_some_and(|n| n == "block.json");
        if wanted && std::fs::metadata(path).is_ok_and(|m| m.len() < 2 << 20) {
            out.push(path.to_owned());
        }
        return;
    }
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for entry in entries {
        let skip = entry.file_name().is_some_and(|n| {
            n == "node_modules" || n == "tests" || n == ".git" || n == "languages"
        });
        if !skip {
            source_files(&entry, depth + 1, out);
        }
    }
}

/// Uses of a block or shortcode in the content, and in how many posts.
#[derive(Debug, Default)]
struct Uses {
    times: usize,
    posts: usize,
    /// A block with no saved HTML: only its PHP callback would draw it.
    dynamic: bool,
}

/// The content scan: what an active plugin or the theme registers and no native module renders, and embeds without
/// a stored answer.
async fn content_items(db: &rustpress_db::Db, config: &Config, owners: &[Owner]) -> Vec<Item> {
    let posts = match db.posts_to_scan().await {
        Ok(posts) => posts,
        Err(e) => {
            return vec![Item {
                what: "Content".into(),
                support: Support::Note,
                detail: format!("could not be read: {e}"),
            }];
        }
    };
    // What RustPress itself renders: the core shortcodes and those and the blocks of the active native modules.
    let (rendered_shortcodes, rendered_blocks) =
        match rustpress_core::Site::load_at(db.clone(), &config.wp_root).await {
            Ok(site) => (
                site.shortcode_tags()
                    .into_iter()
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
                site.plugins.block_names(),
            ),
            Err(_) => (
                rustpress_core::shortcodes::CORE_TAGS
                    .iter()
                    .map(|t| (*t).to_owned())
                    .collect(),
                Vec::new(),
            ),
        };
    let shortcodes: Vec<(&str, &str)> = owners
        .iter()
        .flat_map(|o| {
            o.shortcodes
                .iter()
                .map(move |t| (t.as_str(), o.name.as_str()))
        })
        .filter(|(t, _)| !rendered_shortcodes.iter().any(|r| r == t))
        .collect();
    let blocks: Vec<(&str, &str)> = owners
        .iter()
        .flat_map(|o| o.blocks.iter().map(move |b| (b.as_str(), o.name.as_str())))
        .filter(|(b, _)| !b.starts_with("core/") && !rendered_blocks.iter().any(|r| r == b))
        .collect();
    let tags: Vec<&str> = shortcodes.iter().map(|(t, _)| *t).collect();

    let caches = db.oembed_cache_counts().await.unwrap_or_default();
    let mut shortcode_uses: std::collections::BTreeMap<&str, Uses> = Default::default();
    let mut block_uses: std::collections::BTreeMap<&str, Uses> = Default::default();
    let (mut embeds, mut embed_posts) = (0, 0);
    for post in &posts {
        for tag in rustpress_core::shortcodes::tags_in(&post.content, &tags) {
            let uses = shortcode_uses.entry(tag).or_default();
            uses.posts += 1;
            uses.times += count_shortcode(&post.content, tag);
        }
        if post.content.contains("<!-- wp:") {
            let mut seen = Vec::new();
            count_blocks(
                &rustpress_blocks::parser::parse_blocks(&post.content),
                &blocks,
                &mut block_uses,
                &mut seen,
            );
        }
        if !matches!(
            post.post_type.as_str(),
            "wp_block" | "wp_template" | "wp_template_part" | "wp_navigation"
        ) {
            let missing = embed_urls(&post.content)
                .len()
                .saturating_sub(caches.get(&post.id).copied().unwrap_or(0));
            if missing > 0 {
                embeds += missing;
                embed_posts += 1;
            }
        }
    }

    let mut items = Vec::new();
    for (tag, uses) in &shortcode_uses {
        let owner = shortcodes
            .iter()
            .find(|(t, _)| t == tag)
            .map_or("", |(_, o)| *o);
        items.push(Item {
            what: format!("Shortcode [{tag}]"),
            support: Support::No,
            detail: format!(
                "used {} time(s) in {} post(s), registered by {owner} and not rendered by RustPress; the visitor sees the shortcode as text",
                uses.times, uses.posts
            ),
        });
    }
    for (name, uses) in &block_uses {
        let owner = blocks
            .iter()
            .find(|(b, _)| b == name)
            .map_or("", |(_, o)| *o);
        let (support, effect) = if uses.dynamic {
            (Support::No, "it renders nothing")
        } else {
            (
                Support::Note,
                "its saved HTML is shown, without the plugin's styles and scripts",
            )
        };
        items.push(Item {
            what: format!("Block {name}"),
            support,
            detail: format!(
                "used {} time(s) in {} post(s), registered by {owner} and not rendered by RustPress; {effect}",
                uses.times, uses.posts
            ),
        });
    }
    if embeds > 0 {
        items.push(Item {
            what: "Embeds".into(),
            support: Support::Note,
            detail: format!(
                "{embeds} embed(s) in {embed_posts} post(s) have no stored answer from their provider; RustPress shows the address as a link where WordPress would ask the provider (view these posts once in WordPress to fill the cache)"
            ),
        });
    }
    items.push(Item {
        what: "Content".into(),
        support: Support::Yes,
        detail: format!(
            "{} post(s), template(s) and pattern(s) scanned",
            posts.len()
        ),
    });
    items
}

/// How often `[tag` opens a shortcode in `content` (`[[tag]]`, the escaped form, included).
fn count_shortcode(content: &str, tag: &str) -> usize {
    let open = format!("[{tag}");
    content
        .match_indices(&open)
        .filter(|(at, _)| {
            content[at + open.len()..]
                .chars()
                .next()
                .is_some_and(|c| matches!(c, ' ' | ']' | '/' | '\t' | '\n' | '\r'))
        })
        .count()
}

fn count_blocks<'a>(
    found: &[rustpress_blocks::parser::Block],
    wanted: &[(&'a str, &str)],
    uses: &mut std::collections::BTreeMap<&'a str, Uses>,
    seen: &mut Vec<&'a str>,
) {
    for block in found {
        if let Some((name, _)) = block
            .name
            .as_deref()
            .and_then(|n| wanted.iter().find(|(w, _)| *w == n))
        {
            let entry = uses.entry(name).or_default();
            entry.times += 1;
            if !seen.contains(name) {
                seen.push(name);
                entry.posts += 1;
            }
            if block.inner_html.trim().is_empty() && block.inner_blocks.is_empty() {
                entry.dynamic = true;
            }
        }
        count_blocks(&block.inner_blocks, wanted, uses, seen);
    }
}

/// The distinct addresses `WP_Embed::autoembed()` would embed: alone on a line or in a paragraph (which covers the
/// embed block's wrapper), plus `[embed]` shortcodes.
fn embed_urls(content: &str) -> Vec<String> {
    static LINE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static PARAGRAPH: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SHORTCODE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    if !content.contains("http") {
        return Vec::new();
    }
    let line = LINE.get_or_init(|| {
        regex::Regex::new(
            r#"(?im)^[\t\x0B\x0C\r ]*(https?://[^\t\n\x0B\x0C\r <>"]+)[\t\x0B\x0C\r ]*$"#,
        )
        .expect("valid regex")
    });
    let paragraph = PARAGRAPH.get_or_init(|| {
        regex::Regex::new(
            r#"(?i)<p(?: [^>]*)?>[\t\n\x0B\x0C\r ]*(https?://[^\t\n\x0B\x0C\r <>"]+)[\t\n\x0B\x0C\r ]*</p>"#,
        )
        .expect("valid regex")
    });
    let shortcode = SHORTCODE.get_or_init(|| {
        regex::Regex::new(r"\[embed[^\]]*\]([^\[]+)\[/embed\]").expect("valid regex")
    });
    let mut urls: Vec<String> = Vec::new();
    for re in [line, paragraph, shortcode] {
        for c in re.captures_iter(content) {
            let url = c[1].trim().replace("&amp;", "&");
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
    }
    urls
}

/// The WordPress files against the release RustPress follows, and the database against the files: RustPress serves
/// the files' assets and translations as they are and does not run `upgrade.php`.
fn version_items(wp_root: &Path, db_version: &str) -> Vec<Item> {
    let includes = wp_root.join("wp-includes");
    if !includes.join("version.php").is_file() {
        return vec![Item {
            what: "WordPress files".into(),
            support: Support::No,
            detail: format!(
                "no wp-includes/version.php in {}; RustPress needs the files of WordPress {} for scripts, styles, blocks and translations",
                wp_root.display(),
                rustpress_core::WP_VERSION
            ),
        }];
    }
    let files = crate::admin::wp_version(&includes);
    let mut items = vec![if files == rustpress_core::WP_VERSION {
        Item {
            what: format!("WordPress files {files}"),
            support: Support::Yes,
            detail: "the release RustPress follows".into(),
        }
    } else {
        Item {
            what: format!("WordPress files {files}"),
            support: Support::Note,
            detail: format!(
                "RustPress follows WordPress {}; with other files, pages can differ (the installer can put the right files in place)",
                rustpress_core::WP_VERSION
            ),
        }
    }];
    let expected = rustpress_admin::install::populate::db_version(wp_root);
    let stored: u64 = db_version.trim().parse().unwrap_or(0);
    if expected != 0 && stored != expected {
        let how = if stored < expected { "older" } else { "newer" };
        items.push(Item {
            what: format!("Database version {stored}"),
            support: Support::Note,
            detail: format!(
                "the database is from an {how} WordPress than the files ({expected}); RustPress does not run database upgrades, update it with WordPress first"
            ),
        });
    }
    items
}

/// The address of the site: `WP_HOME` when it is defined, else the one stored in the database, where the site
/// redirects requests for another host.
fn address_item(home: &str, wp_home: Option<&str>) -> Item {
    let detail = match wp_home {
        Some(wp_home) => format!("{wp_home} (WP_HOME; the database has {home})"),
        None if home.is_empty() => "no home address stored".into(),
        None => format!(
            "{home} (stored in the database; requests for another host are redirected there, define WP_HOME and WP_SITEURL to try the site elsewhere)"
        ),
    };
    Item {
        what: "Address".into(),
        support: Support::Yes,
        detail,
    }
}

/// The theme `slug`, a child theme when `template` (its parent) differs.
fn theme_item(themes: &Path, slug: &str, template: &str) -> Item {
    use rustpress_theme::classic::ThemeSupport;
    let what = format!("Theme {slug}");
    let dir = themes.join(slug);
    if slug.is_empty() || !dir.is_dir() {
        return Item {
            what,
            support: Support::No,
            detail: format!("not found in {}", themes.display()),
        };
    }
    match rustpress_theme::classic::support(&dir, &themes.join(template), template) {
        ThemeSupport::Block => Item {
            what,
            support: Support::Yes,
            detail: "block theme, runs as it is".into(),
        },
        ThemeSupport::Ported => Item {
            what,
            support: Support::Yes,
            detail: "classic theme with a native port".into(),
        },
        ThemeSupport::Unsupported => Item {
            what,
            support: Support::No,
            detail: "classic PHP theme without a port; its PHP templates do not run, the website shows a notice instead"
                .into(),
        },
    }
}

fn plugin_item(plugins: &Path, file: &str) -> Item {
    let installed = plugin_version(&plugins.join(file));
    let what = format!(
        "Plugin {file}{}",
        installed
            .as_deref()
            .map(|v| format!(" {v}"))
            .unwrap_or_default()
    );
    if let Some(module) = rustpress_core::native::registered()
        .iter()
        .find(|m| m.file() == file)
    {
        return match installed {
            Some(v) if v != module.version() => Item {
                what,
                support: Support::Note,
                detail: format!(
                    "native module, written for version {}; differences are possible",
                    module.version()
                ),
            },
            _ => Item {
                what,
                support: Support::Yes,
                detail: "native module".into(),
            },
        };
    }
    if MULTILINGUAL.contains(&file) {
        return Item {
            what,
            support: Support::No,
            detail: "multilingual plugin without a native module; RustPress serves one language, without the language addresses, switchers and translated links".into(),
        };
    }
    if let Some((_, why)) = NOT_NEEDED.iter().find(|(f, _)| *f == file) {
        return Item {
            what,
            support: Support::Yes,
            detail: (*why).into(),
        };
    }
    if let Some((_, what_is_lost)) = MISSING_BEHIND_THE_SCENES.iter().find(|(f, _)| *f == file) {
        return Item {
            what,
            support: Support::Note,
            detail: format!("not ported, the site runs without it: {what_is_lost}"),
        };
    }
    Item {
        what,
        support: Support::No,
        detail: "PHP plugin without a native module; RustPress ignores it".into(),
    }
}

/// The `Version:` header of a plugin's main file, as `get_plugin_data()` reads it from the first 8 KiB.
fn plugin_version(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(8192)]).into_owned();
    head.lines().find_map(|line| {
        let line = line
            .trim_start_matches(|c: char| c.is_whitespace() || c == '*' || c == '#' || c == '@');
        line.strip_prefix("Version:")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    })
}

/// Whether `wp-config.php` turns on Multisite (`define( 'MULTISITE', true );`).
fn is_multisite(wp_config: &str) -> bool {
    wp_config
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("//") && !l.starts_with('#'))
        .any(|l| {
            let l = l.replace(' ', "").to_ascii_lowercase();
            l.contains("define('multisite',true)") || l.contains("define(\"multisite\",true)")
        })
}

/// The text `rustpress check` prints, and whether everything runs.
pub fn render(items: &[Item]) -> (String, bool) {
    let mut out = String::new();
    for item in items {
        let mark = match item.support {
            Support::Yes => "ok  ",
            Support::Note => "note",
            Support::No => "no  ",
        };
        let _ = writeln!(out, "[{mark}] {}: {}", item.what, item.detail);
    }
    let missing = items.iter().filter(|i| i.support == Support::No).count();
    let runs = missing == 0;
    let _ = writeln!(out);
    if runs {
        let _ = writeln!(
            out,
            "Yes: RustPress can serve this site. Compare a few pages with WordPress before you switch over."
        );
        if items.iter().any(|i| i.support == Support::Note) {
            let _ = writeln!(
                out,
                "Read the notes above: they say what works differently."
            );
        }
    } else {
        let _ = writeln!(
            out,
            "Not yet: {missing} part(s) of this site do not run in RustPress. Tell us which ones you need:"
        );
        let _ = writeln!(
            out,
            "https://github.com/rustpress-cms/rustpress/issues/new?template=port-request.yml"
        );
    }
    (out, runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multisite_is_found_in_wp_config() {
        assert!(is_multisite("<?php\ndefine( 'MULTISITE', true );\n"));
        assert!(is_multisite("define(\"MULTISITE\",true);"));
        assert!(!is_multisite(
            "// define( 'MULTISITE', true );\ndefine( 'WP_DEBUG', true );"
        ));
        assert!(!is_multisite("define( 'MULTISITE', false );"));
    }

    #[test]
    fn themes_are_block_ported_or_unsupported() {
        let root = std::env::temp_dir().join(format!("rustpress-check-{}", std::process::id()));
        std::fs::create_dir_all(root.join("block/templates")).unwrap();
        std::fs::write(root.join("block/templates/index.html"), "").unwrap();
        std::fs::create_dir_all(root.join("twentyseventeen")).unwrap();
        std::fs::create_dir_all(root.join("astra")).unwrap();
        assert_eq!(theme_item(&root, "block", "block").support, Support::Yes);
        assert_eq!(
            theme_item(&root, "twentyseventeen", "twentyseventeen").support,
            Support::Yes
        );
        std::fs::create_dir_all(root.join("twentytwentyone")).unwrap();
        assert_eq!(
            theme_item(&root, "twentytwentyone", "twentytwentyone").support,
            Support::Yes
        );
        assert_eq!(theme_item(&root, "astra", "astra").support, Support::No);
        assert_eq!(theme_item(&root, "missing", "missing").support, Support::No);
        // Child themes: of a ported theme, of a block theme, and a child with block templates of its own.
        std::fs::create_dir_all(root.join("child")).unwrap();
        let child = |template: &str| theme_item(&root, "child", template).support;
        assert_eq!(child("twentyseventeen"), Support::Yes);
        assert_eq!(child("block"), Support::Yes);
        assert_eq!(child("astra"), Support::No);
        // (Another folder: what a folder holds is read once.)
        std::fs::create_dir_all(root.join("blockchild/templates")).unwrap();
        std::fs::write(root.join("blockchild/templates/index.html"), "").unwrap();
        assert_eq!(
            theme_item(&root, "blockchild", "astra").support,
            Support::Yes
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn plugin_versions_come_from_the_header() {
        let root =
            std::env::temp_dir().join(format!("rustpress-check-plugin-{}", std::process::id()));
        std::fs::create_dir_all(root.join("x")).unwrap();
        std::fs::write(
            root.join("x/x.php"),
            "<?php\n/**\n * Plugin Name: X\n * Version: 1.2.3\n */\n",
        )
        .unwrap();
        assert_eq!(
            plugin_version(&root.join("x/x.php")).as_deref(),
            Some("1.2.3")
        );
        let item = plugin_item(&root, "x/x.php");
        assert_eq!(
            (item.support, item.what.as_str()),
            (Support::No, "Plugin x/x.php 1.2.3")
        );
        assert_eq!(
            plugin_item(&root, "updraftplus/updraftplus.php").support,
            Support::Yes
        );
        let wordfence = plugin_item(&root, "wordfence/wordfence.php");
        assert!(
            wordfence.support == Support::Note
                && wordfence
                    .detail
                    .starts_with("not ported, the site runs without it: its firewall"),
            "{}",
            wordfence.detail
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_verdict_counts_what_does_not_run() {
        let ok = Item {
            what: "Theme a".into(),
            support: Support::Yes,
            detail: "block theme".into(),
        };
        let no = Item {
            what: "Plugin b".into(),
            support: Support::No,
            detail: "no module".into(),
        };
        assert!(render(std::slice::from_ref(&ok)).1);
        let note = Item {
            what: "Plugin c".into(),
            support: Support::Note,
            detail: "not ported".into(),
        };
        let (text, runs) = render(&[ok.clone(), note]);
        assert!(runs && text.contains("Read the notes above"), "{text}");
        let (text, runs) = render(&[ok, no]);
        assert!(
            !runs && text.contains("[no  ] Plugin b: no module") && text.contains("1 part(s)"),
            "{text}"
        );
    }

    #[test]
    fn registrations_are_found_in_php() {
        let mut owner = Owner::default();
        owner.add_registrations(
            "add_shortcode( 'one', 'f' );\nadd_shortcode(\"two-2\",[$this,'x']);\nadd_shortcode( $tag, 'g' );\nregister_block_type( 'acme/box', [] );\nregister_block_type( __DIR__ . '/build' );",
        );
        assert_eq!(owner.shortcodes, ["one", "two-2"]);
        assert_eq!(owner.blocks, ["acme/box"]);
    }

    #[test]
    fn shortcodes_are_counted_by_name() {
        assert_eq!(
            count_shortcode("[one] [one a=1][/one] [ones] [one/]", "one"),
            3
        );
    }

    #[test]
    fn embed_addresses_are_found_as_autoembed_finds_them() {
        let content = "Text https://example.com/inline\nhttps://youtu.be/a\n<p>https://vimeo.com/1</p>\n<!-- wp:embed {\"url\":\"https://youtu.be/a\"} -->\n<figure><div class=\"wp-block-embed__wrapper\">\nhttps://youtu.be/a\n</div></figure>\n[embed]https://x.test/?a=1&amp;b=2[/embed]";
        assert_eq!(
            embed_urls(content),
            [
                "https://youtu.be/a",
                "https://vimeo.com/1",
                "https://x.test/?a=1&b=2"
            ]
        );
    }

    #[test]
    fn dynamic_blocks_are_told_apart() {
        let blocks = rustpress_blocks::parser::parse_blocks(
            "<!-- wp:acme/dyn /--><!-- wp:group --><div><!-- wp:acme/box --><p>x</p><!-- /wp:acme/box --></div><!-- /wp:group --><!-- wp:acme/box --><p>y</p><!-- /wp:acme/box -->",
        );
        let wanted = [("acme/dyn", "plugin acme"), ("acme/box", "plugin acme")];
        let mut uses = std::collections::BTreeMap::new();
        count_blocks(&blocks, &wanted, &mut uses, &mut Vec::new());
        assert!(uses["acme/dyn"].dynamic);
        assert!(!uses["acme/box"].dynamic);
        assert_eq!((uses["acme/box"].times, uses["acme/box"].posts), (2, 1));
    }
}
