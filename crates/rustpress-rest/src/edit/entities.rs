//! `wp/v2/entity-fields` and `wp/v2/entity-actions` (WordPress 7.2): the DataViews fields and actions of an entity, as
//! `WP_REST_Entity_Fields_Controller` and `WP_REST_Entity_Actions_Controller` list them from
//! `WP_Entity_Fields_Registry` and `WP_Entity_Actions_Registry`.
//!
//! WordPress registers its own on `wp_entity_fields_api_init` (`wp_register_core_field_collections()`) and
//! `wp_entity_actions_api_init` (`register_core_entity_actions()`), from the definitions in
//! `wp-includes/build/scripts/core-fields` and `core-actions`. Those are read from the reference into
//! `entity_definitions.json` (`dev/gen-entity-definitions.sh`) with their messages untranslated; the registration
//! steps are ported here. Plugins never register any, since their PHP does not run.

use serde_json::{Map, Value, json};

use super::Args;
use super::templates::TKind;
use super::types::{core_types, taxonomy_caps};
use crate::error::{Msg, RestError};
use crate::{Outcome, Resp, Rest, Result};

fn definitions() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../entity_definitions.json"))
            .expect("the entity definitions are valid JSON")
    })
}

/// Which registry a request reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Fields,
    Actions,
}

impl Which {
    fn items_key(self) -> &'static str {
        match self {
            Which::Fields => "fields",
            Which::Actions => "actions",
        }
    }
}

/// The fields or actions of one entity, as the registry holds them: in registration order, with the script modules
/// and the ids each applies to.
struct Entity {
    which: Which,
    items: Vec<Map<String, Value>>,
    modules: Vec<(String, Vec<String>)>,
}

impl Entity {
    fn new(which: Which) -> Self {
        Self {
            which,
            items: Vec::new(),
            modules: Vec::new(),
        }
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|i| i["id"] == id)
    }

    /// `register()`: definitions whose id is taken (or repeated) are skipped; the rest get their `origin`.
    fn register(
        &mut self,
        origin: &str,
        definitions: Vec<Map<String, Value>>,
        module: Option<&str>,
    ) {
        let mut ids = Vec::new();
        for mut definition in definitions {
            let Some(id) = definition
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_owned)
            else {
                continue;
            };
            if self.position(&id).is_some() {
                continue;
            }
            if self.which == Which::Actions {
                // `report_invalid_values()`: the JavaScript parts cannot be registered in PHP.
                for property in ["callback", "RenderModal", "isEligible"] {
                    definition.shift_remove(property);
                }
            }
            let origin = match self.which {
                Which::Fields => json!({"registeredBy": origin, "updatedBy": []}),
                Which::Actions => json!({"registeredBy": origin}),
            };
            definition.insert("origin".into(), origin);
            self.items.push(definition);
            ids.push(id);
        }
        self.add_module(&ids, module);
    }

    /// `WP_Entity_Fields_Registry::update()`: merges into registered fields and notes who updated them.
    fn update(&mut self, origin: &str, definitions: Vec<Map<String, Value>>, module: Option<&str>) {
        let mut ids: Vec<String> = Vec::new();
        for definition in definitions {
            let Some(id) = definition
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_owned)
            else {
                continue;
            };
            let Some(pos) = self.position(&id) else {
                continue;
            };
            let registered = &mut self.items[pos];
            let mut field_origin = registered.get("origin").cloned().unwrap_or(Value::Null);
            if let Some(Value::Array(updated)) = field_origin.get_mut("updatedBy")
                && !updated.iter().any(|o| o == origin)
            {
                updated.push(Value::from(origin));
            }
            // `array_merge( $registered, $field, array( 'origin' => $origin ) )`: known keys keep their place.
            for (key, value) in definition {
                registered.insert(key, value);
            }
            registered.insert("origin".into(), field_origin);
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        self.add_module(&ids, module);
    }

    /// `unregister()`: all of them without ids.
    fn unregister(&mut self, ids: Option<&[&str]>) {
        let Some(ids) = ids else {
            self.items.clear();
            self.modules.clear();
            return;
        };
        let removed: Vec<String> = self
            .items
            .iter()
            .filter_map(|i| i["id"].as_str())
            .filter(|id| ids.contains(id))
            .map(str::to_owned)
            .collect();
        if removed.is_empty() {
            return;
        }
        self.items.retain(|i| {
            !i["id"]
                .as_str()
                .is_some_and(|id| removed.iter().any(|r| r == id))
        });
        for (_, module_ids) in &mut self.modules {
            module_ids.retain(|id| !removed.contains(id));
        }
        self.modules
            .retain(|(_, module_ids)| !module_ids.is_empty());
    }

    fn add_module(&mut self, ids: &[String], module: Option<&str>) {
        let Some(module) = module else {
            return;
        };
        if ids.is_empty() {
            return;
        }
        let pos = match self.modules.iter().position(|(m, _)| m == module) {
            Some(pos) => pos,
            None => {
                self.modules.push((module.to_owned(), Vec::new()));
                self.modules.len() - 1
            }
        };
        let module_ids = &mut self.modules[pos].1;
        for id in ids {
            if !module_ids.contains(id) {
                module_ids.push(id.clone());
            }
        }
    }

    fn into_response(self, kind: &str, name: &str) -> Value {
        let key = self.which.items_key();
        let modules: Vec<Value> = self
            .modules
            .into_iter()
            .map(|(id, ids)| {
                let mut module = Map::new();
                module.insert("id".into(), Value::from(id));
                module.insert(key.into(), json!(ids));
                Value::Object(module)
            })
            .collect();
        let mut data = Map::new();
        data.insert("kind".into(), Value::from(kind));
        data.insert("name".into(), Value::from(name));
        data.insert(
            key.into(),
            Value::Array(self.items.into_iter().map(Value::Object).collect()),
        );
        data.insert("script_modules".into(), Value::Array(modules));
        Value::Object(data)
    }
}

