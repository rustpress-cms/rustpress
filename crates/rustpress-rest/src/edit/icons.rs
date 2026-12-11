//! `wp/v2/icons`: the icons of the core collection (`wp-includes/assets/icon-library-manifest.php`).

use serde_json::{Value, json};

use super::Args;
use crate::error::RestError;
use crate::{Outcome, Resp, Rest};

impl Rest<'_> {
    /// The icons of the public `core` collection in manifest order, as `WP_REST_Icons_Controller` returns them
    /// (`_wp_register_default_icons()`; icons only in the non-public `core-admin` collection are left out).
    /// Core icons are not sanitized since 7.2.
    fn icons(&self) -> Vec<Value> {
        let manifest = std::fs::read_to_string(
            self.theme
                .wp_root
                .join("wp-includes/assets/icon-library-manifest.php"),
        )
        .unwrap_or_default();
        let dir = self.theme.wp_root.join("wp-includes/images/icon-library");
        let mut out = Vec::new();
        let (mut name, mut label, mut file) = (String::new(), String::new(), String::new());
        let (mut collections, mut keywords) = (Vec::new(), Vec::new());
        let quoted = |text: &str| -> Vec<String> {
            text.split('\'')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect()
        };
        for line in manifest.lines() {
            let line = line.trim();
            if let Some((key, rest)) = line.split_once("=> array(") {
                if rest.trim().is_empty() {
                    name = key.trim().trim_matches('\'').to_owned();
                    (label, file) = (String::new(), String::new());
                    (collections, keywords) = (Vec::new(), Vec::new());
                    continue;
                }
            }
            if let Some(rest) = line.strip_prefix("'label'") {
                label = rest.split('\'').nth(1).unwrap_or_default().to_owned();
            } else if let Some(rest) = line.strip_prefix("'filePath'") {
                file = rest.split('\'').nth(1).unwrap_or_default().to_owned();
            } else if let Some(rest) = line.strip_prefix("'collections'") {
                collections = quoted(rest);
            } else if let Some(rest) = line.strip_prefix("'keywords'") {
                // `_x( 'generic', 'icon keyword' )`: every other quoted string is the context.
                keywords = quoted(rest).into_iter().step_by(2).collect();
            } else if line == ")," && !name.is_empty() {
                if collections.iter().any(|c| c == "core") {
                    if let Ok(svg) = std::fs::read_to_string(dir.join(&file)) {
                        let keywords: Vec<String> = keywords
                            .iter()
                            .map(|k| self.site.trx(k, "icon keyword"))
                            .collect();
                        out.push(json!({
                            "name": format!("core/{name}"),
                            "label": self.site.trx(&label, "icon label"),
                            "content": svg,
                            "collection": "core",
                            "keywords": keywords,
                        }));
                    }
                }
                name.clear();
            }
        }
        out
    }

    pub(super) fn icons_route(&self, segments: &[&str], args: &Args) -> Outcome {
        if !self.can("edit_posts") {
            return Err(self.forbidden(
                "rest_cannot_view",
                &self
                    .site
                    .tr("Sorry, you are not allowed to view the registered icons."),
            ));
        }
        let icons = self.icons();
        match segments {
            ["wp", "v2", "icon-collections"] => Ok(Resp::item(json!([self.icon_collection()]))),
            ["wp", "v2", "icon-collections", slug] => {
                if *slug == "core" {
                    Ok(Resp::item(self.icon_collection()))
                } else {
                    Err(RestError::new(
                        "rest_icon_collection_not_found",
                        &self
                            .site
                            .tr("Icon collection not found: \"%s\".")
                            .replace("%s", slug),
                        404,
                    ))
                }
            }
            ["wp", "v2", "icons"] => Ok(Resp::item(Value::Array(self.filter_icons(
                icons,
                None,
                args.str("search").as_deref(),
            )))),
            ["wp", "v2", "icons", collection] => {
                if *collection != "core" {
                    return Err(RestError::new(
                        "rest_icon_collection_not_found",
                        &self
                            .site
                            .tr("Icon collection not found: \"%s\".")
                            .replace("%s", collection),
                        404,
                    ));
                }
                Ok(Resp::item(Value::Array(self.filter_icons(
                    icons,
                    Some(collection),
                    args.str("search").as_deref(),
                ))))
            }
            ["wp", "v2", "icons", collection, name] => {
                let full = format!("{collection}/{name}");
                match icons.into_iter().find(|i| i["name"] == full) {
                    Some(icon) => Ok(Resp::item(icon)),
                    None => Err(RestError::new(
                        "rest_icon_not_found",
                        &self.site.tr("Icon not found: \"%s\".").replace("%s", &full),
                        404,
                    )),
                }
            }
            _ => Err(RestError::new(
                "rest_no_route",
                &self
                    .site
                    .tr("No route was found matching the URL and request method."),
                404,
            )),
        }
    }

    fn icon_collection(&self) -> Value {
        json!({"slug": "core", "label": self.site.tr("WordPress"), "description": self.site.tr("Default icon collection.")})
    }

    fn filter_icons(
        &self,
        icons: Vec<Value>,
        collection: Option<&str>,
        search: Option<&str>,
    ) -> Vec<Value> {
        let search = search.map(str::to_lowercase).filter(|s| !s.is_empty());
        icons
            .into_iter()
            .filter(|i| collection.is_none_or(|c| i["collection"] == c))
            .filter(|i| {
                // `WP_Icons_Registry::icon_matches_search()`: name, label or a keyword.
                search.as_ref().is_none_or(|s| {
                    let has = |v: &Value| v.as_str().unwrap_or_default().to_lowercase().contains(s);
                    has(&i["name"])
                        || has(&i["label"])
                        || i["keywords"].as_array().is_some_and(|k| k.iter().any(has))
                })
            })
            .collect()
    }
}
