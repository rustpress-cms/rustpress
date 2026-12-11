//! `wp-abilities/v1` (the Abilities API): the abilities WordPress registers itself, their categories, and running
//! them. The descriptions come from the reference (`dev/gen-abilities.py`); the results are worked out here.

use serde_json::{Map, Value, json};

use crate::edit::Args;
use crate::error::{Msg, RestError};
use crate::params::Params;
use crate::schema::{php_empty, rest_is_object, rest_sanitize_object};
use crate::util::{LinkParams, link_header_with};
use crate::{Outcome, Resp, Rest, Result};

fn registry() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let mut data: Value = serde_json::from_str(include_str!("abilities.json"))
            .expect("the abilities are valid JSON");
        cast_empty_objects(&mut data);
        data
    })
}

/// An empty object is printed as `{}`, not as an empty PHP array.
fn cast_empty_objects(value: &mut Value) {
    match value {
        Value::Object(map) if map.is_empty() => *value = rustpress_blocks::php_json::empty_object(),
        Value::Object(map) => map.values_mut().for_each(cast_empty_objects),
        Value::Array(items) => items.iter_mut().for_each(cast_empty_objects),
        _ => {}
    }
}

fn items(key: &str) -> &'static [Value] {
    registry()
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The `input` of a request in the query string: `input[fields][]=name` and the like, as a tree.
fn query_input(raw: &str) -> Option<Value> {
    let mut root: Option<Value> = None;
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = String::from_utf8_lossy(&rustpress_core::rewrite::urldecode(
            key.replace('+', " ").as_bytes(),
        ))
        .into_owned();
        let value = String::from_utf8_lossy(&rustpress_core::rewrite::urldecode(
            value.replace('+', " ").as_bytes(),
        ))
        .into_owned();
        if key == "input" {
            root = Some(Value::String(value));
        } else if let Some(rest) = key.strip_prefix("input[") {
            let path: Vec<&str> = rest.split('[').map(|p| p.trim_end_matches(']')).collect();
            let node = root.get_or_insert_with(|| Value::Object(Map::new()));
            if !node.is_object() {
                *node = Value::Object(Map::new());
            }
            insert(node, &path, value);
        }
    }
    root
}

fn insert(node: &mut Value, path: &[&str], value: String) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if first.is_empty() {
        // `[]`: append.
        if !node.is_array() {
            *node = Value::Array(Vec::new());
        }
        if let Value::Array(items) = node {
            if rest.is_empty() {
                items.push(Value::String(value));
            } else {
                items.push(Value::Object(Map::new()));
                if let Some(last) = items.last_mut() {
                    insert(last, rest, value);
                }
            }
        }
        return;
    }
    if !node.is_object() {
        *node = Value::Object(Map::new());
    }
    if let Value::Object(map) = node {
        if rest.is_empty() {
            map.insert((*first).to_owned(), Value::String(value));
        } else {
            let child = map.entry((*first).to_owned()).or_insert(Value::Null);
            insert(child, rest, value);
        }
    }
}

