//! `wp/v2/settings` (`WP_REST_Settings_Controller`).

use serde_json::{Map, Value, json};

use super::Args;
use crate::error::RestError;
use crate::{Outcome, Resp, Rest, Result};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Int,
    Bool,
}

/// `(REST name, option name, type)` of the settings WordPress registers for the REST API.
const SETTINGS: &[(&str, &str, Kind)] = &[
    ("title", "blogname", Kind::Text),
    ("description", "blogdescription", Kind::Text),
    ("url", "siteurl", Kind::Text),
    ("email", "admin_email", Kind::Text),
    ("timezone", "timezone_string", Kind::Text),
    ("date_format", "date_format", Kind::Text),
    ("time_format", "time_format", Kind::Text),
    ("start_of_week", "start_of_week", Kind::Int),
    ("language", "WPLANG", Kind::Text),
    ("use_smilies", "use_smilies", Kind::Bool),
    ("default_category", "default_category", Kind::Int),
    ("default_post_format", "default_post_format", Kind::Text),
    ("posts_per_page", "posts_per_page", Kind::Int),
    ("show_on_front", "show_on_front", Kind::Text),
    ("page_on_front", "page_on_front", Kind::Int),
    ("page_for_posts", "page_for_posts", Kind::Int),
    // WordPress 7.2.
    (
        "page_for_privacy_policy",
        "wp_page_for_privacy_policy",
        Kind::Int,
    ),
    ("default_ping_status", "default_ping_status", Kind::Text),
    (
        "default_comment_status",
        "default_comment_status",
        Kind::Text,
    ),
    ("site_logo", "site_logo", Kind::Int),
    ("site_icon", "site_icon", Kind::Int),
];

/// The settings group of each setting `register_initial_settings()` exposes to abilities (`show_in_abilities`).
const ABILITY_GROUPS: &[(&str, &str)] = &[
    ("title", "general"),
    ("description", "general"),
    ("url", "general"),
    ("email", "general"),
    ("timezone", "general"),
    ("date_format", "general"),
    ("time_format", "general"),
    ("start_of_week", "general"),
    ("language", "general"),
    ("use_smilies", "writing"),
    ("default_category", "writing"),
    ("default_post_format", "writing"),
    ("posts_per_page", "reading"),
    ("show_on_front", "reading"),
    ("page_on_front", "reading"),
    ("page_for_posts", "reading"),
    ("page_for_privacy_policy", "reading"),
    ("default_ping_status", "discussion"),
    ("default_comment_status", "discussion"),
];

impl Rest<'_> {
    /// `WP_Abilities_Settings::execute_settings_get()` (`core/settings-get`, WordPress 7.2): the exposed settings of
    /// a group and/or with the names asked for; a value its schema rejects is left out.
    pub(crate) fn settings_get(&self, input: &Map<String, Value>) -> Value {
        let group = input.get("group").and_then(Value::as_str).unwrap_or("");
        let fields: Vec<String> = input
            .get("fields")
            .map(crate::schema::rest_sanitize_array)
            .unwrap_or_default()
            .iter()
            .map(crate::schema::php_string)
            .collect();
        let body = self.settings_body();
        let mut out = Map::new();
        for (name, setting_group) in ABILITY_GROUPS {
            if !group.is_empty() && *setting_group != group {
                continue;
            }
            if !fields.is_empty() && !fields.iter().any(|f| f == name) {
                continue;
            }
            let Some(value) = body.get(*name) else {
                continue;
            };
            let valid = match *name {
                "email" => {
                    rustpress_content::sanitize::is_email(value.as_str().unwrap_or_default())
                }
                "default_ping_status" | "default_comment_status" => {
                    matches!(value.as_str(), Some("open" | "closed"))
                }
                _ => true,
            };
            if valid {
                out.insert((*name).to_owned(), value.clone());
            }
        }
        Value::Object(out)
    }

    fn settings_value(&self, option: &str, kind: Kind) -> Value {
        let raw = self.site.options.string(option, "");
        match kind {
            Kind::Text => {
                if option == "siteurl" {
                    return json!(raw.trim_end_matches('/'));
                }
                if option == "WPLANG" && raw == "en_US" {
                    return json!("");
                }
                // The `default` of `register_setting( 'general', 'WPLANG' )` when the option is missing.
                if option == "WPLANG" && self.site.options.get("WPLANG").is_none() {
                    return json!("en_US");
                }
                json!(raw)
            }
            Kind::Int => json!(raw.trim().parse::<i64>().unwrap_or(0)),
            Kind::Bool => json!(matches!(raw.as_str(), "1" | "true")),
        }
    }

    fn settings_body(&self) -> Value {
        let mut out = Map::new();
        for (name, option, kind) in SETTINGS {
            let mut value = self.settings_value(option, *kind);
            if *option == "default_post_format" && value == json!("") {
                value = json!("0");
            }
            if *option == "use_smilies" && self.site.options.get("use_smilies").is_none() {
                value = json!(true);
            }
            out.insert((*name).to_owned(), value);
        }
        Value::Object(out)
    }

    pub(crate) async fn settings(&self, method: &str, args: &Args) -> Result<Outcome> {
        if !self.can("manage_options") {
            return Ok(Err(self.forbidden(
                "rest_forbidden",
                "Sorry, you are not allowed to do that.",
            )));
        }
        if matches!(method, "POST" | "PUT" | "PATCH") {
            let writer = match self.writer() {
                Ok(w) => w,
                Err(e) => return Ok(Err(e)),
            };
            for (name, option, kind) in SETTINGS {
                let Some(value) = args.get(name) else {
                    continue;
                };
                let stored = match (kind, value) {
                    (Kind::Bool, Value::Bool(b)) => (if *b { "1" } else { "0" }).to_owned(),
                    (Kind::Bool, other) => {
                        (if args.bool(name).unwrap_or(false) || other == &json!(1) {
                            "1"
                        } else {
                            "0"
                        })
                        .to_owned()
                    }
                    (Kind::Int, _) => args.i64(name).unwrap_or(0).to_string(),
                    (Kind::Text, Value::Null) => String::new(),
                    (Kind::Text, _) => args.str(name).unwrap_or_default(),
                };
                let stored = if *option == "blogname" || *option == "blogdescription" {
                    rustpress_core::formatting::esc_html(&stored)
                } else {
                    stored
                };
                // `sanitize_option( 'show_on_front' )` (WordPress 7.1.5): anything but 'page' is 'posts'.
                let stored = if *option == "show_on_front" && stored != "page" {
                    "posts".to_owned()
                } else {
                    stored
                };
                if let Err(e) = writer.update_option(option, &stored).await {
                    return Ok(Err(RestError::new(
                        "rest_cannot_update",
                        &e.to_string(),
                        500,
                    )));
                }
            }
        }
        // The options are cached; a write is visible after the next reload, so the answer reflects the request.
        let mut body = self.settings_body();
        if matches!(method, "POST" | "PUT" | "PATCH")
            && let Value::Object(map) = &mut body
        {
            for (name, option, kind) in SETTINGS {
                if let Some(value) = args.get(name) {
                    let shown = match kind {
                        Kind::Int => json!(args.i64(name).unwrap_or(0)),
                        Kind::Bool => json!(args.bool(name).unwrap_or(false)),
                        Kind::Text => json!(args.str(name).unwrap_or_default()),
                    };
                    let _ = (option, value);
                    map.insert((*name).to_owned(), shown);
                }
            }
        }
        let mut resp = Resp::item(body);
        resp.allow = Some("GET, POST, PUT, PATCH".to_owned());
        Ok(Ok(resp))
    }
}
