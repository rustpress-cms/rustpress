//! `core/users-query` (WordPress 7.2, `WP_Abilities_Users`): the readable users of the site, filtered by ids,
//! slugs, usernames, roles or published posts, with the fields asked for.

use rustpress_db::User;
use serde_json::{Map, Value, json};

use crate::error::{Msg, RestError};
use crate::schema::{php_int, rest_is_object, rest_sanitize_object, wp_parse_list};
use crate::{Rest, Result};

const DEFAULT_PER_PAGE: i64 = 10;
const MAX_PER_PAGE: i64 = 100;
const DEFAULT_FIELDS: &[&str] = &["id", "name", "link", "slug", "avatar_urls"];

/// `get_input_object()`: `Some(empty)` without the key, `None` when it is not an object.
pub(crate) fn input_object(input: &Map<String, Value>, key: &str) -> Option<Map<String, Value>> {
    match input.get(key) {
        None => Some(Map::new()),
        Some(value) if rest_is_object(value) => Some(rest_sanitize_object(value)),
        Some(_) => None,
    }
}

/// `parse_filter_int()`: a whole number of at least `min`.
pub(crate) fn parse_filter_int(value: &Value, min: i64) -> Option<i64> {
    match value {
        Value::Number(n) if !n.is_f64() => n.as_i64().filter(|i| *i >= min),
        Value::String(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            let int = php_int(value);
            (int >= min).then_some(int)
        }
        _ => {
            // `rest_is_integer()` for floats and numeric strings such as "1e2".
            let number = match value {
                Value::Number(n) => n.as_f64()?,
                Value::String(s) => s.trim().parse::<f64>().ok()?,
                _ => return None,
            };
            if number.floor() != number {
                return None;
            }
            (number >= min as f64 && number <= 2f64.powi(53)).then_some(number as i64)
        }
    }
}

/// `normalize_string_list()`.
pub(crate) fn normalize_string_list(value: &Value) -> Vec<String> {
    if !matches!(value, Value::Array(_) | Value::Object(_) | Value::String(_)) {
        return Vec::new();
    }
    let list = match wp_parse_list(value) {
        Value::Array(items) => items,
        Value::Object(map) => map.into_iter().map(|(_, v)| v).collect(),
        _ => Vec::new(),
    };
    list.into_iter()
        .filter_map(|v| match v {
            Value::String(s) if !s.trim().is_empty() => Some(s),
            _ => None,
        })
        .collect()
}

