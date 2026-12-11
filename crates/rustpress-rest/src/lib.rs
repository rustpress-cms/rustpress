//! A read-only subset of the WordPress REST API (`/wp-json/wp/v2/...`) for
//! anonymous visitors: posts, pages, media, categories, tags, users and
//! comments, with `_fields`, `_embed` and the pagination headers.
//!
//! Everything that needs a login (the `edit` context, drafts, writes) answers
//! with the same 401 errors WordPress gives to anonymous requests.

mod abilities;
mod abilities_content;
mod abilities_users;
mod comments;
mod directory;
pub mod edit;
mod error;
mod fields;
mod media;
mod meta;
mod oembed;
mod params;
mod posts;
mod schema;
mod terms;
mod users;
mod util;

use rustpress_blocks::Registry;
use rustpress_blocks::php_json;
use rustpress_core::{QueryResult, Site};
use rustpress_theme::Theme;
use serde_json::{Map, Value};

pub use error::{Msg, RestError};
pub use params::Params;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Db(#[from] rustpress_db::Error),
    #[error(transparent)]
    Core(#[from] rustpress_core::Error),
    #[error(transparent)]
    Blocks(#[from] rustpress_blocks::Error),
    #[error(transparent)]
    Theme(#[from] rustpress_theme::Error),
    #[error(transparent)]
    Content(#[from] rustpress_content::content::ContentError),
}

pub type Result<T> = std::result::Result<T, Error>;

/// What a route of a plugin or theme serves.
enum Custom {
    PostType(String),
    Taxonomy(String),
}

/// The result of one request: status, headers (without `Content-Length`) and the JSON text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// A file that is sent instead of the text (`wp-block-editor/v1/export`).
    pub bytes: Vec<u8>,
}

/// The data of a successful endpoint call.
pub(crate) struct Resp {
    pub data: Value,
    pub total: Option<u64>,
    pub total_pages: Option<u64>,
    /// Value of the `Link` header (pagination).
    pub link: Option<String>,
    /// The permalink of a single post or page, sent as `Link: <...>; rel="alternate"`.
    pub alternate: Option<String>,
    /// A response that is sent as XML instead of JSON (`oembed/1.0/embed?format=xml`).
    pub xml: Option<String>,
    /// The status when it is not 200 (`201` after creating something).
    pub status: Option<u16>,
    /// The `Allow` header of an authenticated response (default: `GET`).
    pub allow: Option<String>,
    /// The `Location` header of a created item.
    pub location: Option<String>,
    /// A file to download: its bytes and the name it is saved under.
    pub download: Option<(Vec<u8>, String)>,
}

impl Resp {
    pub fn item(data: Value) -> Self {
        Self {
            data,
            total: None,
            total_pages: None,
            link: None,
            alternate: None,
            xml: None,
            status: None,
            allow: None,
            location: None,
            download: None,
        }
    }
}

pub(crate) type Outcome = std::result::Result<Resp, RestError>;

/// Where an object keeps the links of plugins while `_fields` leaves out `_links`.
pub(crate) const PLUGIN_LINKS: &str = "_rustpress_plugin_links";

pub struct Rest<'a> {
    pub(crate) site: &'a Site,
    pub(crate) theme: &'a Theme,
    pub(crate) registry: &'a Registry,
    pub(crate) blank: QueryResult,
    /// The render state that PHP keeps in static variables for the whole request (unique ids, ...).
    pub(crate) state: std::sync::Mutex<rustpress_blocks::env::State>,
    /// The signed-in user of this request, when there is one.
    pub(crate) access: Option<edit::Access<'a>>,
    /// The body of a request that is not a plain GET.
    pub(crate) request: Option<edit::Request>,
    /// The patterns of the registry, evaluated once per request.
    pub(crate) patterns:
        std::sync::OnceLock<Vec<rustpress_theme::registered_patterns::PatternEntry>>,
    /// The host the request was sent to (`$_SERVER['HTTP_HOST']`).
    pub(crate) host: String,
    /// The patterns of the pattern directory, loaded for the routes that list patterns.
    pub(crate) remote_patterns:
        std::sync::OnceLock<Vec<rustpress_theme::registered_patterns::PatternEntry>>,
    /// The request comes from a screen of the administration (`is_admin()`): the preloads of the editors.
    pub(crate) admin: bool,
    /// `wp_mail()` for the endpoints of plugins that send e-mail.
    pub(crate) mailer: Option<std::sync::Arc<dyn rustpress_core::native::Mailer>>,
    /// The route of the request (`/wp/v2/posts`) and its query string, for the fields of plugins; an embedded
    /// request has its own while it runs (`rest_pre_dispatch` fires for it).
    pub(crate) route: std::sync::Mutex<(String, String)>,
    /// The routes dispatched before this one in the same process, embedded ones included.
    pub(crate) earlier_routes: std::sync::Mutex<Vec<String>>,
    /// `$widgets_retrieved` of the sidebars and of the widgets controller: the requests of a batch share them.
    pub(crate) widgets_retrieved: std::sync::Arc<[std::sync::atomic::AtomicBool; 2]>,
}

impl<'a> Rest<'a> {
    pub fn new(site: &'a Site, theme: &'a Theme, registry: &'a Registry) -> Self {
        Self {
            site,
            theme,
            registry,
            blank: QueryResult::blank(),
            state: Default::default(),
            access: None,
            request: None,
            patterns: Default::default(),
            host: String::new(),
            remote_patterns: Default::default(),
            admin: false,
            mailer: None,
            route: Default::default(),
            earlier_routes: Default::default(),
            widgets_retrieved: Default::default(),
        }
    }

    /// The host of the request: client-side media processing is on for `localhost` and for HTTPS.
    pub fn with_host(mut self, host: &str) -> Self {
        self.host = host.to_owned();
        self
    }

    /// How plugins send e-mail.
    pub fn with_mailer(
        mut self,
        mailer: Option<std::sync::Arc<dyn rustpress_core::native::Mailer>>,
    ) -> Self {
        self.mailer = mailer;
        self
    }

    /// A request of a screen of the administration (`is_admin()` is true).
    pub fn in_admin(mut self) -> Self {
        self.admin = true;
        self
    }

    /// `get_the_excerpt()`; in the administration `block_core_post_excerpt_excerpt_length()` makes `excerpt_length` 101.
    pub(crate) async fn excerpt(
        &self,
        env: &rustpress_blocks::env::Env<'_>,
        post: &std::sync::Arc<rustpress_db::Post>,
    ) -> rustpress_blocks::Result<String> {
        if self.admin {
            rustpress_blocks::excerpt::get_the_excerpt_of_length(env, post, 101).await
        } else {
            rustpress_blocks::excerpt::get_the_excerpt(env, post).await
        }
    }

    /// The routes the same PHP process dispatched before (the preloads of an editor page).
    pub fn after_routes(self, routes: Vec<String>) -> Self {
        *self
            .earlier_routes
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = routes;
        self
    }

    /// `wp_is_client_side_media_processing_enabled()`.
    fn client_side_media(&self) -> bool {
        let host = self
            .host
            .split(':')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        self.site.settings.siteurl.starts_with("https")
            || host == "localhost"
            || host.ends_with(".localhost")
    }

    /// Handles `GET <route>?<query>`; `route` is the part after `/wp-json` (`/wp/v2/posts`).
    pub async fn handle(&self, route: &str, query: &str) -> Result<Reply> {
        // Blocks that link to "the current page" (query pagination) see the request URI.
        let mut blank = QueryResult::blank();
        if self.site.uses_pretty_permalinks() {
            blank.url_path = format!("/wp-json{route}");
            blank.raw_query = query.to_owned();
        } else {
            blank.url_path = "/".to_owned();
            blank.raw_query = if query.is_empty() {
                format!("rest_route={route}")
            } else {
                format!("rest_route={route}&{query}")
            };
        }
        blank.http_host = Some(self.host.clone()).filter(|h| !h.is_empty());
        let scoped = Rest {
            site: self.site,
            theme: self.theme,
            registry: self.registry,
            blank,
            state: Default::default(),
            access: None,
            request: None,
            patterns: Default::default(),
            host: self.host.clone(),
            remote_patterns: Default::default(),
            admin: self.admin,
            mailer: self.mailer.clone(),
            route: std::sync::Mutex::new((route.to_owned(), query.to_owned())),
            earlier_routes: std::sync::Mutex::new(
                self.earlier_routes
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone(),
            ),
            widgets_retrieved: self.widgets_retrieved.clone(),
        };
        // The terms of the posts of a list are read once for the request (`update_object_term_cache()`).
        rustpress_db::Db::with_term_cache(scoped.handle_request(route, query)).await
    }

    /// Handles a request of a signed-in user (or with a body): `method`, the route after `/wp-json`, the
    /// query string and the body.
    pub async fn handle_as(
        &self,
        route: &str,
        query: &str,
        access: Option<edit::Access<'_>>,
        request: edit::Request,
    ) -> Result<Reply> {
        let scoped = self.scoped(route, query, access, request);
        // The terms of the posts of a list are read once for the request (`update_object_term_cache()`).
        rustpress_db::Db::with_term_cache(scoped.handle_request(route, query)).await
    }

    /// The script modules of the entity actions and the entity fields registered for the user, in registration
    /// order (`wp_get_all_registered_entity_action_modules()`, `wp_get_all_registered_entity_field_modules()`).
    pub async fn entity_script_modules(
        &self,
        access: edit::Access<'_>,
        request: edit::Request,
    ) -> Result<(Vec<String>, Vec<String>)> {
        self.scoped("/", "", Some(access), request)
            .entity_modules()
            .await
    }

    /// The handler of one request with its user.
    fn scoped<'s>(
        &'s self,
        route: &str,
        query: &str,
        access: Option<edit::Access<'s>>,
        request: edit::Request,
    ) -> Rest<'s> {
        let mut blank = QueryResult::blank();
        if self.site.uses_pretty_permalinks() {
            blank.url_path = format!("/wp-json{route}");
            blank.raw_query = query.to_owned();
        } else {
            blank.url_path = "/".to_owned();
            blank.raw_query = if query.is_empty() {
                format!("rest_route={route}")
            } else {
                format!("rest_route={route}&{query}")
            };
        }
        blank.http_host = Some(self.host.clone()).filter(|h| !h.is_empty());
        // Content rendered for a signed-in user is rendered as that user (private posts in query blocks).
        if let Some(access) = &access {
            let user = access.user.clone();
            let (login, name, email, roles) = (
                user.login.clone(),
                user.display_name.clone(),
                user.email.clone(),
                user.roles.clone(),
            );
            let nonce = access.nonce.clone();
            let viewer =
                rustpress_core::Viewer::new(user.id, move |capability| user.can(capability))
                    .with_roles(&roles);
            blank.viewer =
                Some(
                    viewer.with_identity(&login, &name, &email, false, move |action| {
                        nonce.as_ref().map(|n| n(action)).unwrap_or_default()
                    }),
                );
        }
        Rest {
            site: self.site,
            theme: self.theme,
            registry: self.registry,
            blank,
            state: Default::default(),
            access,
            request: Some(request),
            patterns: Default::default(),
            host: self.host.clone(),
            remote_patterns: Default::default(),
            admin: self.admin,
            mailer: self.mailer.clone(),
            route: std::sync::Mutex::new((route.to_owned(), query.to_owned())),
            earlier_routes: std::sync::Mutex::new(
                self.earlier_routes
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone(),
            ),
            widgets_retrieved: self.widgets_retrieved.clone(),
        }
    }

    async fn handle_request(&self, route: &str, query: &str) -> Result<Reply> {
        let params = Params::parse(query);
        // The registry of patterns includes those of the pattern directory.
        if route.starts_with("/wp/v2/block-patterns/patterns") {
            let local = self.theme.registered_patterns();
            let _ = self
                .remote_patterns
                .set(self.remote_pattern_entries(&local).await);
        }
        let outcome = match self.plugin_pre_dispatch(route, query, false).await? {
            Some(outcome) => outcome,
            None => match self.plugin_route(route).await? {
                Some(outcome) => outcome,
                None => match &self.request {
                    Some(_) => match self.dispatch_edit(route, &params).await? {
                        Some(outcome) => outcome,
                        // A write that no handler takes is no read: WordPress has no route for it.
                        None if !matches!(self.method(), "GET" | "HEAD") => {
                            Err(crate::error::RestError::new(
                                "rest_no_route",
                                "No route was found matching the URL and request method.",
                                404,
                            ))
                        }
                        // The read-only endpoints answer a visitor; `rest_authorization_required_code()` is 403 for
                        // somebody who is signed in.
                        None => self.dispatch(route, &params).await?.map_err(|mut error| {
                            if error.status == 401 && self.user().is_some() {
                                error.status = 403;
                            }
                            error
                        }),
                    },
                    None => self.dispatch(route, &params).await?,
                },
            },
        };
        let mut headers = vec![
            ("X-Robots-Tag".to_owned(), "noindex".to_owned()),
            ("X-Content-Type-Options".to_owned(), "nosniff".to_owned()),
            (
                "Access-Control-Expose-Headers".to_owned(),
                "X-WP-Total, X-WP-TotalPages, Link".to_owned(),
            ),
            (
                "Access-Control-Allow-Headers".to_owned(),
                "Authorization, X-WP-Nonce, Content-Disposition, Content-MD5, Content-Type"
                    .to_owned(),
            ),
        ];
        let mut xml_body = None;
        let mut download: Option<(Vec<u8>, String)> = None;
        // The headers of the response itself, which `?_envelope` moves into the body.
        let mut response_headers: Vec<(String, String)> = Vec::new();
        let (mut status, mut data) = match outcome {
            Ok(resp) => {
                xml_body = resp.xml.clone();
                download = resp.download.clone();
                let allow = resp.allow.clone().unwrap_or_else(|| "GET".to_owned());
                let response_link = resp.link.clone().or_else(|| {
                    resp.alternate
                        .as_ref()
                        .map(|url| format!("<{url}>; rel=\"alternate\"; type=text/html"))
                });
                if let Some(total) = resp.total {
                    response_headers.push(("X-WP-Total".to_owned(), total.to_string()));
                }
                if let Some(pages) = resp.total_pages {
                    response_headers.push(("X-WP-TotalPages".to_owned(), pages.to_string()));
                }
                if let Some(link) = &response_link {
                    response_headers.push(("Link".to_owned(), link.clone()));
                }
                // An empty list sends no header (`rest_send_allow_header()` with nothing allowed).
                if !allow.is_empty() {
                    response_headers.push(("Allow".to_owned(), allow.clone()));
                }
                let link = response_link.unwrap_or_else(|| self.root_link());
                headers.insert(1, ("Link".to_owned(), link));
                if let Some(total) = resp.total {
                    headers.push(("X-WP-Total".to_owned(), total.to_string()));
                }
                if let Some(pages) = resp.total_pages {
                    headers.push(("X-WP-TotalPages".to_owned(), pages.to_string()));
                }
                if !allow.is_empty() {
                    headers.push(("Allow".to_owned(), allow));
                }
                if let Some(location) = &resp.location {
                    headers.push(("Location".to_owned(), location.clone()));
                }
                (resp.status.unwrap_or(200), resp.data)
            }
            Err(e) => {
                headers.insert(1, ("Link".to_owned(), self.root_link()));
                if e.passed_permission_check() {
                    headers.push(("Allow".to_owned(), self.allow_for(route)));
                    response_headers.push(("Allow".to_owned(), self.allow_for(route)));
                }
                (e.status, e.to_value(self.site))
            }
        };
        headers.push(("Vary".to_owned(), "Origin".to_owned()));
        headers.push((
            "Content-Type".to_owned(),
            if xml_body.is_some() {
                "text/xml; charset=UTF-8"
            } else {
                "application/json; charset=UTF-8"
            }
            .to_owned(),
        ));
        // An oEmbed error is XML, too, when XML was asked for.
        if xml_body.is_none()
            && status != 200
            && route == "/oembed/1.0/embed"
            && params.get("format") == Some("xml")
            && let Value::Object(map) = &data
        {
            xml_body = Some(oembed::xml_of(map));
            if let Some(h) = headers.iter_mut().find(|(n, _)| n == "Content-Type") {
                h.1 = "text/xml; charset=UTF-8".to_owned();
            }
        }
        if let Some((bytes, name)) = download {
            headers.retain(|(n, _)| n != "Content-Type");
            headers.push((
                "Content-Disposition".to_owned(),
                format!("attachment; filename={name}"),
            ));
            headers.push(("Content-Type".to_owned(), "application/zip".to_owned()));
            return Ok(Reply {
                status,
                headers,
                body: String::new(),
                bytes,
            });
        }
        if let Some(xml) = xml_body {
            return Ok(Reply {
                status,
                headers,
                body: xml,
                bytes: Vec::new(),
            });
        }
        // The run route of an ability turns off `data_processing` (WordPress 7.2): the result is served as the
        // ability returned it, without `_fields` and `_embed`.
        let processing = !(route.starts_with("/wp-abilities/v1/abilities/")
            && route.trim_end_matches('/').ends_with("/run"));
        if (status == 200 || status == 201) && processing {
            if let Some(rels) = embed_param(&params) {
                self.embed_all(&mut data, rels.as_deref()).await?;
            }
            if self.access.is_some() {
                self.refine_hints(&mut data).await;
            }
            if let Some(list) = params.list("_fields") {
                // The links are no field: `rest_filter_response_fields()` runs before `response_to_data()` adds them.
                // The index decides itself which ones it has.
                let index_links = if route.trim_end_matches('/').is_empty() {
                    data.as_object_mut().and_then(|o| o.remove("_links"))
                } else {
                    None
                };
                // Links plugins add on `rest_prepare_{$type}` arrive although `_links` was not asked for.
                let take =
                    |item: &mut Value| item.as_object_mut().and_then(|o| o.remove(PLUGIN_LINKS));
                let plugin_links: Vec<Option<Value>> = match &mut data {
                    Value::Array(items) => items.iter_mut().map(take).collect(),
                    item => vec![take(item)],
                };
                fields::filter(&mut data, &list);
                if let (Some(links), Some(object)) = (index_links, data.as_object_mut()) {
                    object.insert("_links".into(), links);
                }
                let put = |item: &mut Value, links: Option<Value>| {
                    if let (Some(links), Some(object)) = (links, item.as_object_mut()) {
                        object.insert("_links".into(), links);
                    }
                };
                match &mut data {
                    Value::Array(items) => items
                        .iter_mut()
                        .zip(plugin_links)
                        .for_each(|(item, links)| put(item, links)),
                    item => put(item, plugin_links.into_iter().next().flatten()),
                }
            }
        }
        // `?_envelope`: status and headers move into the body, the response itself is a plain 200.
        if params.has("_envelope") {
            let mut inner = Map::new();
            for (name, value) in &response_headers {
                let json = if name.starts_with("X-WP-") {
                    value
                        .parse::<u64>()
                        .map_or_else(|_| Value::from(value.clone()), Value::from)
                } else {
                    Value::from(value.clone())
                };
                inner.insert(name.clone(), json);
            }
            data = serde_json::json!({"body": data, "status": status, "headers": Value::Object(inner)});
            status = 200;
            headers
                .retain(|(n, _)| !matches!(n.as_str(), "X-WP-Total" | "X-WP-TotalPages" | "Allow"));
            let root = self.root_link();
            if let Some(h) = headers.iter_mut().find(|(n, _)| n == "Link") {
                h.1 = root;
            }
        }
        // `?_jsonp=callback`.
        if let Some(callback) = params.get("_jsonp").filter(|c| !c.is_empty()) {
            if callback
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
            {
                if let Some(h) = headers.iter_mut().find(|(n, _)| n == "Content-Type") {
                    h.1 = "application/javascript; charset=UTF-8".to_owned();
                }
                return Ok(Reply {
                    status,
                    headers,
                    body: format!("/**/{callback}({})", php_json::encode(&data)),
                    bytes: Vec::new(),
                });
            }
            let error = RestError::new(
                "rest_callback_invalid",
                "Invalid JSONP callback function.",
                400,
            )
            .to_value(self.site);
            return Ok(Reply {
                status: 400,
                headers,
                body: php_json::encode(&error),
                bytes: Vec::new(),
            });
        }
        Ok(Reply {
            status,
            headers,
            body: php_json::encode(&data),
            bytes: Vec::new(),
        })
    }

    /// Routes a request to its endpoint.
    pub(crate) async fn dispatch(&self, route: &str, params: &Params) -> Result<Outcome> {
        let route = if route.is_empty() {
            "/"
        } else {
            route.trim_end_matches('/')
        };
        let route = if route.is_empty() { "/" } else { route };
        let segments: Vec<&str> = route.trim_start_matches('/').split('/').collect();
        let context = params.get("context").unwrap_or("view");
        if !matches!(context, "view" | "embed" | "edit") {
            return Ok(Err(RestError::invalid_param(
                "context",
                Msg::new("%1$s is not one of %2$l.")
                    .with(&["context"])
                    .with_list(&["view", "embed", "edit"]),
                "rest_not_in_enum",
            )));
        }
        match segments.as_slice() {
            [""] => Ok(Ok(Resp::item(self.index(params)))),
            _ if self.namespaces().iter().any(|ns| *ns == segments.join("/")) => {
                Ok(Ok(Resp::item(self.namespace_index(&segments.join("/")))))
            }
            ["wp", "v2", "posts"] => self.posts_collection(posts::Kind::Post, params).await,
            ["wp", "v2", "posts", id] => self.posts_item(posts::Kind::Post, id, params).await,
            ["wp", "v2", "pages"] => self.posts_collection(posts::Kind::Page, params).await,
            ["wp", "v2", "pages", id] => self.posts_item(posts::Kind::Page, id, params).await,
            [
                "wp",
                "v2",
                "posts" | "pages",
                parent,
                "revisions" | "autosaves",
            ]
            | [
                "wp",
                "v2",
                "posts" | "pages",
                parent,
                "revisions" | "autosaves",
                _,
            ] => {
                let kind = if segments[2] == "posts" {
                    posts::Kind::Post
                } else {
                    posts::Kind::Page
                };
                self.revisions_denied(kind, parent, segments[4]).await
            }
            ["wp", "v2", "media"] => self.media_collection(params).await,
            ["wp", "v2", "media", id] => self.media_item(id, params).await,
            ["wp", "v2", "categories"] => {
                self.terms_collection(&terms::Tax::category(), params).await
            }
            ["wp", "v2", "categories", id] => {
                self.terms_item(&terms::Tax::category(), id, params).await
            }
            ["wp", "v2", "tags"] => self.terms_collection(&terms::Tax::tag(), params).await,
            ["wp", "v2", "tags", id] => self.terms_item(&terms::Tax::tag(), id, params).await,
            ["wp", "v2", "wp_pattern_category"] => {
                self.terms_collection(&terms::Tax::pattern_category(), params)
                    .await
            }
            ["wp", "v2", "wp_pattern_category", id] => {
                self.terms_item(&terms::Tax::pattern_category(), id, params)
                    .await
            }
            ["wp", "v2", "users"] => self.users_collection(params).await,
            ["wp", "v2", "users", "me"] => Ok(Err(RestError::new(
                "rest_not_logged_in",
                "You are not currently logged in.",
                401,
            ))),
            ["wp", "v2", "users", id, "application-passwords"] => {
                self.app_passwords_route(id, None, "GET", &edit::Args::default())
                    .await
            }
            ["wp", "v2", "users", id, "application-passwords", uuid] => {
                self.app_passwords_route(id, Some(uuid), "GET", &edit::Args::default())
                    .await
            }
            ["wp", "v2", "users", id] => self.users_item(id, params).await,
            ["wp", "v2", "comments"] => self.comments_collection(params).await,
            ["wp", "v2", "comments", id] => self.comments_item(id, params).await,
            ["wp", "v2", "types"] => self.types_collection(params).await,
            ["wp", "v2", "types", name] => self.types_item(name, params).await,
            ["wp", "v2", "taxonomies"] => Ok(self.taxonomies_collection(params)),
            ["wp", "v2", "taxonomies", name] => Ok(self.taxonomies_item(name, params)),
            ["wp", "v2", "statuses"] => Ok(self.statuses_collection(params)),
            ["wp", "v2", "statuses", slug] => Ok(self.statuses_item(slug, params)),
            ["wp", "v2", "search"] => self.search(params).await,
            ["oembed", "1.0", "embed"] => self.oembed_embed(params).await,
            ["oembed", "1.0", "proxy"] => Ok(self.oembed_proxy()),
            ["wp", "v2", base @ ("blocks" | "navigation")]
            | ["wp", "v2", base @ ("blocks" | "navigation"), _] => {
                let info = meta::core_post_type(base);
                match segments.get(3) {
                    None => {
                        self.posts_collection(posts::Kind::Custom(&info), params)
                            .await
                    }
                    Some(id) => {
                        self.posts_item(posts::Kind::Custom(&info), id, params)
                            .await
                    }
                }
            }
            ["wp", "v2", "font-families" | "font-collections", ..] => {
                self.fonts_route(&segments, "GET", &edit::Args::default(), params)
                    .await
            }
            ["wp-abilities", "v1", ..] => {
                self.abilities_route(&segments, "GET", &edit::Args::default(), params)
                    .await
            }
            // Closed to visitors: the permission checks answer.
            ["wp", "v2", "entity-fields"] => {
                self.entity_route(true, &edit::Args::from_query(params))
                    .await
            }
            ["wp", "v2", "entity-actions"] => {
                self.entity_route(false, &edit::Args::from_query(params))
                    .await
            }
            ["wp", "v2", "view-config"] => self.view_config(&edit::Args::from_query(params)).await,
            ["wp-block-editor", "v1", "url-details"] if params.get("url").is_none() => {
                Ok(Err(RestError::missing_params(&["url"])))
            }
            ["wp-block-editor", "v1", "url-details"] => Ok(Err(RestError::new(
                "rest_cannot_view_url_details",
                "Sorry, you are not allowed to process remote URLs.",
                401,
            ))),
            ["wp-block-editor", "v1", "export"] => Ok(Err(RestError::new(
                "rest_cannot_export_templates",
                "Sorry, you are not allowed to export templates and template parts.",
                401,
            ))),
            ["wp-block-editor", "v1", "navigation-fallback"] => Ok(Err(RestError::new(
                "rest_cannot_create",
                "Sorry, you are not allowed to create Navigation Menus as this user.",
                401,
            ))),
            ["wp-site-health", "v1", "tests", _] | ["wp-site-health", "v1", "directory-sizes"] => {
                Ok(Err(RestError::new(
                    "rest_forbidden",
                    "Sorry, you are not allowed to do that.",
                    401,
                )))
            }
            ["wp", "v2", rest @ ..] if meta::denied(rest, params).is_some() => {
                Ok(Err(meta::denied(rest, params).unwrap_or_else(|| {
                    RestError::new(
                        "rest_no_route",
                        "No route was found matching the URL and request method.",
                        404,
                    )
                })))
            }
            ["wp", "v2", base] | ["wp", "v2", base, _] if self.custom_route(base).is_some() => {
                self.custom_route_dispatch(base, segments.get(3).copied(), params)
                    .await
            }
            _ => Ok(Err(RestError::new(
                "rest_no_route",
                "No route was found matching the URL and request method.",
                404,
            ))),
        }
    }

    /// The post type or taxonomy of a custom route (`wp/v2/book`, `wp/v2/genre`).
    fn custom_route(&self, base: &str) -> Option<Custom> {
        if let Some(info) = self
            .site
            .types
            .post_types
            .iter()
            .find(|t| t.show_in_rest && t.rest_base() == base)
        {
            return Some(Custom::PostType(info.name.clone()));
        }
        self.site
            .types
            .taxonomies
            .iter()
            .find(|t| t.show_in_rest && t.rest_base() == base)
            .map(|t| Custom::Taxonomy(t.name.clone()))
    }

    async fn custom_route_dispatch(
        &self,
        base: &str,
        id: Option<&str>,
        params: &Params,
    ) -> Result<Outcome> {
        match self.custom_route(base) {
            Some(Custom::PostType(name)) => {
                let Some(info) = self.site.types.post_type(&name) else {
                    return Ok(Err(RestError::new(
                        "rest_no_route",
                        "No route was found matching the URL and request method.",
                        404,
                    )));
                };
                match id {
                    None => {
                        self.posts_collection(posts::Kind::Custom(info), params)
                            .await
                    }
                    Some(id) => self.posts_item(posts::Kind::Custom(info), id, params).await,
                }
            }
            Some(Custom::Taxonomy(name)) => {
                let Some(tax) = self.tax(&name) else {
                    return Ok(Err(RestError::new(
                        "rest_no_route",
                        "No route was found matching the URL and request method.",
                        404,
                    )));
                };
                match id {
                    None => self.terms_collection(&tax, params).await,
                    Some(id) => self.terms_item(&tax, id, params).await,
                }
            }
            None => Ok(Err(RestError::new(
                "rest_no_route",
                "No route was found matching the URL and request method.",
                404,
            ))),
        }
    }

    /// `rest_url( $route )`.
    pub(crate) fn rest_url(&self, route: &str) -> String {
        self.site.rest_url(route)
    }

    /// `Link: <api root>; rel="https://api.w.org/"`.
    pub fn root_link(&self) -> String {
        format!("<{}>; rel=\"https://api.w.org/\"", self.rest_url("/"))
    }

    /// Fetches the data behind an `href` of a link, as the `embed` context.
    async fn fetch_href(&self, href: &str) -> Result<Outcome> {
        let (path, query) = rustpress_core::canonical::split_url(href);
        let route = match query.split('&').find_map(|p| p.strip_prefix("rest_route=")) {
            Some(route) => {
                String::from_utf8_lossy(&rustpress_core::rewrite::urldecode(route.as_bytes()))
                    .into_owned()
            }
            None => {
                let base = rustpress_core::canonical::split_url(
                    &self.site.home_url(&format!("{}wp-json", self.site.root())),
                )
                .0;
                path.strip_prefix(&base).unwrap_or(&path).to_owned()
            }
        };
        let query: String = query
            .split('&')
            .filter(|p| !p.starts_with("rest_route=") && !p.is_empty())
            .collect::<Vec<_>>()
            .join("&");
        let mut params = Params::parse(&query);
        params.set("context", "embed");
        // `WP_REST_Server::embed_links()`: embedded collections are not cut at the default of 10.
        if params
            .get("per_page")
            .is_none_or(|p| p.is_empty() || p == "0")
        {
            params.set("per_page", "100");
        }
        let outer = std::mem::replace(
            &mut *self.route.lock().unwrap_or_else(|e| e.into_inner()),
            (route.clone(), query.clone()),
        );
        self.earlier_routes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(outer.0.clone());
        let outcome = match self.plugin_pre_dispatch(&route, &query, true).await {
            Ok(Some(outcome)) => Ok(outcome),
            Ok(None) => self.dispatch_embedded(&route, &params).await,
            Err(e) => Err(e),
        };
        *self.route.lock().unwrap_or_else(|e| e.into_inner()) = outer;
        outcome
    }

    async fn dispatch_embedded(&self, route: &str, params: &Params) -> Result<Outcome> {
        // What a visitor may not see is read as the signed-in user (the author of a comment, for instance).
        let outcome = self.dispatch(route, params).await?;
        if outcome.is_err()
            && self.access.is_some()
            && matches!(self.method(), "GET" | "HEAD")
            && let Some(outcome) = Box::pin(self.dispatch_edit(route, params)).await?
        {
            return Ok(outcome);
        }
        Ok(outcome)
    }

    /// `_embed`: replaces nothing, adds `_embedded` next to `_links` of every item.
    async fn embed_all(&self, data: &mut Value, rels: Option<&[String]>) -> Result<()> {
        match data {
            Value::Array(items) => {
                for item in items {
                    self.embed_one(item, rels).await?;
                }
            }
            Value::Object(_) => self.embed_one(data, rels).await?,
            _ => {}
        }
        Ok(())
    }

    async fn embed_one(&self, item: &mut Value, rels: Option<&[String]>) -> Result<()> {
        let Some(links) = item.get("_links").and_then(Value::as_object).cloned() else {
            return Ok(());
        };
        let mut embedded = Map::new();
        for (rel, entries) in &links {
            if rel == "curies" || rels.is_some_and(|wanted| !wanted.iter().any(|w| w == rel)) {
                continue;
            }
            let Some(entries) = entries.as_array() else {
                continue;
            };
            let mut results = Vec::new();
            for entry in entries {
                if entry.get("embeddable") != Some(&Value::Bool(true)) {
                    results.push(Value::Array(Vec::new()));
                    continue;
                }
                let href = entry
                    .get("href")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                results.push(match self.fetch_href(href).await? {
                    Ok(resp) => resp.data,
                    Err(e) => e.to_value(self.site),
                });
            }
            // `count( array_filter( $embeds ) )`: empty collections do not count.
            if results
                .iter()
                .any(|r| !matches!(r, Value::Array(a) if a.is_empty()))
            {
                embedded.insert(rel.clone(), Value::Array(results));
            }
        }
        if !embedded.is_empty()
            && let Some(object) = item.as_object_mut()
        {
            object.insert("_embedded".into(), Value::Object(embedded));
        }
        Ok(())
    }

    /// `GET /wp-json/`. Its links depend on `_fields` (`get_index()`), they stay when the fields are filtered.
    fn index(&self, params: &Params) -> Value {
        let s = &self.site.settings;
        let o = &self.site.options;
        // `get_option( 'gmt_offset' )`: the stored text, unless a time zone name makes
        // `wp_timezone_override_offset()` compute the number.
        let gmt_offset = if o.string("timezone_string", "").is_empty() {
            Value::from(o.string("gmt_offset", "0"))
        } else {
            let v = o.string("gmt_offset", "0");
            let n = v.trim().parse::<f64>().unwrap_or(0.0);
            // A whole number prints without a fraction.
            if n.fract() == 0.0 {
                Value::from(n as i64)
            } else {
                Value::from(n)
            }
        };
        let routes = self.routes_of(None);
        let mut out = Map::new();
        out.insert("name".into(), Value::from(s.blogname.clone()));
        out.insert("description".into(), Value::from(s.blogdescription.clone()));
        out.insert(
            "url".into(),
            Value::from(s.siteurl.trim_end_matches('/').to_owned()),
        );
        out.insert(
            "home".into(),
            Value::from(s.home.trim_end_matches('/').to_owned()),
        );
        out.insert("gmt_offset".into(), gmt_offset);
        out.insert(
            "timezone_string".into(),
            Value::from(o.string("timezone_string", "")),
        );
        out.insert("page_for_posts".into(), Value::from(s.page_for_posts));
        out.insert("page_on_front".into(), Value::from(s.page_on_front));
        out.insert(
            "show_on_front".into(),
            Value::from(if s.show_on_front == rustpress_core::ShowOnFront::Page {
                "page"
            } else {
                "posts"
            }),
        );
        out.insert("namespaces".into(), Value::from(self.namespaces()));
        // `wp_is_application_passwords_available()`: over HTTPS, or on a local site.
        let available = s.siteurl.starts_with("https") || self.site.environment_type() == "local";
        out.insert(
            "authentication".into(),
            if available { serde_json::json!({"application-passwords": {"endpoints": {"authorization": self.site.site_url("wp-admin/authorize-application.php")}}}) } else { Value::Array(Vec::new()) },
        );
        out.insert("routes".into(), Value::Object(routes));
        // The settings of client-side media processing, for who may upload.
        if self.client_side_media() && self.can("upload_files") {
            let mut sizes = Map::new();
            for (name, width, height, crop) in rustpress_content::media::registered_sizes(o) {
                sizes.insert(
                    name,
                    serde_json::json!({"width": width, "height": height, "crop": crop}),
                );
            }
            out.insert("image_sizes".into(), Value::Object(sizes));
            out.insert("image_size_threshold".into(), Value::from(2560));
            out.insert("image_strip_meta".into(), Value::from(true));
            out.insert("image_max_bit_depth".into(), Value::from(16));
        }
        let mut fields = params.list("_fields").unwrap_or_default();
        if fields.is_empty() {
            fields.push("_links".to_owned());
        }
        if embed_param(params).is_some() {
            fields.push("_embedded".to_owned());
        }
        let included = |name: &str| fields::is_included(name, &fields);
        let all_links = included("_links") || included("_embedded");
        let mut links = Map::new();
        let mut featured = Vec::new();
        if all_links {
            links.insert(
                "help".into(),
                serde_json::json!([{"href": "https://developer.wordpress.org/rest-api/"}]),
            );
            // `add_active_theme_link_to_index()`: for who may switch themes or edit.
            if self.can("switch_themes") || self.can("edit_posts") {
                links.insert("wp:active-theme".into(), serde_json::json!([{"href": self.rest_url(&format!("wp/v2/themes/{}", self.theme.stylesheet))}]));
            }
        }
        // `add_site_logo_to_index()` and `add_site_icon_to_index()`.
        out.insert("site_logo".into(), Value::from(o.u64("site_logo", 0)));
        if all_links || included("site_logo") {
            let id = o.u64("site_logo", 0);
            if id != 0 {
                featured.push(serde_json::json!({"embeddable": true, "type": "site_logo", "href": self.rest_url(&format!("wp/v2/media/{id}"))}));
            }
        }
        out.insert("site_icon".into(), Value::from(o.u64("site_icon", 0)));
        out.insert("site_icon_url".into(), Value::from(""));
        if all_links || included("site_icon") || included("site_icon_url") {
            let id = o.u64("site_icon", 0);
            if id != 0 {
                featured.push(serde_json::json!({"embeddable": true, "type": "site_icon", "href": self.rest_url(&format!("wp/v2/media/{id}"))}));
            }
        }
        if !featured.is_empty() {
            links.insert("wp:featuredmedia".into(), Value::Array(featured));
        }
        if links.keys().any(|k| k.starts_with("wp:")) {
            links.insert("curies".into(), serde_json::json!([{"name": "wp", "href": "https://api.w.org/{rel}", "templated": true}]));
        }
        if !links.is_empty() {
            out.insert("_links".into(), Value::Object(links));
        }
        Value::Object(out)
    }

    /// The routes of the reference, optionally of one namespace, with the links of this site.
    fn routes_of(&self, namespace: Option<&str>) -> Map<String, Value> {
        let mut routes = Map::new();
        for (route, mut entry) in self.route_table() {
            // The routes for client-side media processing exist on `localhost` and over HTTPS only.
            if !self.client_side_media()
                && route.starts_with("/wp/v2/media/")
                && (route.ends_with("/sideload") || route.ends_with("/finalize"))
            {
                continue;
            }
            if namespace
                .is_some_and(|ns| entry.get("namespace").and_then(Value::as_str) != Some(ns))
            {
                continue;
            }
            // The schema of a plugin's route is described only by `OPTIONS` (the `help` context).
            if let Some(object) = entry.as_object_mut() {
                object.shift_remove("schema");
            }
            if let Some(links) = entry
                .pointer_mut("/_links/self")
                .and_then(Value::as_array_mut)
            {
                for link in links {
                    if let Some(href) = link
                        .get("href")
                        .and_then(Value::as_str)
                        .and_then(|h| h.strip_prefix("@REST@"))
                        .map(str::to_owned)
                    {
                        link["href"] = Value::from(self.rest_url(if href == "/" {
                            "/"
                        } else {
                            href.trim_start_matches('/')
                        }));
                    }
                }
            }
            self.add_plugin_statuses(&mut entry);
            routes.insert(route, entry);
        }
        routes
    }

    /// The post statuses plugins register go into the status enums of the baked routes: `get_post_stati( [
    /// 'internal' => false ] )` after `private`, `get_post_stati()` before `any`.
    fn add_plugin_statuses(&self, value: &mut Value) {
        const PUBLIC: [&str; 5] = ["publish", "future", "draft", "pending", "private"];
        const ALL: [&str; 13] = [
            "publish",
            "future",
            "draft",
            "pending",
            "private",
            "trash",
            "auto-draft",
            "inherit",
            "request-pending",
            "request-confirmed",
            "request-failed",
            "request-completed",
            "any",
        ];
        let statuses: Vec<Value> = self
            .site
            .plugins
            .post_statuses(self.site)
            .into_iter()
            .map(|(slug, _)| Value::from(slug))
            .collect();
        let internal: Vec<Value> = self
            .site
            .plugins
            .internal_post_statuses()
            .into_iter()
            .map(Value::from)
            .collect();
        if statuses.is_empty() && internal.is_empty() {
            return;
        }
        let every: Vec<Value> = statuses.iter().chain(&internal).cloned().collect();
        fn walk(value: &mut Value, statuses: &[Value], every: &[Value]) {
            match value {
                Value::Object(map) => {
                    for (key, child) in map.iter_mut() {
                        if key == "enum"
                            && let Value::Array(items) = child
                        {
                            let names: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
                            if names == PUBLIC {
                                items.extend(statuses.iter().cloned());
                            } else if names == ALL {
                                let any = items.pop();
                                items.extend(every.iter().cloned());
                                items.extend(any);
                            }
                        } else {
                            walk(child, statuses, every);
                        }
                    }
                }
                Value::Array(items) => items
                    .iter_mut()
                    .for_each(|item| walk(item, statuses, every)),
                _ => {}
            }
        }
        walk(value, &statuses, &every);
    }

    /// `rest_handle_options_request()`: the description of the route a path matches (`get_data_for_route()` in the
    /// `help` context, with the schema), and the methods of its endpoints.
    pub(crate) fn route_help(&self, path: &str) -> Option<(Value, Vec<String>)> {
        let Some((route, entry)) = route_patterns()
            .iter()
            .find(|(_, pattern)| pattern.is_match(path))
            .and_then(|(route, _)| golden_routes().get(route).map(|e| (route, e)))
        else {
            // A route of a plugin, without a schema.
            let (_, entry) = self.plugin_route_of(path)?;
            let methods = entry
                .get("methods")
                .and_then(Value::as_array)
                .map(|m| {
                    m.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            return Some((self.with_rest_urls(entry), methods));
        };
        let schemas = route_schemas();
        let schema = schemas
            .get("routes")
            .and_then(|r| r.get(route))
            .and_then(Value::as_u64)
            .and_then(|i| schemas.get("schemas")?.get(i as usize))
            .cloned();
        let mut data = Map::new();
        for (key, value) in entry.as_object()? {
            if key == "_links"
                && let Some(schema) = &schema
            {
                data.insert("schema".into(), self.with_rest_urls(schema.clone()));
            }
            data.insert(key.clone(), self.with_rest_urls(value.clone()));
        }
        if !data.contains_key("_links")
            && let Some(schema) = schema
        {
            data.insert("schema".into(), self.with_rest_urls(schema));
        }
        let methods = entry
            .get("methods")
            .and_then(Value::as_array)
            .map(|m| {
                m.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let mut data = Value::Object(data);
        self.add_theme_image_sizes(route, &mut data);
        self.add_plugin_taxonomies(route, &mut data);
        self.add_registered_post_types(&mut data);
        self.add_registered_meta(route, &mut data);
        self.add_plugin_statuses(&mut data);
        self.translate_schema(&mut data);
        Some((data, methods))
    }

    /// The taxonomies of a post type beyond categories and tags (`show_in_rest`) go into the schema and the arguments
    /// of its routes after the tags, shaped like the categories (hierarchical) or the tags
    /// (`WP_REST_Posts_Controller::get_item_schema()`, `get_collection_params()`).
    fn add_plugin_taxonomies(&self, route: &str, data: &mut Value) {
        let Some(base) = route
            .strip_prefix("/wp/v2/")
            .map(|r| r.split('/').next().unwrap_or_default())
        else {
            return;
        };
        let post_type = match base {
            "posts" => "post".to_owned(),
            "pages" => "page".to_owned(),
            "media" => "attachment".to_owned(),
            other => match self
                .site
                .types
                .post_types
                .iter()
                .find(|t| t.rest_base() == other)
            {
                Some(info) => info.name.clone(),
                None => return,
            },
        };
        let taxonomies: Vec<(String, String, bool)> = self
            .site
            .types
            .taxonomies
            .iter()
            .filter(|t| {
                t.show_in_rest
                    && t.object_types.contains(&post_type)
                    && !matches!(t.name.as_str(), "category" | "post_tag")
            })
            .map(|t| (t.name.clone(), t.rest_base().to_owned(), t.hierarchical))
            .collect();
        if taxonomies.is_empty() {
            return;
        }
        fn rename(value: &Value, from: &[(&str, &str)]) -> Value {
            let text = |s: &str| from.iter().fold(s.to_owned(), |s, (a, b)| s.replace(a, b));
            match value {
                Value::String(s) => Value::String(text(s)),
                Value::Array(items) => {
                    Value::Array(items.iter().map(|v| rename(v, from)).collect())
                }
                Value::Object(map) => Value::Object(
                    map.iter()
                        .map(|(k, v)| (text(k), rename(v, from)))
                        .collect(),
                ),
                other => other.clone(),
            }
        }
        fn walk(value: &mut Value, taxonomies: &[(String, String, bool)]) {
            match value {
                // The `links` of the schema: `action-assign-…` and `action-create-…` after those of the tags.
                Value::Array(items)
                    if items.iter().any(|l| {
                        l.get("rel").and_then(Value::as_str)
                            == Some("https://api.w.org/action-create-tags")
                    }) =>
                {
                    let link = |rel: &str| {
                        items
                            .iter()
                            .find(|l| l.get("rel").and_then(Value::as_str) == Some(rel))
                            .cloned()
                    };
                    let mut added = Vec::new();
                    for (name, base, hierarchical) in taxonomies {
                        let (template, from) = if *hierarchical {
                            (
                                "categories",
                                [("categories", base.as_str()), ("category", name.as_str())],
                            )
                        } else {
                            (
                                "tags",
                                [("tags", base.as_str()), ("post_tag", name.as_str())],
                            )
                        };
                        for action in ["assign", "create"] {
                            if let Some(shape) =
                                link(&format!("https://api.w.org/action-{action}-{template}"))
                            {
                                added.push(rename(&shape, &from));
                            }
                        }
                    }
                    let at = items
                        .iter()
                        .position(|l| {
                            l.get("rel").and_then(Value::as_str)
                                == Some("https://api.w.org/action-create-tags")
                        })
                        .map_or(items.len(), |i| i + 1);
                    items.splice(at..at, added);
                }
                Value::Object(map) => {
                    for child in map.values_mut() {
                        walk(child, taxonomies);
                    }
                    // After `tags` (schema, writes) and after `tags_exclude` (the filters of the collection).
                    for (after, suffix) in [("tags_exclude", "_exclude"), ("tags", "")] {
                        if !map.contains_key(after)
                            || (suffix.is_empty() && map.contains_key("tags_exclude"))
                        {
                            continue;
                        }
                        let mut added = Vec::new();
                        for (name, base, hierarchical) in taxonomies {
                            let (template, from) = if *hierarchical {
                                (
                                    format!("categories{suffix}"),
                                    [("categories", base.as_str()), ("category", name.as_str())],
                                )
                            } else {
                                (
                                    format!("tags{suffix}"),
                                    [("tags", base.as_str()), ("post_tag", name.as_str())],
                                )
                            };
                            if let Some(shape) = map.get(&template) {
                                added.push((format!("{base}{suffix}"), rename(shape, &from)));
                            }
                        }
                        if suffix == "_exclude" {
                            // `{$base}` comes before `{$base}_exclude`.
                            let mut both = Vec::new();
                            for (name, base, hierarchical) in taxonomies {
                                let (template, from) = if *hierarchical {
                                    (
                                        "categories",
                                        [
                                            ("categories", base.as_str()),
                                            ("category", name.as_str()),
                                        ],
                                    )
                                } else {
                                    (
                                        "tags",
                                        [("tags", base.as_str()), ("post_tag", name.as_str())],
                                    )
                                };
                                if let Some(shape) = map.get(template) {
                                    both.push((base.clone(), rename(shape, &from)));
                                }
                                if let Some(pos) = added
                                    .iter()
                                    .position(|(k, _)| *k == format!("{base}_exclude"))
                                {
                                    both.push(added.remove(pos));
                                }
                            }
                            added = both;
                        }
                        let mut rebuilt = Map::new();
                        for (key, value) in std::mem::take(map) {
                            let is_after = key == after;
                            rebuilt.insert(key, value);
                            if is_after {
                                for (key, value) in std::mem::take(&mut added) {
                                    rebuilt.insert(key, value);
                                }
                            }
                        }
                        *map = rebuilt;
                    }
                }
                Value::Array(items) => items.iter_mut().for_each(|item| walk(item, taxonomies)),
                _ => {}
            }
        }
        walk(data, &taxonomies);
    }

    /// `get_post_types( [ 'show_in_rest' => true ] )` in the `has_published_posts` filter of the users: WordPress's
    /// types, then the registered ones in the order of their registrations (the plugins' before the others').
    fn add_registered_post_types(&self, data: &mut Value) {
        let registered: Vec<&str> = self
            .site
            .types
            .rewrite_post_types()
            .iter()
            .map(|t| t.name.as_str())
            .collect();
        let shown: Vec<&str> = self
            .site
            .types
            .rewrite_post_types()
            .iter()
            .filter(|t| t.show_in_rest)
            .map(|t| t.name.as_str())
            .collect();
        fn walk(value: &mut Value, registered: &[&str], shown: &[&str]) {
            match value {
                Value::Object(map) => {
                    if let Some(Value::Object(list)) = map
                        .get_mut("has_published_posts")
                        .and_then(|v| v.get_mut("items"))
                        .and_then(|v| v.get_mut("enum"))
                    {
                        let mut rebuilt: Map<String, Value> = list
                            .iter()
                            .filter(|(k, _)| !registered.contains(&k.as_str()))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect();
                        for name in shown {
                            rebuilt.insert((*name).to_owned(), Value::from(*name));
                        }
                        *list = rebuilt;
                    }
                    for child in map.values_mut() {
                        walk(child, registered, shown);
                    }
                }
                Value::Array(items) => items
                    .iter_mut()
                    .for_each(|item| walk(item, registered, shown)),
                _ => {}
            }
        }
        walk(data, &registered, &shown);
    }

    /// The meta keys plugins registered for the post type of a route go into the `meta` of its schema and arguments
    /// (`WP_REST_Meta_Fields::get_field_schema()`).
    /// The texts of a schema are `__()` calls in WordPress: the descriptions and the titles of its links.
    fn translate_schema(&self, value: &mut Value) {
        match value {
            Value::Object(map) => {
                for (key, item) in map.iter_mut() {
                    match item {
                        Value::String(text) if key == "description" || key == "title" => {
                            *text = self.site.tr(text)
                        }
                        other => self.translate_schema(other),
                    }
                }
            }
            Value::Array(items) => items
                .iter_mut()
                .for_each(|item| self.translate_schema(item)),
            _ => {}
        }
    }

    /// `get_intermediate_image_sizes()` in the schema of attachments: the sizes of the theme come last.
    fn add_theme_image_sizes(&self, route: &str, data: &mut Value) {
        if !route.starts_with("/wp/v2/media") {
            return;
        }
        let sizes = data
            .get_mut("schema")
            .and_then(|s| s.get_mut("properties"))
            .and_then(|p| p.get_mut("image_quality"))
            .and_then(|q| q.get_mut("properties"))
            .and_then(|p| p.get_mut("sizes"))
            .and_then(|s| s.get_mut("properties"))
            .and_then(Value::as_object_mut);
        if let Some(sizes) = sizes {
            for name in rustpress_theme::classic::image_size_names(&self.theme.stylesheet) {
                sizes.insert(
                    (*name).to_owned(),
                    serde_json::json!({"type": "integer", "minimum": 1, "maximum": 100}),
                );
            }
        }
    }

    fn add_registered_meta(&self, route: &str, data: &mut Value) {
        let Some(base) = route
            .strip_prefix("/wp/v2/")
            .map(|r| r.split('/').next().unwrap_or_default())
        else {
            return;
        };
        let post_type = match base {
            "posts" => "post".to_owned(),
            "pages" => "page".to_owned(),
            "media" => "attachment".to_owned(),
            "blocks" => "wp_block".to_owned(),
            other => match self
                .site
                .types
                .post_types
                .iter()
                .find(|t| t.rest_base() == other)
            {
                Some(info) => info.name.clone(),
                None => return,
            },
        };
        let fields = self.site.plugins.registered_post_meta(&post_type);
        if fields.is_empty() {
            return;
        }
        let mut properties = Map::new();
        for field in &fields {
            let (kind, default) = match field.kind {
                rustpress_core::native::MetaType::Boolean => ("boolean", Value::Bool(false)),
                rustpress_core::native::MetaType::String => ("string", Value::from("")),
            };
            properties.insert(field.key.to_owned(), serde_json::json!({"type": kind, "title": "", "description": "", "default": default}));
        }
        fn walk(value: &mut Value, properties: &Map<String, Value>) {
            match value {
                Value::Object(map) => {
                    for (key, child) in map.iter_mut() {
                        if key == "meta"
                            && child.get("description").and_then(Value::as_str)
                                == Some("Meta fields.")
                        {
                            // Registered before the core's own (`footnotes`).
                            if let Some(slot) = child.get_mut("properties") {
                                let mut merged = properties.clone();
                                if let Value::Object(existing) = slot {
                                    for (key, value) in existing.iter() {
                                        merged.entry(key.clone()).or_insert_with(|| value.clone());
                                    }
                                }
                                *slot = Value::Object(merged);
                            }
                        } else {
                            walk(child, properties);
                        }
                    }
                }
                Value::Array(items) => items.iter_mut().for_each(|item| walk(item, properties)),
                _ => {}
            }
        }
        walk(data, &properties);
    }

    /// Puts the address of this site's API where the baked data says `@REST@`.
    fn with_rest_urls(&self, value: Value) -> Value {
        match value {
            Value::String(s) => match s.strip_prefix("@REST@") {
                Some(path) => Value::from(self.rest_url(if path.is_empty() || path == "/" {
                    "/"
                } else {
                    path.trim_start_matches('/')
                })),
                None => Value::String(s),
            },
            Value::Array(items) => {
                Value::Array(items.into_iter().map(|v| self.with_rest_urls(v)).collect())
            }
            Value::Object(map) => Value::Object(
                map.into_iter()
                    .map(|(k, v)| (k, self.with_rest_urls(v)))
                    .collect(),
            ),
            other => other,
        }
    }

    /// `GET /wp-json/<namespace>`.
    pub(crate) fn namespace_index(&self, namespace: &str) -> Value {
        serde_json::json!({
            "namespace": namespace,
            "routes": Value::Object(self.routes_of(Some(namespace))),
            "_links": {"up": [{"href": self.rest_url("/")}]},
        })
    }
}

/// The routes WordPress lists in its index (`dev/gen-rest-index.py` takes them from the reference).
fn golden_routes() -> &'static Map<String, Value> {
    static ROUTES: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    ROUTES.get_or_init(|| {
        serde_json::from_str(include_str!("index_routes.json"))
            .expect("the route table is valid JSON")
    })
}

/// The patterns of the routes, in the order of the index (`dev/gen-rest-index.py`).
fn route_patterns() -> &'static [(String, regex::Regex)] {
    static PATTERNS: std::sync::OnceLock<Vec<(String, regex::Regex)>> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        golden_routes()
            .keys()
            .filter_map(|route| {
                regex::Regex::new(&format!("(?i)^{route}$"))
                    .ok()
                    .map(|re| (route.clone(), re))
            })
            .collect()
    })
}

