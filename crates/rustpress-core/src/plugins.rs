//! The plugins installed under `wp-content/plugins` and `mu-plugins` (`get_plugins()`, `get_mu_plugins()`).

use std::path::Path;

/// `get_file_data()`: the value of `Header: value` in the first 8 KiB of a file.
pub fn file_header(text: &str, header: &str) -> String {
    let lower = header.to_lowercase();
    for line in text.replace('\r', "\n").lines() {
        let trimmed = line.trim_start_matches([' ', '\t', '/', '*', '#', '@']);
        let trimmed = trimmed
            .strip_prefix("<?php")
            .map(str::trim_start)
            .unwrap_or(trimmed);
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        if key.trim().to_lowercase() == lower && key.len() == key.trim_end().len() {
            let value = value
                .split("*/")
                .next()
                .unwrap_or(value)
                .split("?>")
                .next()
                .unwrap_or(value);
            return value.trim().to_owned();
        }
    }
    String::new()
}

#[derive(Debug, Clone, Default)]
pub struct PluginInfo {
    /// `akismet/akismet.php` or `hello.php`.
    pub file: String,
    pub name: String,
    pub plugin_uri: String,
    pub description: String,
    pub author: String,
    pub author_uri: String,
    pub version: String,
    pub text_domain: String,
    /// `Domain Path`.
    pub domain_path: String,
    pub requires_wp: String,
    pub requires_php: String,
    /// `Network: true`.
    pub network: bool,
}

impl PluginInfo {
    /// The directory of the plugin, or the title of a single-file plugin as a slug.
    pub fn slug(&self) -> String {
        match self.file.split_once('/') {
            Some((dir, _)) => dir.to_owned(),
            None => crate::slug::sanitize_title(&self.name),
        }
    }
}

/// `wp_kses()` with the tags of plugin descriptions (`$allowed_tags` of `_get_plugin_data_markup_translate()`, and
/// `$plugins_allowedtags` of `wp_plugin_update_row()`): links, `abbr`, `acronym`, `code`, `em` and `strong`.
pub fn kses_description(text: &str) -> String {
    static ALLOWED: std::sync::OnceLock<crate::kses::Allowed> = std::sync::OnceLock::new();
    crate::kses::kses(
        text,
        ALLOWED.get_or_init(|| {
            crate::kses::Allowed::tags(&[
                ("abbr", &["title"]),
                ("acronym", &["title"]),
                ("code", &[]),
                ("em", &[]),
                ("strong", &[]),
                ("a", &["href", "title"]),
            ])
        }),
    )
}

/// `wp_kses_data()`: the tags `$allowedtags` of WordPress allows.
pub fn kses_data(text: &str) -> String {
    crate::kses::kses_data(text)
}

fn read_plugin(path: &Path, file: String) -> Option<PluginInfo> {
    let bytes = std::fs::read(path).ok()?;
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(8192)]).into_owned();
    let name = file_header(&head, "Plugin Name");
    if name.is_empty() {
        return None;
    }
    // `get_plugin_data()`: without a text domain the plugin's folder is one.
    let mut text_domain = file_header(&head, "Text Domain");
    if text_domain.is_empty()
        && let Some((slug, _)) = file.split_once('/')
        && !file[slug.len() + 1..].contains('/')
    {
        text_domain = slug.to_owned();
    }
    Some(PluginInfo {
        file,
        name,
        plugin_uri: file_header(&head, "Plugin URI"),
        description: file_header(&head, "Description"),
        author: file_header(&head, "Author"),
        author_uri: file_header(&head, "Author URI"),
        version: file_header(&head, "Version"),
        text_domain,
        domain_path: file_header(&head, "Domain Path"),
        requires_wp: file_header(&head, "Requires at least"),
        requires_php: file_header(&head, "Requires PHP"),
        network: file_header(&head, "Network").eq_ignore_ascii_case("true"),
    })
}

/// `get_plugins()`: the main files of the plugins, by name.
pub fn installed(wp_root: &Path) -> Vec<PluginInfo> {
    let dir = wp_root.join("wp-content").join("plugins");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_file() && name.ends_with(".php") && name != "index.php" {
            out.extend(read_plugin(&path, name));
        } else if path.is_dir()
            && let Ok(inner) = std::fs::read_dir(&path)
        {
            for file in inner.flatten() {
                let fname = file.file_name().to_string_lossy().into_owned();
                if file.path().is_file() && fname.ends_with(".php") {
                    out.extend(read_plugin(&file.path(), format!("{name}/{fname}")));
                }
            }
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// `get_mu_plugins()`.
pub fn must_use(wp_root: &Path) -> Vec<PluginInfo> {
    let dir = wp_root.join("wp-content").join("mu-plugins");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<PluginInfo> = entries
        .flatten()
        .filter(|e| e.path().is_file() && e.file_name().to_string_lossy().ends_with(".php"))
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            // A file without a header still counts: WordPress lists it under its file name.
            let info = read_plugin(&e.path(), file.clone());
            info.or(Some(PluginInfo {
                file: file.clone(),
                name: file,
                ..Default::default()
            }))
        })
        .collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

#[cfg(test)]
mod kses_tests {
    /// `wp_kses( $text, $allowed_tags )` of WordPress 7.2 with the tags of plugin descriptions (`dev/kses-post-golden.py`).
    #[test]
    fn descriptions_are_cleaned_like_wordpress() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("plugin_kses_golden.json")).expect("valid JSON");
        for case in cases {
            let input = case["input"].as_str().expect("input");
            assert_eq!(
                super::kses_description(input),
                case["expected"].as_str().expect("expected"),
                "{input}"
            );
        }
    }
}