/// `get_post_format_strings()`, untranslated, in its order.
const POST_FORMATS: &[(&str, &str)] = &[
    ("standard", "Standard"),
    ("aside", "Aside"),
    ("chat", "Chat"),
    ("gallery", "Gallery"),
    ("link", "Link"),
    ("image", "Image"),
    ("quote", "Quote"),
    ("status", "Status"),
    ("video", "Video"),
    ("audio", "Audio"),
];

/// PHP's `strcasecmp()`: bytes compared with ASCII letters folded to lower case.
fn strcasecmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

impl Rest<'_> {
    /// The messages of a definition in the language of the site: `{"__": text}` is `__( text )`, `{"_x": [text,
    /// context]}` is `_x( text, context )`.
    fn translate_definition(&self, value: &Value) -> Value {
        match value {
            Value::Object(map) if map.len() == 1 && map.contains_key("__") => {
                Value::from(self.site.tr(map["__"].as_str().unwrap_or_default()))
            }
            Value::Object(map) if map.len() == 1 && map.contains_key("_x") => {
                let text = map["_x"][0].as_str().unwrap_or_default();
                let context = map["_x"][1].as_str().unwrap_or_default();
                Value::from(self.site.trx(text, context))
            }
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), self.translate_definition(v)))
                    .collect(),
            ),
            Value::Array(items) => {
                Value::Array(items.iter().map(|v| self.translate_definition(v)).collect())
            }
            other => other.clone(),
        }
    }

    /// The fields of a folder of `core-fields`, in the order of their folders.
    fn collection_fields(&self, slug: &str) -> Vec<Map<String, Value>> {
        definitions()["fields"][slug]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|f| match self.translate_definition(f) {
                        Value::Object(map) => Some(map),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `wp_register_entity_field_collection()` of a folder of `core-fields`, for the entity asked about.
    fn register_collection(&self, entity: &mut Entity, slug: &str, kind: &str, name: &str) {
        let config = &definitions()["collections"][slug];
        if config["kind"] != kind || config["name"] != name {
            return;
        }
        entity.register(
            config["origin"].as_str().unwrap_or("core"),
            self.collection_fields(slug),
            config["module"].as_str(),
        );
    }

    /// The `supports` of a post type with REST routes, as `get_all_post_type_supports()` has them.
    fn entity_type_supports(&self, name: &str) -> Map<String, Value> {
        let supports = core_types()
            .get(name)
            .and_then(|t| t.get("supports"))
            .cloned()
            .unwrap_or_else(|| self.type_supports(name));
        let mut supports = match supports {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        for feature in ["comments", "trackbacks"] {
            if self.site.plugins.removes_post_type_support(name, feature) {
                supports.shift_remove(feature);
            }
        }
        supports
    }

    /// The `format` field: the formats of the theme with their labels, sorted by label.
    fn format_elements(&self) -> Value {
        let theme_formats = self.theme.post_formats();
        let mut elements: Vec<(String, String)> = Vec::new();
        for format in std::iter::once("standard").chain(theme_formats.iter().map(String::as_str)) {
            if elements.iter().any(|(value, _)| value == format) {
                continue;
            }
            if let Some((value, label)) = POST_FORMATS.iter().find(|(v, _)| *v == format) {
                elements.push(((*value).to_owned(), self.site.trx(label, "Post format")));
            }
        }
        // `usort()` is stable.
        elements.sort_by(|a, b| strcasecmp(&a.1, &b.1));
        Value::Array(
            elements
                .into_iter()
                .map(|(value, label)| json!({"value": value, "label": label}))
                .collect(),
        )
    }

    /// `wp_register_core_post_type_supports_fields()` for one post type.
    fn post_type_supports_fields(&self, name: &str) -> Vec<Map<String, Value>> {
        let Some(entry) = self.type_entries().into_iter().find(|e| e.name == name) else {
            return Vec::new();
        };
        let supports = self.entity_type_supports(name);
        let has = |feature: &str| supports.contains_key(feature);
        let notes = supports.get("editor").is_some_and(|editor| {
            editor.as_array().is_some_and(|args| {
                args.iter().any(|a| {
                    a.get("notes")
                        .is_some_and(|n| !matches!(n, Value::Null | Value::Bool(false)))
                })
            })
        });
        let block_theme = rustpress_blocks::env::ThemeAccess::is_block_theme(self.theme);
        let thumbnails = block_theme || self.theme.adds_theme_support("post-thumbnails");
        let applies = |id: &str| match id {
            "author" => has("author"),
            "comment_status" => has("comments"),
            "discussion" => has("comments") || has("trackbacks"),
            "excerpt" => has("excerpt"),
            "featured_media" => has("thumbnail") && thumbnails,
            "format" => has("post-formats") && self.theme.adds_theme_support("post-formats"),
            "notesCount" => notes,
            "parent" => entry.hierarchical && has("page-attributes"),
            "ping_status" => has("trackbacks"),
            "post-content-info" => has("editor"),
            "slug" => self.site.is_post_type_viewable(name),
            "sticky" => name == "post",
            "title" => has("title"),
            "date" | "last_edited_date" | "password" | "publish_date" | "scheduled_date"
            | "status" | "template" => true,
            _ => false,
        };
        self.collection_fields("post_type_supports")
            .into_iter()
            .filter(|f| f["id"].as_str().is_some_and(applies))
            .map(|mut f| {
                if f["id"] == "format" {
                    f.insert("elements".into(), self.format_elements());
                }
                f
            })
            .collect()
    }

    /// The registry after `wp_register_core_field_collections()`, for one entity.
    fn entity_fields(&self, kind: &str, name: &str) -> Entity {
        let mut entity = Entity::new(Which::Fields);
        let post_type = |n: &str| kind == "postType" && name == n;
        if kind == "postType" {
            let fields = self.post_type_supports_fields(name);
            if !fields.is_empty() {
                entity.register(
                    "core",
                    fields,
                    Some("@wordpress/core-fields/post_type_supports"),
                );
            }
        }
        if post_type("page") {
            entity.unregister(Some(&["title"]));
        }
        self.register_collection(&mut entity, "page", kind, name);
        let design: &[&str] = &[
            "author",
            "date",
            "excerpt",
            "password",
            "post-content-info",
            "publish_date",
            "scheduled_date",
            "slug",
            "status",
            "template",
            "title",
        ];
        if post_type("wp_template") {
            entity.unregister(Some(design));
        }
        self.register_collection(&mut entity, "wp_template", kind, name);
        if post_type("wp_template_part") {
            entity.unregister(Some(design));
        }
        self.register_collection(&mut entity, "wp_template_part", kind, name);
        if post_type("wp_block") {
            entity.unregister(Some(&[
                "date",
                "excerpt",
                "password",
                "publish_date",
                "scheduled_date",
                "slug",
                "status",
                "template",
                "title",
            ]));
        }
        self.register_collection(&mut entity, "wp_block", kind, name);
        if post_type("wp_block") && self.entity_type_supports("wp_block").contains_key("author") {
            // Patterns are sorted client-side, where the author's ID isn't a useful order.
            let mut author = Map::new();
            author.insert("id".into(), Value::from("author"));
            author.insert("enableSorting".into(), Value::Bool(false));
            entity.update("core", vec![author], None);
        }
        if post_type("attachment") {
            entity.unregister(None);
        }
        self.register_collection(&mut entity, "attachment", kind, name);
        if post_type("wp_navigation") {
            entity.unregister(Some(&[
                "date",
                "password",
                "post-content-info",
                "publish_date",
                "scheduled_date",
                "slug",
                "status",
                "template",
            ]));
        }
        self.register_collection(&mut entity, "root_site", kind, name);
        entity
    }

    /// The registry after `register_core_entity_actions()`, for one entity.
    async fn entity_actions(&self, kind: &str, name: &str) -> Result<Entity> {
        let mut entity = Entity::new(Which::Actions);
        if kind != "postType" || !self.type_entries().iter().any(|e| e.name == name) {
            return Ok(entity);
        }
        // `IS_GUTENBERG_PLUGIN` is never defined here.
        let is_gutenberg = false;
        let block_theme = rustpress_blocks::env::ThemeAccess::is_block_theme(self.theme);
        let design = matches!(name, "wp_block" | "wp_template" | "wp_template_part");
        let supports = self.entity_type_supports(name);
        let has = |feature: &str| supports.contains_key(feature);
        let can_create = self.can(&self.entity_type_cap(name, "create_posts"));
        let can_set_homepage = name == "page"
            && self.can("manage_options")
            && self
                .block_templates(
                    TKind::Template,
                    None,
                    None,
                    None,
                    &["front-page".to_owned()],
                )
                .await?
                .is_empty();
        let applies: [(&str, bool); 15] = [
            (
                "post_type_supports/view-post",
                self.site.is_post_type_viewable(name),
            ),
            ("post_type_supports/view-post-revisions", has("revisions")),
            (
                "post_type_supports/duplicate-post",
                is_gutenberg && can_create && !design,
            ),
            (
                "wp_template_part/duplicate-template-part",
                name == "wp_template_part" && can_create && block_theme,
            ),
            (
                "wp_block/duplicate-pattern",
                name == "wp_block" && can_create,
            ),
            ("post_type_supports/rename-post", has("title")),
            ("post_type_supports/order-pages", has("page-attributes")),
            ("wp_block/export-pattern", name == "wp_block"),
            ("post_type_supports/restore", true),
            ("post_type_supports/reset-post", true),
            ("post_type_supports/delete-post", true),
            ("post_type_supports/move-to-trash", true),
            ("post_type_supports/permanently-delete", true),
            ("page/set-as-homepage", can_set_homepage),
            ("page/set-as-posts-page", can_set_homepage),
        ];
        for (key, _) in applies.iter().filter(|(_, applies)| *applies) {
            let Value::Object(definition) =
                self.translate_definition(&definitions()["actions"][*key])
            else {
                continue;
            };
            let module = key.split('/').next().unwrap_or_default();
            entity.register(
                "core",
                vec![definition],
                Some(&format!("@wordpress/core-actions/{module}")),
            );
        }
        Ok(entity)
    }

    /// A capability of a post type (`$post_type->cap->edit_posts`): the internal types register their own.
    fn entity_type_cap(&self, name: &str, cap: &str) -> String {
        core_types()
            .get(name)
            .and_then(|t| t["capabilities"][cap].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let caps = super::caps::TypeCaps::of(name);
                match cap {
                    "create_posts" => caps.create_posts,
                    _ => caps.edit_posts,
                }
            })
    }

    /// `get_required_capability()` of both controllers: `None` for an unknown post type or taxonomy.
    fn entity_capability(&self, kind: &str, name: &str) -> Option<String> {
        match kind {
            "postType" => self
                .type_entries()
                .iter()
                .any(|e| e.name == name)
                .then(|| self.entity_type_cap(name, "edit_posts")),
            "taxonomy" => self
                .taxonomy_entries()
                .iter()
                .any(|e| e.name == name)
                .then(|| {
                    match taxonomy_caps(name)["manage_terms"]
                        .as_str()
                        .unwrap_or("manage_categories")
                    {
                        // `map_meta_cap()`: the capabilities of tags are those of categories.
                        "manage_post_tags" => "manage_categories",
                        cap => cap,
                    }
                    .to_owned()
                }),
            "root" => Some("manage_options".to_owned()),
            _ => Some("edit_posts".to_owned()),
        }
    }

    /// `GET wp/v2/entity-fields` and `GET wp/v2/entity-actions`.
    /// The script modules of all registered entity actions and fields, without repeats. The fields of attachments
    /// are unregistered and registered again, so they come after the other post types.
    pub(crate) async fn entity_modules(&self) -> Result<(Vec<String>, Vec<String>)> {
        fn add(list: &mut Vec<String>, entity: &Entity) {
            for (module, _) in &entity.modules {
                if !list.contains(module) {
                    list.push(module.clone());
                }
            }
        }
        let names: Vec<String> = self.type_entries().into_iter().map(|e| e.name).collect();
        let (mut actions, mut fields) = (Vec::new(), Vec::new());
        for name in &names {
            add(&mut actions, &self.entity_actions("postType", name).await?);
            if name != "attachment" {
                add(&mut fields, &self.entity_fields("postType", name));
            }
        }
        if names.iter().any(|n| n == "attachment") {
            add(&mut fields, &self.entity_fields("postType", "attachment"));
        }
        add(&mut fields, &self.entity_fields("root", "site"));
        Ok((actions, fields))
    }

    pub(crate) async fn entity_route(&self, fields: bool, args: &Args) -> Result<Outcome> {
        let missing: Vec<&str> = ["kind", "name"]
            .into_iter()
            .filter(|k| !args.map.contains_key(*k))
            .collect();
        if !missing.is_empty() {
            return Ok(Err(RestError::missing_params(&missing)));
        }
        // The `args` of the route: strings of at least one character.
        for key in ["kind", "name"] {
            match &args.map[key] {
                Value::String(s) if s.is_empty() => {
                    return Ok(Err(RestError::invalid_param(
                        key,
                        Msg::new("%1$s must be at least %2$s character long.").with(&[key, "1"]),
                        "rest_too_short",
                    )));
                }
                Value::String(_) | Value::Number(_) | Value::Bool(_) => {}
                _ => {
                    return Ok(Err(RestError::invalid_param_with_data(
                        key,
                        Msg::new("%1$s is not of type %2$s.").with(&[key, "string"]),
                        "rest_invalid_type",
                        json!({"param": key}),
                    )));
                }
            }
        }
        let kind = args.str("kind").unwrap_or_default();
        let name = args.str("name").unwrap_or_default();
        let (code, message) = if fields {
            (
                "rest_entity_fields_invalid_entity",
                "Sorry, you are not allowed to read the fields of this entity.",
            )
        } else {
            (
                "rest_entity_actions_invalid_entity",
                "Sorry, you are not allowed to read the actions of this entity.",
            )
        };
        let Some(capability) = self.entity_capability(&kind, &name) else {
            return Ok(Err(RestError::new(
                code,
                "Invalid entity kind or name.",
                404,
            )));
        };
        if !self.can(&capability) {
            return Ok(Err(self.forbidden("rest_cannot_read", message)));
        }
        let entity = if fields {
            self.entity_fields(&kind, &name)
        } else {
            self.entity_actions(&kind, &name).await?
        };
        let mut resp = Resp::item(entity.into_response(&kind, &name));
        resp.allow = Some("GET".to_owned());
        Ok(Ok(resp))
    }
}