impl Rest<'_> {
    pub(crate) async fn abilities_route(
        &self,
        segments: &[&str],
        method: &str,
        args: &Args,
        params: &Params,
    ) -> Result<Outcome> {
        let rest = &segments[2..];
        let denied = || self.forbidden("rest_forbidden", "Sorry, you are not allowed to do that.");
        match rest {
            ["abilities"] if method == "GET" => {
                if !self.can("read") {
                    return Ok(Err(denied()));
                }
                self.abilities_list(params)
            }
            ["abilities", parts @ ..] if !parts.is_empty() => {
                // The name has a slash in it: `core/get-site-info`, and `/run` after it.
                let (name_parts, run) = match parts.split_last() {
                    Some((&"run", before)) if !before.is_empty() => (before, true),
                    _ => (parts, false),
                };
                let name = name_parts.join("/");
                if run {
                    return self.ability_run(&name, method, args, params).await;
                }
                if method != "GET" {
                    return Ok(Err(RestError::new(
                        "rest_no_route",
                        "No route was found matching the URL and request method.",
                        404,
                    )));
                }
                if !self.can("read") {
                    return Ok(Err(denied()));
                }
                match self.ability(&name) {
                    Some(ability) => {
                        let context = params.get("context").unwrap_or("view");
                        let mut resp = Resp::item(self.ability_json(&ability, context));
                        resp.allow = Some("GET".to_owned());
                        Ok(Ok(resp))
                    }
                    None => Ok(Err(RestError::new(
                        "rest_ability_not_found",
                        "Ability not found.",
                        404,
                    ))),
                }
            }
            ["categories"] if method == "GET" => {
                if !self.can("read") {
                    return Ok(Err(denied()));
                }
                let list: Vec<Value> = items("categories")
                    .iter()
                    .map(|c| self.category_json(c, params.get("context").unwrap_or("view")))
                    .collect();
                let mut resp = Resp::item(Value::Array(list.clone()));
                resp.total = Some(list.len() as u64);
                resp.total_pages = Some(1);
                resp.allow = Some("GET".to_owned());
                Ok(Ok(resp))
            }
            ["categories", slug] if method == "GET" => {
                if !self.can("read") {
                    return Ok(Err(denied()));
                }
                match items("categories").iter().find(|c| c["slug"] == *slug) {
                    Some(category) => {
                        let mut resp = Resp::item(
                            self.category_json(category, params.get("context").unwrap_or("view")),
                        );
                        resp.allow = Some("GET".to_owned());
                        Ok(Ok(resp))
                    }
                    None => Ok(Err(RestError::new(
                        "rest_ability_category_not_found",
                        "Ability category not found.",
                        404,
                    ))),
                }
            }
            _ => Ok(Err(RestError::new(
                "rest_no_route",
                "No route was found matching the URL and request method.",
                404,
            ))),
        }
    }

    fn abilities_list(&self, params: &Params) -> Result<Outcome> {
        let page = match params.integer("page", 1, 1, None) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        let per_page = match params.integer("per_page", 50, 1, Some(100)) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        let category = params.get("category").unwrap_or_default();
        let namespace = params.get("namespace").unwrap_or_default();
        let has_required = params
            .get("has_required_capabilities")
            .is_some_and(|v| crate::schema::rest_sanitize_boolean(&Value::from(v)));
        let all: Vec<Value> = items("abilities")
            .iter()
            .filter_map(|a| self.ability(a["name"].as_str().unwrap_or_default()))
            .collect();
        let selected: Vec<&Value> = all
            .iter()
            .filter(|a| {
                !has_required
                    || a["required_capabilities"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .all(|c| self.can(c))
            })
            .filter(|a| {
                (category.is_empty() || a["category"] == category)
                    && (namespace.is_empty()
                        || a["name"]
                            .as_str()
                            .is_some_and(|n| n.split('/').next() == Some(namespace)))
            })
            .collect();
        let total = selected.len() as u64;
        let max_pages = total.div_ceil(per_page);
        let context = params.get("context").unwrap_or("view");
        let list: Vec<Value> = selected
            .into_iter()
            .skip(((page - 1).saturating_mul(per_page)) as usize)
            .take(per_page as usize)
            .map(|a| self.ability_json(a, context))
            .collect();
        let mut resp = Resp::item(Value::Array(list));
        resp.total = Some(total);
        resp.total_pages = Some(max_pages);
        resp.allow = Some("GET".to_owned());
        resp.link = link_header_with(
            self,
            "/wp-abilities/v1/abilities",
            params,
            &LinkParams {
                arrays: &[],
                booleans: &[],
            },
            page,
            max_pages,
            false,
        );
        Ok(Ok(resp))
    }

    /// `prepare_item_for_response()` with the fields of the context and the links.
    fn ability_json(&self, ability: &Value, context: &str) -> Value {
        let fields: &[&str] = match context {
            "view" | "edit" => &[
                "name",
                "label",
                "description",
                "category",
                "required_capabilities",
                "input_schema",
                "output_schema",
                "meta",
            ],
            "embed" => &["name", "label", "category"],
            _ => &[],
        };
        let mut data = Map::new();
        for field in fields {
            if let Some(value) = ability.get(*field) {
                data.insert((*field).to_owned(), value.clone());
            }
        }
        let name = ability["name"].as_str().unwrap_or_default();
        let mut links = Map::new();
        links.insert("self".into(), json!([{"href": self.rest_url(&format!("wp-abilities/v1/abilities/{name}")), "targetHints": {"allow": ["GET"]}}]));
        links.insert(
            "collection".into(),
            json!([{"href": self.rest_url("wp-abilities/v1/abilities")}]),
        );
        links.insert(
            "wp:action-run".into(),
            json!([{"href": self.rest_url(&format!("wp-abilities/v1/abilities/{name}/run"))}]),
        );
        data.insert("_links".into(), Value::Object(links));
        Value::Object(data)
    }

    fn category_json(&self, category: &Value, context: &str) -> Value {
        let fields: &[&str] = match context {
            "view" | "edit" => &["slug", "label", "description", "meta"],
            "embed" => &["slug", "label"],
            _ => &[],
        };
        let mut data = Map::new();
        for field in fields {
            if let Some(value) = category.get(*field) {
                data.insert((*field).to_owned(), value.clone());
            }
        }
        let slug = category["slug"].as_str().unwrap_or_default();
        data.insert(
            "_links".into(),
            json!({
                "self": [{"href": self.rest_url(&format!("wp-abilities/v1/categories/{slug}")), "targetHints": {"allow": ["GET"]}}],
                "collection": [{"href": self.rest_url("wp-abilities/v1/categories")}],
                "abilities": [{"href": self.rest_url(&format!("wp-abilities/v1/abilities?category={slug}"))}],
            }),
        );
        Value::Object(data)
    }

    /// `execute_ability()` with the checks of `check_ability_permissions()` before it.
    async fn ability_run(
        &self,
        name: &str,
        method: &str,
        args: &Args,
        params: &Params,
    ) -> Result<Outcome> {
        let Some(ability) = self.ability(name) else {
            return Ok(Err(RestError::new(
                "rest_ability_not_found",
                "Ability not found.",
                404,
            )));
        };
        let annotations = &ability["meta"]["annotations"];
        let flag = |key: &str| {
            annotations
                .get(key)
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        let expected = if flag("readonly") {
            "GET"
        } else if flag("destructive") && flag("idempotent") {
            "DELETE"
        } else {
            "POST"
        };
        if expected != method {
            let message = match expected {
                "GET" => "Read-only abilities require GET method.",
                "DELETE" => "Abilities that perform destructive actions require DELETE method.",
                _ => "Abilities that perform updates require POST method.",
            };
            return Ok(Err(RestError::new(
                "rest_ability_invalid_method",
                message,
                405,
            )));
        }
        // `get_input_from_request()`: the `input` of the query string, or of the JSON body.
        let raw = if matches!(method, "GET" | "DELETE") {
            query_input(params.raw())
        } else {
            args.map.get("input").cloned()
        };
        let input = match self.prepare_ability_input(name, &ability, raw) {
            Ok(input) => input,
            Err(message) => {
                return Ok(Err(RestError::new("ability_invalid_input", &message, 400)));
            }
        };
        if !self.ability_permitted(name, &ability, &input) {
            return Ok(Err(self.forbidden(
                "rest_ability_cannot_execute",
                "Sorry, you are not allowed to execute this ability.",
            )));
        }
        let input = rest_sanitize_object(&input);
        let result = match name {
            "core/get-site-info" => Ok(self.pick_fields(self.site_info(), &input, true)),
            "core/get-user-info" => Ok(self.pick_fields(self.user_info().await?, &input, false)),
            "core/get-environment-info" => {
                Ok(self.pick_fields(self.environment_info().await?, &input, false))
            }
            "core/settings-get" => Ok(self.settings_get(&input)),
            "core/users-query" => self.users_query(&input).await?,
            "core/content-query" => self.content_query(&input).await?,
            _ => Err(RestError::new(
                "rest_ability_not_found",
                "Ability not found.",
                404,
            )),
        };
        let mut resp = match result {
            Ok(data) => Resp::item(data),
            Err(error) => return Ok(Err(error)),
        };
        resp.allow = Some("GET, POST, PUT, PATCH, DELETE".to_owned());
        Ok(Ok(resp))
    }

    /// A registered ability, with the parts of its schemas that depend on the site.
    fn ability(&self, name: &str) -> Option<Value> {
        let mut ability = items("abilities")
            .iter()
            .find(|a| a["name"] == name)?
            .clone();
        if name == "core/users-query" {
            // `get_users_query_input_schema()`: the roles and the publicly viewable post types of the site.
            let roles: Vec<Value> = self.role_names().into_iter().map(Value::from).collect();
            let types: Vec<Value> = self
                .viewable_post_types()
                .into_iter()
                .map(Value::from)
                .collect();
            let filter = "/input_schema/properties/where/properties";
            if let Some(list) = ability.pointer_mut(&format!("{filter}/roles/items/enum")) {
                *list = Value::Array(roles);
            }
            if let Some(list) =
                ability.pointer_mut(&format!("{filter}/has_published_posts/anyOf/1/items/enum"))
            {
                *list = Value::Array(types);
            }
        }
        Some(ability)
    }

    /// `array_keys( wp_roles()->roles )`: the roles of the site in their order.
    pub(crate) fn role_names(&self) -> Vec<String> {
        let key = format!("{}user_roles", self.site.db.table_prefix());
        let Some(raw) = self.site.options.get(&key) else {
            return Vec::new();
        };
        match rustpress_phpser::unserialize(raw.as_bytes()) {
            Ok(rustpress_phpser::Value::Array(items)) => items
                .iter()
                .map(|(k, _)| match k {
                    rustpress_phpser::Key::Str(s) => String::from_utf8_lossy(s).into_owned(),
                    rustpress_phpser::Key::Int(i) => i.to_string(),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `get_post_types()` filtered by `is_post_type_viewable()`, in the order of registration.
    pub(crate) fn viewable_post_types(&self) -> Vec<String> {
        let mut names: Vec<String> = ["post", "page", "attachment"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        names.extend(self.site.types.post_types.iter().map(|t| t.name.clone()));
        names.dedup();
        names
            .into_iter()
            .filter(|n| self.site.is_post_type_viewable(n))
            .collect()
    }

    /// `WP_Ability::prepare_input()`: the default of the schema for no input, then `validate_input()` and
    /// `sanitize_input()`. The error is the message of `ability_invalid_input`.
    fn prepare_ability_input(
        &self,
        name: &str,
        ability: &Value,
        input: Option<Value>,
    ) -> std::result::Result<Value, String> {
        let schema = &ability["input_schema"];
        let input = match input {
            // An empty default is PHP's `array()` (served as `{}`).
            None | Some(Value::Null) => match schema.get("default") {
                Some(default)
                    if *default == rustpress_blocks::php_json::empty_object()
                        || default.as_object().is_some_and(Map::is_empty) =>
                {
                    Value::Array(Vec::new())
                }
                Some(default) => default.clone(),
                None => Value::Null,
            },
            Some(input) => input,
        };
        let invalid = |reason: &str| {
            Msg::new("Ability \"%1$s\" has invalid input. Reason: %2$s")
                .with(&[name, reason])
                .render(self.site)
        };
        if let Err(error) = crate::schema::validate(self.site, &input, schema, "input") {
            return Err(invalid(&error.message));
        }
        if input.is_null() {
            return Ok(input);
        }
        let sanitized = crate::schema::sanitize(self.site, &input, schema, "input")
            .map_err(|error| invalid(&error.message))?;
        if sanitized != input
            && let Err(error) = crate::schema::validate(self.site, &sanitized, schema, "input")
        {
            return Err(invalid(&error.message));
        }
        Ok(sanitized)
    }

    /// `WP_Ability::check_permissions()`: the required capabilities, then the permission callback.
    fn ability_permitted(&self, name: &str, ability: &Value, input: &Value) -> bool {
        let required = ability["required_capabilities"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        for capability in required {
            if !self.can(capability) {
                return false;
            }
        }
        let input = rest_sanitize_object(input);
        match name {
            "core/get-user-info" => self.user().is_some(),
            "core/users-query" => {
                if self.user().is_none() {
                    return false;
                }
                let where_ = match input.get("where") {
                    None => Map::new(),
                    Some(w) if rest_is_object(w) => rest_sanitize_object(w),
                    Some(_) => Map::new(),
                };
                let empty = |key: &str| where_.get(key).is_none_or(php_empty);
                (empty("roles") && empty("usernames")) || self.can("list_users")
            }
            "core/content-query" => self.content_query_permitted(&input),
            _ => true,
        }
    }

    /// The `fields` of the input of the abilities of 6.9: all of them when none are asked for. `get-site-info`
    /// lists them in the order asked for, the others in their own order (`array_intersect_key()`).
    fn pick_fields(
        &self,
        all: Vec<(String, Value)>,
        input: &Map<String, Value>,
        request_order: bool,
    ) -> Value {
        let requested: Vec<String> = input
            .get("fields")
            .map(crate::schema::rest_sanitize_array)
            .unwrap_or_default()
            .iter()
            .map(crate::schema::php_string)
            .collect();
        let mut out = Map::new();
        if requested.is_empty() {
            out.extend(all);
        } else if request_order {
            for key in &requested {
                if let Some((_, value)) = all.iter().find(|(k, _)| k == key) {
                    out.insert(key.clone(), value.clone());
                }
            }
        } else {
            // `array_intersect_key( $all, array_flip( $requested ) )`: in the order of all fields.
            for (key, value) in all {
                if requested.contains(&key) {
                    out.insert(key, value);
                }
            }
        }
        Value::Object(out)
    }

    fn site_info(&self) -> Vec<(String, Value)> {
        let s = &self.site.settings;
        vec![
            ("name".into(), json!(s.blogname)),
            ("description".into(), json!(s.blogdescription)),
            ("url".into(), json!(s.home.trim_end_matches('/'))),
            ("wpurl".into(), json!(s.siteurl.trim_end_matches('/'))),
            (
                "admin_email".into(),
                json!(self.site.options.string("admin_email", "")),
            ),
            ("charset".into(), json!("UTF-8")),
            (
                "language".into(),
                json!(self.site.locale().replace('_', "-")),
            ),
            ("version".into(), json!(self.wp_version())),
        ]
    }

    async fn user_info(&self) -> Result<Vec<(String, Value)>> {
        let Some(user) = self.user() else {
            return Ok(Vec::new());
        };
        let db = &self.site.db;
        let record = db.user(user.id).await?;
        let meta = |key: &'static str| async move {
            db.user_meta(user.id, key)
                .await
                .map(Option::unwrap_or_default)
        };
        let locale = meta("locale").await?;
        Ok(vec![
            ("id".into(), json!(user.id)),
            ("display_name".into(), json!(user.display_name)),
            (
                "user_nicename".into(),
                json!(
                    record
                        .as_ref()
                        .map(|r| r.user_nicename.clone())
                        .unwrap_or_default()
                ),
            ),
            ("user_login".into(), json!(user.login)),
            ("roles".into(), json!(user.roles)),
            (
                "locale".into(),
                json!(if locale.is_empty() {
                    self.site.locale()
                } else {
                    locale
                }),
            ),
            ("first_name".into(), json!(meta("first_name").await?)),
            ("last_name".into(), json!(meta("last_name").await?)),
            ("nickname".into(), json!(meta("nickname").await?)),
            ("description".into(), json!(meta("description").await?)),
            (
                "user_url".into(),
                json!(record.map(|r| r.user_url).unwrap_or_default()),
            ),
        ])
    }

    async fn environment_info(&self) -> Result<Vec<(String, Value)>> {
        let server = self.site.db.server_info().await?;
        Ok(vec![
            ("environment".into(), json!(self.site.environment_type())),
            // There is no PHP here.
            ("php_version".into(), json!("N/A")),
            ("db_server_info".into(), json!(server.version)),
            ("wp_version".into(), json!(self.wp_version())),
        ])
    }
}
