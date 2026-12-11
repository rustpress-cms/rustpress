//! `core/content-query` (WordPress 7.2, `WP_Abilities_Content`): the readable posts of a post type exposed to
//! abilities (`show_in_abilities`: posts and pages), filtered by IDs, slugs, status, author and parent, with the
//! fields asked for.

use std::collections::HashMap;
use std::sync::Arc;

use rustpress_auth::TypeCaps;
use rustpress_blocks::content::{the_content, the_title_for};
use rustpress_core::formatting::{convert_chars, wpautop};
use rustpress_core::slug::sanitize_title_save;
use rustpress_db::{Post, PostQuery, User};
use serde_json::{Map, Value, json};

use crate::abilities_users::{input_object, invalid_filter, output, parse_filter_int};
use crate::error::{Msg, RestError};
use crate::schema::wp_parse_list;
use crate::util::env;
use crate::{Rest, Result};

const DEFAULT_PER_PAGE: i64 = 10;
const MAX_PER_PAGE: i64 = 100;
const DEFAULT_FIELDS: &[&str] = &["id", "type", "status", "date", "slug", "title.rendered"];
/// The post types registered with `show_in_abilities`.
const EXPOSED_TYPES: &[&str] = &["post", "page"];
/// `get_post_stati( array( 'internal' => false ) )`.
const STATUSES: &[&str] = &["publish", "future", "draft", "pending", "private"];

/// `get_exposed_post_type()`.
fn exposed_type(value: Option<&Value>) -> Option<&'static str> {
    let name = value?.as_str()?;
    EXPOSED_TYPES.iter().copied().find(|t| *t == name)
}

/// `parse_list_input()`: the strings of a list or comma separated string.
fn parse_list_input(input: &Map<String, Value>, key: &str) -> Vec<String> {
    let value = match input.get(key) {
        Some(Value::String(s)) => Value::String(s.clone()),
        Some(Value::Number(n)) => Value::String(n.to_string()),
        Some(Value::Bool(b)) => Value::String(if *b { "1".into() } else { String::new() }),
        Some(v @ (Value::Array(_) | Value::Object(_))) => v.clone(),
        _ => return Vec::new(),
    };
    let items = match wp_parse_list(&value) {
        Value::Array(items) => items,
        Value::Object(map) => map.into_iter().map(|(_, v)| v).collect(),
        _ => Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|v| match v {
            Value::String(s) => Some(s),
            _ => None,
        })
        .collect()
}