/// The schema of every route that has one (`dev/gen-rest-schemas.py`): `{"schemas": [...], "routes": {route: index}}`.
fn route_schemas() -> &'static Value {
    static SCHEMAS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    SCHEMAS.get_or_init(|| {
        serde_json::from_str(include_str!("route_schemas.json"))
            .expect("the route schemas are valid JSON")
    })
}

impl Rest<'_> {
    /// The routes of the active plugins (`rest_api_init` at priority 10, before the core's at 99).
    fn plugin_routes(&self) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        for index in self.site.plugins.rest_index() {
            // The plugin's tests make sure its table is a JSON object.
            if let Ok(routes) = serde_json::from_str::<Map<String, Value>>(index) {
                out.extend(routes);
            }
        }
        out
    }

    /// Every route of the index in its order: the plugins' come after `oembed/1.0`, before `wp/v2`.
    fn route_table(&self) -> Vec<(String, Value)> {
        let mut plugins = Some(self.plugin_routes());
        let mut out = Vec::new();
        for (route, entry) in golden_routes() {
            if entry.get("namespace").and_then(Value::as_str) == Some("wp/v2")
                && let Some(plugins) = plugins.take()
            {
                out.extend(plugins);
            }
            out.push((route.clone(), entry.clone()));
        }
        out.extend(plugins.unwrap_or_default());
        out
    }

    /// The namespaces in the order of the index.
    pub(crate) fn namespaces(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (_, entry) in self.route_table() {
            if let Some(ns) = entry
                .get("namespace")
                .and_then(Value::as_str)
                .filter(|ns| !ns.is_empty())
                && !out.iter().any(|seen| seen == ns)
            {
                out.push(ns.to_owned());
            }
        }
        out
    }

    /// `path` (after `/wp-json`) is a route of an active plugin.
    pub fn is_plugin_route(&self, path: &str) -> bool {
        !self.site.plugins.is_empty() && self.plugin_route_of(path.trim_end_matches('/')).is_some()
    }

    /// The route of a plugin that `path` matches, with its description.
    fn plugin_route_of(&self, path: &str) -> Option<(String, Value)> {
        self.plugin_routes().into_iter().find(|(route, _)| {
            regex::Regex::new(&format!("(?i)^{route}$")).is_ok_and(|re| re.is_match(path))
        })
    }

    /// `rest_pre_dispatch` of the plugins: an error instead of the route.
    /// `embedded` is an internal request of `embed_links()`: a GET without the body of the outer request.
    async fn plugin_pre_dispatch(
        &self,
        route: &str,
        query: &str,
        embedded: bool,
    ) -> Result<Option<Outcome>> {
        if self.site.plugins.is_empty() {
            return Ok(None);
        }
        let route = if route.len() > 1 {
            route.trim_end_matches('/')
        } else {
            route
        };
        let mut params = rustpress_core::canonical::parse_qs(query);
        match self.request.as_ref().filter(|_| !embedded).map(|r| &r.body) {
            Some(edit::Body::Form(pairs) | edit::Body::Multipart { fields: pairs, .. }) => {
                params.extend(pairs.iter().cloned())
            }
            Some(edit::Body::Json(Value::Object(map))) => {
                params.extend(map.iter().filter_map(|(k, v)| match v {
                    Value::String(s) => Some((k.clone(), s.clone())),
                    Value::Number(n) => Some((k.clone(), n.to_string())),
                    _ => None,
                }))
            }
            _ => {}
        }
        let request = rustpress_core::native::RestPreDispatch {
            site: self.site,
            method: if embedded { "GET" } else { self.method() },
            route,
            params: &params,
            user: self.blank.viewer.as_ref(),
        };
        let Some(answer) = self.site.plugins.rest_pre_dispatch(&request).await? else {
            return Ok(None);
        };
        let code = answer
            .data
            .get("code")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let message = answer
            .data
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        // The message is already in the site's language (the plugin's text domain).
        Ok(Some(Err(crate::error::RestError::new(
            code,
            crate::error::Msg::new("%s").with(&[message]),
            answer.status,
        )
        .before_dispatch())))
    }

    /// A request that an endpoint of a plugin takes (`register_rest_route()`).
    async fn plugin_route(&self, route: &str) -> Result<Option<Outcome>> {
        if self.site.plugins.is_empty() {
            return Ok(None);
        }
        let route = if route.len() > 1 {
            route.trim_end_matches('/')
        } else {
            route
        };
        let no_fields = Vec::new();
        let (fields, files) = match self.request.as_ref().map(|r| &r.body) {
            Some(edit::Body::Multipart { fields, files }) => (
                fields,
                files
                    .iter()
                    .map(|f| rustpress_core::native::RestFile {
                        field: f.field.clone(),
                        filename: f.filename.clone(),
                        content_type: f.content_type.clone(),
                        bytes: f.bytes.clone(),
                    })
                    .collect(),
            ),
            Some(edit::Body::Form(pairs)) => (pairs, Vec::new()),
            _ => (&no_fields, Vec::new()),
        };
        let request = self.request.as_ref();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let services =
            rustpress_theme::head::Services::new(self.theme, self.site, &self.blank, self.registry);
        let plugin_request = rustpress_core::native::RestRequest {
            site: self.site,
            method: self.method(),
            route,
            path: &self.blank.url_path,
            query: &self.blank.raw_query,
            fields,
            files: &files,
            content_type: request
                .and_then(|r| r.content_type.as_deref())
                .unwrap_or_default(),
            remote_addr: request.and_then(|r| r.remote_addr.as_deref()),
            user_agent: request.and_then(|r| r.user_agent.as_deref()),
            referer: request.and_then(|r| r.referer.as_deref()),
            user: self.blank.viewer.as_ref(),
            now,
            mailer: self.mailer.as_deref(),
            services: &services,
        };
        let Some(answer) = self.site.plugins.rest(&plugin_request).await? else {
            return Ok(None);
        };
        // `rest_send_allow_header()`: the methods of the route, once the permission check passed.
        let allow = match self.plugin_route_of(route).filter(|_| answer.permitted) {
            Some((_, entry)) => entry
                .get("methods")
                .and_then(Value::as_array)
                .map(|m| {
                    m.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default(),
            None => String::new(),
        };
        let mut resp = Resp::item(answer.data);
        resp.status = Some(answer.status);
        resp.allow = Some(allow);
        Ok(Some(Ok(resp)))
    }
}

/// `rest_parse_embed_param()`: `None` without `_embed`; `Some(None)` embeds every relation (also for `0`, `1`,
/// `true` and an empty value, which PHP reads as "all"), otherwise the relations named.
fn embed_param(params: &Params) -> Option<Option<Vec<String>>> {
    if !params.has("_embed") {
        return None;
    }
    let value = params.get("_embed").unwrap_or_default();
    if matches!(value, "" | "0" | "1" | "true") {
        return Some(None);
    }
    let rels: Vec<String> = value
        .split([',', ' ', '\t', '\n', '\r'])
        .filter(|r| !r.is_empty())
        .map(str::to_owned)
        .collect();
    Some(if rels.is_empty() { None } else { Some(rels) })
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_route_pattern_compiles() {
        assert_eq!(super::route_patterns().len(), super::golden_routes().len());
    }

    #[test]
    fn options_paths_find_their_route() {
        let find = |path: &str| {
            super::route_patterns()
                .iter()
                .find(|(_, re)| re.is_match(path))
                .map(|(route, _)| route.clone())
        };
        assert_eq!(find("/wp/v2/settings").as_deref(), Some("/wp/v2/settings"));
        assert_eq!(
            find("/wp/v2/posts/12").as_deref(),
            Some(r"/wp/v2/posts/(?P<id>[\d]+)")
        );
        assert_eq!(
            find("/wp/v2/templates/twentytwentyfive//index").as_deref(),
            Some(r#"/wp/v2/templates/(?P<id>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)"#)
        );
    }
}
