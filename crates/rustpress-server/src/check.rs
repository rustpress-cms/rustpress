//! `rustpress check`: tells whether RustPress can serve a site, before it takes the site over.
//!
//! It reads the active theme and plugins from the database and looks at the theme's files: a block theme
//! (`templates/index.html`, as `wp_is_block_theme()` checks) runs as it is, a classic theme only when it has a
//! Rust port, and a plugin only when a native module stands in for it. Nothing is written.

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

    if config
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
    for file in files {
        items.push(plugin_item(&plugins, &file));
    }
    Ok(items)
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
}