/// `normalize_id_list()`.
pub(crate) fn normalize_id_list(value: &Value) -> Vec<i64> {
    let items: Vec<Value> = match value {
        Value::Array(_) | Value::Object(_) | Value::String(_) => match wp_parse_list(value) {
            Value::Array(items) => items,
            Value::Object(map) => map.into_iter().map(|(_, v)| v).collect(),
            _ => Vec::new(),
        },
        other => vec![other.clone()],
    };
    let mut ids: Vec<i64> = Vec::new();
    for item in items {
        if let Some(id) = parse_filter_int(&item, 1)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids
}

/// `invalid_filter_error()`.
pub(crate) fn invalid_filter(code: &str, param: &str, message: Msg) -> RestError {
    RestError::new(code, message, 400).with_params(param)
}

impl Rest<'_> {
    /// `WP_Abilities_Users::execute_users_query()`.
    pub(crate) async fn users_query(
        &self,
        input: &Map<String, Value>,
    ) -> Result<std::result::Result<Value, RestError>> {
        let fields = {
            let mut fields = input
                .get("fields")
                .map(normalize_string_list)
                .unwrap_or_default();
            if fields.is_empty() {
                fields = DEFAULT_FIELDS.iter().map(|f| (*f).to_owned()).collect();
            }
            if !fields.iter().any(|f| f == "id") {
                fields.insert(0, "id".to_owned());
            }
            fields
        };
        let Some(where_) = input_object(input, "where") else {
            return Ok(Err(invalid_filter(
                "users_invalid_filter",
                "where",
                Msg::new("The where filter must be an object."),
            )));
        };
        let pagination = input_object(input, "pagination").unwrap_or_default();
        let page = parse_filter_int(pagination.get("page").unwrap_or(&json!(1)), 1).unwrap_or(1);

        let mut ids: Option<Vec<i64>> = None;
        let mut slugs: Option<Vec<String>> = None;
        let mut logins: Option<Vec<String>> = None;
        for key in ["ids", "slugs", "usernames"] {
            let Some(value) = where_.get(key) else {
                continue;
            };
            let empty = if key == "ids" {
                let list = normalize_id_list(value);
                let empty = list.is_empty();
                ids = Some(list);
                empty
            } else {
                let list = normalize_string_list(value);
                let empty = list.is_empty();
                if key == "slugs" {
                    slugs = Some(list);
                } else {
                    logins = Some(list);
                }
                empty
            };
            if empty {
                let param = format!("where[{key}]");
                return Ok(Err(invalid_filter(
                    "users_invalid_filter",
                    &param,
                    Msg::new("The %s filter must list one or more valid values.").with(&[key]),
                )));
            }
        }
        let identified = ids.is_some() || slugs.is_some() || logins.is_some();
        let default_per_page = if identified {
            MAX_PER_PAGE
        } else {
            DEFAULT_PER_PAGE
        };
        let per_page = MAX_PER_PAGE.min(
            pagination
                .get("per_page")
                .and_then(|v| parse_filter_int(v, 1))
                .unwrap_or(default_per_page),
        );
        let roles = match where_.get("roles") {
            Some(value) => {
                let roles = normalize_string_list(value);
                if roles.is_empty() {
                    return Ok(Err(invalid_filter(
                        "users_invalid_filter",
                        "where[roles]",
                        Msg::new("The roles filter must list one or more role names."),
                    )));
                }
                Some(roles)
            }
            None => None,
        };
        let can_list_users = self.can("list_users");
        if where_.contains_key("roles") && !can_list_users {
            return Ok(Err(self.forbidden(
                "users_cannot_filter_by_role",
                "Sorry, you are not allowed to filter users by role.",
            )));
        }
        if where_.contains_key("usernames") && !can_list_users {
            return Ok(Err(self.forbidden(
                "users_cannot_filter_by_username",
                "Sorry, you are not allowed to filter users by username.",
            )));
        }
        // `normalize_has_published_posts()`: `true`, a list of post types, or `None`.
        let published: Option<Option<Vec<String>>> = where_.get("has_published_posts").map(|v| {
            let is_true = match v {
                Value::Bool(b) => *b,
                Value::String(s) => matches!(s.to_lowercase().as_str(), "true" | "1"),
                Value::Number(n) => n.as_i64() == Some(1) && !n.is_f64(),
                _ => false,
            };
            if is_true {
                Some(Vec::new())
            } else {
                let list = normalize_string_list(v);
                (!list.is_empty()).then_some(list)
            }
        });
        if let Some(None) = published {
            return Ok(Err(invalid_filter(
                "users_invalid_filter",
                "where[has_published_posts]",
                Msg::new(
                    "The has_published_posts filter must be true or list one or more post type names.",
                ),
            )));
        }
        let published: Option<Vec<String>> = published.flatten();
        // Without `list_users` only the authors of published posts in public types are listed.
        let mut author_types: Option<Vec<String>> = None;
        if published.is_some() || !can_list_users {
            let public = self.viewable_post_types();
            let types = match &published {
                Some(list) if !list.is_empty() => {
                    public.into_iter().filter(|t| list.contains(t)).collect()
                }
                _ => public,
            };
            if types.is_empty() {
                return Ok(Ok(output(Vec::new(), 0, 0)));
            }
            author_types = Some(types);
        }

        let db = &self.site.db;
        let mut users: Vec<User> = Vec::new();
        let authors: Option<Vec<u64>> = match &author_types {
            Some(types) => {
                let refs: Vec<&str> = types.iter().map(String::as_str).collect();
                Some(
                    db.users_with_published_posts(&refs, 1_000_000, 0)
                        .await?
                        .into_iter()
                        .map(|u| u.id)
                        .collect(),
                )
            }
            None => None,
        };
        let prefix = db.table_prefix().to_owned();
        for user in db.all_users().await? {
            if ids.as_ref().is_some_and(|l| !l.contains(&(user.id as i64))) {
                continue;
            }
            if slugs
                .as_ref()
                .is_some_and(|l| !l.contains(&user.user_nicename))
            {
                continue;
            }
            if logins
                .as_ref()
                .is_some_and(|l| !l.contains(&user.user_login))
            {
                continue;
            }
            if authors.as_ref().is_some_and(|l| !l.contains(&user.id)) {
                continue;
            }
            if let Some(roles) = &roles {
                let held = self.user_roles(user.id, &prefix).await?;
                if !roles.iter().any(|r| held.contains(r)) {
                    continue;
                }
            }
            users.push(user);
        }
        // `WP_User_Query` orders by login.
        users.sort_by(|a, b| {
            a.user_login
                .to_lowercase()
                .cmp(&b.user_login.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        let total = users.len() as i64;
        let total_pages = (total as f64 / per_page as f64).ceil() as i64;
        if total > 0 && page > total_pages {
            return Ok(Err(RestError::new(
                "users_invalid_page_number",
                "The page number requested is larger than the number of pages available.",
                404,
            )));
        }
        let mut items = Vec::new();
        for user in users
            .iter()
            .skip(((page - 1) * per_page) as usize)
            .take(per_page as usize)
        {
            items.push(self.format_ability_user(user, &fields, &prefix).await?);
        }
        Ok(Ok(output(items, total, total_pages)))
    }

    /// The roles of a user: the role names among the keys of its capabilities.
    async fn user_roles(&self, id: u64, prefix: &str) -> Result<Vec<String>> {
        let raw = self
            .site
            .db
            .user_meta(id, &format!("{prefix}capabilities"))
            .await?
            .unwrap_or_default();
        let names = self.role_names();
        Ok(match rustpress_phpser::unserialize(raw.as_bytes()) {
            Ok(rustpress_phpser::Value::Array(items)) => items
                .iter()
                .filter(|(_, v)| php_truthy(v))
                .filter_map(|(k, _)| match k {
                    rustpress_phpser::Key::Str(s) => Some(String::from_utf8_lossy(s).into_owned()),
                    rustpress_phpser::Key::Int(_) => None,
                })
                .filter(|r| names.contains(r))
                .collect(),
            _ => Vec::new(),
        })
    }

    /// `format_user()`.
    async fn format_ability_user(
        &self,
        user: &User,
        fields: &[String],
        prefix: &str,
    ) -> Result<Value> {
        let me = self.user().map_or(0, |u| u.id);
        let sensitive = me == user.id || self.can("edit_users");
        let wanted = |path: &str| crate::fields::is_included(path, fields);
        let db = &self.site.db;
        let meta = |key: &'static str| async move {
            db.user_meta(user.id, key)
                .await
                .map(Option::unwrap_or_default)
        };
        let mut data = Map::new();
        if wanted("id") {
            data.insert("id".into(), json!(user.id));
        }
        if wanted("name") {
            data.insert("name".into(), json!(user.display_name));
        }
        if wanted("description") {
            data.insert("description".into(), json!(meta("description").await?));
        }
        if wanted("url") {
            data.insert("url".into(), json!(user.user_url));
        }
        if wanted("link") {
            data.insert("link".into(), json!(self.site.author_url(user)));
        }
        if wanted("slug") {
            data.insert("slug".into(), json!(user.user_nicename));
        }
        if wanted("avatar_urls") && self.site.show_avatars() {
            data.insert("avatar_urls".into(), self.avatar_urls(&user.user_email));
        }
        if sensitive {
            if wanted("username") {
                data.insert("username".into(), json!(user.user_login));
            }
            if wanted("email") {
                let valid = rustpress_content::sanitize::is_email(&user.user_email);
                data.insert(
                    "email".into(),
                    if valid {
                        json!(user.user_email)
                    } else {
                        Value::Null
                    },
                );
            }
            if wanted("first_name") {
                data.insert("first_name".into(), json!(meta("first_name").await?));
            }
            if wanted("last_name") {
                data.insert("last_name".into(), json!(meta("last_name").await?));
            }
            if wanted("nickname") {
                data.insert("nickname".into(), json!(meta("nickname").await?));
            }
            if wanted("locale") {
                let locale = meta("locale").await?;
                data.insert(
                    "locale".into(),
                    json!(if locale.is_empty() {
                        self.site.locale()
                    } else {
                        locale
                    }),
                );
            }
            let mut registered = Map::new();
            let timestamp =
                rustpress_core::datetime::SiteTimezone::gmt_timestamp(&user.user_registered);
            if wanted("registered.site") {
                registered.insert(
                    "site".into(),
                    timestamp.map_or(Value::Null, |t| json!(self.site.timezone.format("c", t))),
                );
            }
            if wanted("registered.gmt") {
                let utc = rustpress_core::datetime::SiteTimezone::utc();
                registered.insert(
                    "gmt".into(),
                    timestamp.map_or(Value::Null, |t| json!(utc.format("c", t))),
                );
            }
            if !registered.is_empty() {
                data.insert("registered".into(), Value::Object(registered));
            }
            if wanted("roles") {
                data.insert(
                    "roles".into(),
                    json!(self.user_roles(user.id, prefix).await?),
                );
            }
        }
        Ok(Value::Object(data))
    }
}

/// `(bool) $value` of an unserialized value.
fn php_truthy(value: &rustpress_phpser::Value) -> bool {
    use rustpress_phpser::Value as Php;
    match value {
        Php::Null | Php::Bool(false) | Php::Int(0) => false,
        Php::Float(f) => *f != 0.0,
        Php::Str(s) => !s.is_empty() && s != b"0",
        Php::Array(items) => !items.is_empty(),
        _ => true,
    }
}

/// `prepare_output()`.
pub(crate) fn output(items: Vec<Value>, total: i64, total_pages: i64) -> Value {
    json!({"items": items, "pagination": {"total": total, "total_pages": total_pages}})
}