/// `sanitize_key()`.
fn sanitize_key(key: &str) -> String {
    key.to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

/// `get_requested_statuses()`.
fn requested_statuses(where_: &Map<String, Value>) -> Vec<String> {
    parse_list_input(where_, "status")
        .iter()
        .map(|s| sanitize_key(s))
        .collect()
}

/// `rest_is_field_included()`.
fn field_requested(path: &str, fields: &[String]) -> bool {
    fields.iter().any(|accepted| {
        accepted == path
            || accepted.starts_with(&format!("{path}."))
            || path.starts_with(&format!("{accepted}."))
    })
}

impl Rest<'_> {
    /// `can_query_status()`.
    fn can_query_status(&self, status: &str, post_type: &str) -> bool {
        matches!(status, "publish" | "private") || self.can(&TypeCaps::of(post_type).edit_posts)
    }

    /// `WP_Abilities_Content::check_permission()`.
    pub(crate) fn content_query_permitted(&self, input: &Map<String, Value>) -> bool {
        if self.user().is_none() {
            return false;
        }
        let Some(where_) = input_object(input, "where") else {
            return true;
        };
        let Some(post_type) = exposed_type(where_.get("type")) else {
            return false;
        };
        requested_statuses(&where_)
            .iter()
            .all(|s| self.can_query_status(s, post_type))
    }

    /// `WP_Abilities_Content::execute_content_query()`.
    pub(crate) async fn content_query(
        &self,
        input: &Map<String, Value>,
    ) -> Result<std::result::Result<Value, RestError>> {
        let fields: Vec<String> = {
            let list = parse_list_input(input, "fields");
            if list.is_empty() {
                DEFAULT_FIELDS.iter().map(|f| (*f).to_owned()).collect()
            } else {
                list
            }
        };
        let filter = |param: &str, message: Msg| {
            Ok(Err(invalid_filter(
                "content_invalid_filter",
                param,
                message,
            )))
        };
        let Some(where_) = input_object(input, "where") else {
            return filter("where", Msg::new("The where filter must be an object."));
        };
        let pagination = input_object(input, "pagination").unwrap_or_default();
        let page = parse_filter_int(pagination.get("page").unwrap_or(&json!(1)), 1).unwrap_or(1);

        let Some(post_type) = exposed_type(where_.get("type")) else {
            return Ok(Err(RestError::new(
                "content_not_found",
                "The requested content was not found.",
                404,
            )));
        };
        let hierarchical = post_type == "page";

        let mut parent = None;
        if let Some(value) = where_.get("parent").filter(|v| !v.is_null()) {
            if !hierarchical {
                return filter(
                    "where[parent]",
                    Msg::new("The parent filter is only supported for hierarchical post types."),
                );
            }
            match parse_filter_int(value, 0) {
                Some(p) => parent = Some(p as u64),
                None => {
                    return filter(
                        "where[parent]",
                        Msg::new("The parent filter must be a non-negative integer."),
                    );
                }
            }
        }

        // `None`: no author filter; `Some(None)`: matches no post.
        let mut author: Option<Option<u64>> = None;
        if where_.contains_key("author") {
            if !self.site.post_type_supports(post_type, "author") {
                return filter(
                    "where[author]",
                    Msg::new(
                        "The %s filter is only supported for post types that support authors.",
                    )
                    .with(&["author"]),
                );
            }
            let object = input_object(&where_, "author").unwrap_or_default();
            if object.is_empty() || object.keys().any(|k| k != "id" && k != "slug") {
                return filter(
                    "where[author]",
                    Msg::new("The %s filter must be an object with an id or a slug.")
                        .with(&["author"]),
                );
            }
            let mut id = None;
            if let Some(value) = object.get("id") {
                match parse_filter_int(value, 1) {
                    Some(i) => id = Some(i as u64),
                    None => {
                        return filter(
                            "where[author][id]",
                            Msg::new("The %s ID must be a positive integer.").with(&["author"]),
                        );
                    }
                }
            }
            author = Some(id);
            if let Some(slug) = object.get("slug") {
                let Some(slug) = slug.as_str().filter(|s| !s.is_empty()) else {
                    return filter(
                        "where[author][slug]",
                        Msg::new("The %s slug must be a non-empty string.").with(&["author"]),
                    );
                };
                let mut memo = HashMap::new();
                let user = match self.site.db.user_by_nicename(slug).await? {
                    Some(user) => self.visible_author(user.id, &mut memo).await?,
                    None => None,
                };
                author = Some(match user {
                    Some(user) if id.is_none_or(|i| i == user.id) => Some(user.id),
                    _ => None,
                });
            }
        }

        let mut ids = None;
        if let Some(value) = where_.get("ids").filter(|v| !v.is_null()) {
            let list: Vec<i64> = match value {
                Value::String(_) => match wp_parse_list(value) {
                    Value::Array(items) => items,
                    _ => Vec::new(),
                },
                Value::Number(_) => vec![value.clone()],
                Value::Array(items) => items.clone(),
                Value::Object(map) => map.values().cloned().collect(),
                _ => Vec::new(),
            }
            .iter()
            .filter_map(|v| parse_filter_int(v, 1))
            .fold(Vec::new(), |mut acc, id| {
                if !acc.contains(&id) {
                    acc.push(id);
                }
                acc
            });
            if list.is_empty() {
                return filter(
                    "where[ids]",
                    Msg::new("The %s filter must list one or more valid post IDs.").with(&["ids"]),
                );
            }
            ids = Some(list);
        }

        let mut slugs = None;
        if where_.get("slugs").is_some_and(|v| !v.is_null()) {
            let locale = self.site.locale();
            let mut list: Vec<String> = Vec::new();
            for slug in parse_list_input(&where_, "slugs") {
                let slug = sanitize_title_save(&slug, &locale);
                if !slug.is_empty() && !list.contains(&slug) {
                    list.push(slug);
                }
            }
            if list.is_empty() {
                return filter(
                    "where[slugs]",
                    Msg::new("The %s filter must list one or more valid post slugs.")
                        .with(&["slugs"]),
                );
            }
            slugs = Some(list);
        }

        let mut statuses = requested_statuses(&where_);
        if where_.get("status").is_some_and(|v| !v.is_null()) && statuses.is_empty() {
            return filter(
                "where[status]",
                Msg::new("The %s filter must list one or more post statuses.").with(&["status"]),
            );
        }
        if statuses.iter().any(|s| !STATUSES.contains(&s.as_str())) {
            return filter(
                "where[status]",
                Msg::new("The %s filter must list valid post statuses.").with(&["status"]),
            );
        }

        let lists_posts = ids.is_some() || slugs.is_some();
        let per_page = MAX_PER_PAGE.min(
            pagination
                .get("per_page")
                .and_then(|v| parse_filter_int(v, 1))
                .unwrap_or(if lists_posts {
                    MAX_PER_PAGE
                } else {
                    DEFAULT_PER_PAGE
                }),
        );

        // `normalize_statuses()`.
        if statuses.is_empty() {
            if lists_posts {
                statuses = STATUSES
                    .iter()
                    .filter(|s| self.can_query_status(s, post_type))
                    .map(|s| (*s).to_owned())
                    .collect();
            } else {
                statuses = vec!["publish".to_owned()];
            }
        }

        let Some(author) = author.map_or(Some(None), |a| a.map(Some)) else {
            return Ok(Ok(output(Vec::new(), 0, 0)));
        };

        // `WP_Query` with `perm => readable`: private posts of others need `read_private_posts`.
        let caps = TypeCaps::of(post_type);
        let me = self.user().map_or(0, |u| u.id);
        let mut query = PostQuery {
            post_types: vec![post_type.to_owned()],
            statuses: Vec::new(),
            limit: Some(per_page as u64),
            offset: (page as u64 - 1).saturating_mul(per_page as u64),
            ..Default::default()
        };
        let private = statuses.iter().any(|s| s == "private");
        let mut others: Vec<String> = statuses
            .iter()
            .filter(|s| *s != "private")
            .cloned()
            .collect();
        others.sort();
        others.dedup();
        if !private || self.can(&caps.read_private) {
            query.statuses = statuses.clone();
        } else if others.is_empty() {
            query.statuses = vec!["private".to_owned()];
            query.author = Some(me);
        } else {
            query.statuses = others;
            query.private_author = Some(me);
        }
        if let Some(ids) = &ids {
            query.ids = ids.iter().map(|i| *i as u64).collect();
        }
        if let Some(slugs) = slugs {
            query.names = slugs;
        }
        if let Some(author) = author {
            if query.author.is_some() {
                query.author_in = vec![author];
            } else {
                query.author = Some(author);
            }
        }
        query.parent = parent;

        let db = &self.site.db;
        let total = db.count_posts(&query).await? as i64;
        let total_pages = (total + per_page - 1) / per_page;
        if total > 0 && page > total_pages {
            return Ok(Err(RestError::new(
                "content_invalid_page_number",
                "The page number requested is larger than the number of pages available.",
                404,
            )));
        }
        let posts = db.posts(&query).await?;
        db.prime_loop(&posts).await?;
        let mut memo = HashMap::new();
        let mut items = Vec::new();
        for post in &posts {
            if post.post_type != post_type || !self.content_readable(post) {
                continue;
            }
            items.push(self.format_content_post(post, &fields, &mut memo).await?);
        }
        Ok(Ok(output(items, total, total_pages)))
    }

    /// `check_read_permission()` of the content abilities, for posts and pages.
    fn content_readable(&self, post: &Post) -> bool {
        post.post_status == "publish" || self.can_read_post(post)
    }

    /// `get_visible_author()`: the user, if the current user may see them.
    async fn visible_author(
        &self,
        user_id: u64,
        memo: &mut HashMap<u64, bool>,
    ) -> Result<Option<User>> {
        let Some(user) = self.site.db.user(user_id).await? else {
            return Ok(None);
        };
        let me = self.user().map_or(0, |u| u.id);
        if me == user_id || self.can("list_users") || self.can("edit_users") {
            return Ok(Some(user));
        }
        if let std::collections::hash_map::Entry::Vacant(slot) = memo.entry(user_id) {
            // `count_user_posts( $user_id, $viewable_exposed_types )`: published posts, and private posts where the
            // current user may read them.
            let mut count = 0;
            for post_type in EXPOSED_TYPES {
                let mut statuses = vec!["publish".to_owned()];
                if self.can(&TypeCaps::of(post_type).read_private) {
                    statuses.push("private".to_owned());
                }
                let query = PostQuery {
                    post_types: vec![(*post_type).to_owned()],
                    statuses,
                    author: Some(user_id),
                    ..Default::default()
                };
                count += self.site.db.count_posts(&query).await?;
            }
            slot.insert(count > 0);
        }
        Ok(memo[&user_id].then_some(user))
    }

    /// `format_post()` and `build_post_fields()`.
    async fn format_content_post(
        &self,
        post: &Post,
        fields: &[String],
        memo: &mut HashMap<u64, bool>,
    ) -> Result<Value> {
        let can_edit = self.can_edit_post(post);
        let protected = !post.post_password.is_empty() && !can_edit;
        let wanted = |path: &str| field_requested(path, fields);
        let post_type = post.post_type.as_str();
        let mut data = Map::new();
        data.insert("id".into(), json!(post.id));
        if wanted("type") {
            data.insert("type".into(), json!(post_type));
        }
        if wanted("status") {
            data.insert("status".into(), json!(post.post_status));
        }
        for (field, local, gmt) in [
            ("date", &post.post_date, &post.post_date_gmt),
            ("modified", &post.post_modified, &post.post_modified_gmt),
        ] {
            let mut dates = Map::new();
            if wanted(&format!("{field}.site")) {
                dates.insert("site".into(), self.format_post_date(local, None));
            }
            if wanted(&format!("{field}.gmt")) {
                dates.insert("gmt".into(), self.format_post_date(local, Some(gmt)));
            }
            if !dates.is_empty() {
                data.insert(field.into(), Value::Object(dates));
            }
        }
        if wanted("slug") {
            data.insert("slug".into(), json!(post.post_name));
        }
        if wanted("link") {
            data.insert("link".into(), json!(self.site.permalink(post).await?));
        }

        let env = env(self);
        // The password is unlocked for editors (`allow_password_content()`).
        let open = Arc::new(Post {
            post_password: if can_edit {
                String::new()
            } else {
                post.post_password.clone()
            },
            ..post.clone()
        });
        for (field, feature) in [
            ("title", "title"),
            ("excerpt", "excerpt"),
            ("content", "editor"),
        ] {
            if !wanted(field) || !self.site.post_type_supports(post_type, feature) {
                continue;
            }
            let protectable = field != "title";
            let mut value = Map::new();
            if can_edit && wanted(&format!("{field}.raw")) {
                let raw = match field {
                    "title" => &post.post_title,
                    "excerpt" => &post.post_excerpt,
                    _ => &post.post_content,
                };
                value.insert("raw".into(), json!(raw));
            }
            if wanted(&format!("{field}.rendered")) {
                let rendered = if protectable && protected {
                    String::new()
                } else {
                    match field {
                        "title" => {
                            // `protected_title_format` and `private_title_format` are `%s`.
                            let plain = Post {
                                post_password: String::new(),
                                post_status: "publish".into(),
                                ..post.clone()
                            };
                            the_title_for(self.site, &plain)
                        }
                        "excerpt" => {
                            let raw = self.excerpt(&env, &open).await?;
                            wpautop(&convert_chars(&self.site.texturize(&raw)))
                        }
                        _ => the_content(&env, &open, &post.post_content).await?,
                    }
                };
                value.insert("rendered".into(), json!(rendered));
            }
            if protectable && wanted(&format!("{field}.protected")) {
                value.insert("protected".into(), json!(!post.post_password.is_empty()));
            }
            if !value.is_empty() {
                data.insert(field.into(), Value::Object(value));
            }
        }

        if wanted("author") && self.site.post_type_supports(post_type, "author") {
            let user = if wanted("author.name") || wanted("author.slug") {
                self.visible_author(post.post_author, memo).await?
            } else {
                None
            };
            let mut author = Map::new();
            if wanted("author.id") {
                author.insert("id".into(), json!(post.post_author));
            }
            if wanted("author.name") {
                author.insert("name".into(), json!(user.as_ref().map(|u| &u.display_name)));
            }
            if wanted("author.slug") {
                author.insert(
                    "slug".into(),
                    json!(user.as_ref().map(|u| &u.user_nicename)),
                );
            }
            if !author.is_empty() {
                data.insert("author".into(), Value::Object(author));
            }
        }
        if wanted("parent") && post_type == "page" {
            data.insert("parent".into(), json!(post.post_parent));
        }
        Ok(Value::Object(data))
    }

    /// `format_date()`: ISO 8601 (`c`) in the site's timezone, or in UTC from the GMT column (the local date
    /// converted when that is empty).
    fn format_post_date(&self, local: &str, gmt: Option<&str>) -> Value {
        const ZERO: &str = "0000-00-00 00:00:00";
        let tz = &self.site.timezone;
        match gmt {
            None => {
                if local.is_empty() || local == ZERO {
                    return Value::Null;
                }
                tz.local_timestamp(local)
                    .map_or(Value::Null, |ts| json!(tz.format("c", ts)))
            }
            Some(gmt) => {
                let ts = if gmt.is_empty() || gmt == ZERO {
                    if local.is_empty() || local == ZERO {
                        return Value::Null;
                    }
                    tz.local_timestamp(local)
                } else {
                    rustpress_core::datetime::SiteTimezone::gmt_timestamp(gmt)
                };
                ts.and_then(|ts| chrono::DateTime::<chrono::Utc>::from_timestamp(ts, 0))
                    .map_or(Value::Null, |d| {
                        json!(d.format("%Y-%m-%dT%H:%M:%S+00:00").to_string())
                    })
            }
        }
    }
}
