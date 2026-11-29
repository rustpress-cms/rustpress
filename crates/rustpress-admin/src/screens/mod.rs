//! The screens of `wp-admin`: request handling, sign-in check and the pages themselves.

use std::sync::Arc;

use rustpress_auth::setcookie::{CookiePaths, SetCookie};
use rustpress_auth::{Auth, CurrentUser, Roles, Scheme};
use rustpress_core::Site;
use rustpress_core::formatting::{esc_attr, esc_html};
use rustpress_core::native::{ActivePlugin, AdminContext, AdminPage};
use rustpress_db::{Db, Writer};

use crate::adminbar::BarContext;
use crate::chrome::{self, Assets, ChromeEnv, Screen};
use crate::login::LoginResponse;
use crate::menu::{AdminMenu, MenuContext};
use crate::registry::LoaderEnv;

pub mod ajax;
pub mod ajax_comments;
mod ajax_legacy;
pub mod ajax_media;
mod ajax_misc;
mod ajax_privacy;
pub mod ajax_terms;
mod attachment_edit;
mod authorize_app;
mod bare_pages;
pub mod block_editor;
pub mod boot_page;
pub mod comments;
pub mod common;
mod custom_header;
mod customize;
pub mod dashboard;
mod directory;
pub mod editor;
pub mod export;
mod file_editor;
pub mod general;
mod image_edit;
mod inline_edit;
mod install;
pub mod media_lib;
pub mod media_ui;
mod media_upload;
pub mod meta_boxes;
mod nav_menus;
pub mod notices;
pub mod options;
pub mod pages;
mod permalink;
pub mod plugins;
pub mod post_edit;
pub mod posts;
pub mod privacy;
mod privacy_requests;
mod quick_edit;
pub mod revision;
pub mod settings;
pub mod site_editor;
mod site_health;
mod site_health_info;
mod template_text;
pub mod terms;
pub mod themes;
pub mod timezones;
mod update_core;
pub mod user_edit;
pub mod users;
mod widgets;

/// The answer of a screen is the one of the sign-in page: status, headers, cookies, body.
pub type AdminResponse = LoginResponse;

/// What the screens need from the site.
pub struct AdminEnv<'a> {
    pub site: &'a Site,
    pub db: &'a Db,
    /// Present when writing is allowed.
    pub writer: Option<&'a Writer>,
    pub auth: &'a Auth,
    pub roles: &'a Roles,
    pub loader: LoaderEnv,
    pub https: bool,
    pub now: i64,
    /// The installed languages of the language drop-down.
    pub languages: Vec<crate::login::LanguageOption>,
    /// The languages `wp_get_available_translations()` knows: `(locale, native name, lang)`.
    pub available_translations: Vec<(String, String, String)>,
    /// Whether the active theme is a block theme (the Appearance menu differs).
    pub block_theme: bool,
    /// The active theme and the block registry (the block editor needs them).
    pub theme: &'a rustpress_theme::Theme,
    pub registry: &'a rustpress_blocks::Registry,
    /// Sends e-mail; without it every message fails (`wp_mail()` on a host that cannot send).
    pub mailer: Option<std::sync::Arc<dyn crate::login::Mail>>,
    /// `wp_mail()` for the plugins, with the headers and attachments they send.
    pub plugin_mailer: Option<std::sync::Arc<dyn rustpress_core::native::Mailer>>,
}

impl AdminEnv<'_> {
    /// What the messages WordPress sends on its own need.
    pub fn mail_ctx(&self) -> crate::mail::MailCtx<'_> {
        crate::mail::MailCtx {
            site: self.site,
            db: self.db,
            writer: self.writer,
            now: self.now,
            mailer: self.mailer.as_ref(),
        }
    }

    /// `wp_mail()`: a plain text message; `false` when it could not be sent.
    pub async fn send_mail(&self, to: &str, subject: &str, message: &str) -> bool {
        match &self.mailer {
            Some(mailer) => mailer.send(to, subject, message).await,
            None => false,
        }
    }
}

/// A request to a file in `wp-admin`.
#[derive(Debug, Clone, Default)]
pub struct AdminRequest {
    pub post: bool,
    /// `options-general.php`; `wp-admin/` is `index.php`.
    pub file: String,
    pub query: Vec<(String, String)>,
    pub form: Vec<(String, String)>,
    /// Uploaded files of a multipart form.
    pub files: Vec<crate::multipart::FilePart>,
    pub cookies: Vec<(String, String)>,
    /// `$_SERVER['REQUEST_URI']`: path and query string.
    pub request_uri: String,
    pub remote_addr: Option<String>,
    pub user_agent: Option<String>,
    /// `$_SERVER['HTTP_REFERER']`.
    pub referer: Option<String>,
    /// `$_SERVER['HTTP_HOST']`.
    pub host: Option<String>,
}

impl AdminRequest {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn post_field(&self, name: &str) -> Option<&str> {
        self.form
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// `$_REQUEST`: the form wins over the query string.
    pub fn request(&self, name: &str) -> Option<&str> {
        self.post_field(name).or_else(|| self.get(name))
    }

    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.cookies
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Everything a screen works with.
pub struct Ctx<'a> {
    pub env: &'a AdminEnv<'a>,
    pub request: &'a AdminRequest,
    pub user: CurrentUser,
    pub token: String,
}

/// The value of `wp_referer_field()`: `esc_url( remove_query_arg( '_wp_http_referer' ) )` of the request, whose query
/// PHP builds anew (values are encoded again, `5,6` becomes `5%2C6`).
pub fn referer_field_value(request_uri: &str) -> String {
    rustpress_core::formatting::esc_url(&rustpress_core::urls::remove_query_arg(
        request_uri,
        "_wp_http_referer",
    ))
}

/// `wp_is_client_side_media_processing_enabled()`: the browser may process media in a secure context (TLS, or a host
/// named `localhost`).
pub fn client_side_media_processing(ctx: &Ctx<'_>) -> bool {
    let host = ctx
        .request
        .host
        .as_deref()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    ctx.env.https || host == "localhost" || host.ends_with(".localhost")
}

impl Ctx<'_> {
    pub fn site(&self) -> &Site {
        self.env.site
    }

    pub fn tr(&self, text: &str) -> String {
        self.env.site.tr(text)
    }

    pub fn can(&self, capability: &str) -> bool {
        self.user.can(capability)
    }

    pub fn admin_url(&self, path: &str) -> String {
        self.env.site.site_url(&format!("wp-admin/{path}"))
    }

    pub fn create_nonce(&self, action: &str) -> String {
        self.env
            .auth
            .create_nonce(action, self.user.id, &self.token, self.env.now)
            .unwrap_or_default()
    }

    /// `check_admin_referer()` / `wp_verify_nonce()` on `_wpnonce`.
    pub fn verify_nonce(&self, action: &str) -> bool {
        let nonce = self.request.request("_wpnonce").unwrap_or_default();
        self.env
            .auth
            .verify_nonce(nonce, action, self.user.id, &self.token, self.env.now)
            .is_some()
    }

    /// `check_admin_referer( $action, $query_arg )`.
    pub fn verify_nonce_field(&self, action: &str, field: &str) -> bool {
        let nonce = self.request.request(field).unwrap_or_default();
        self.env
            .auth
            .verify_nonce(nonce, action, self.user.id, &self.token, self.env.now)
            .is_some()
    }

    /// What the administration hooks of plugins need of the signed-in user.
    pub fn plugin_parts(&self) -> PluginParts {
        let user = self.user.clone();
        let (auth, id, token, now) = (
            self.env.auth.clone(),
            self.user.id,
            self.token.clone(),
            self.env.now,
        );
        let (verify_auth, verify_token) = (auth.clone(), token.clone());
        let origin = request_origin(self.env, self.request);
        let same_origin = self
            .request
            .referer
            .as_deref()
            .is_some_and(|r| r == origin || r.starts_with(&format!("{origin}/")));
        PluginParts {
            can: Box::new(move |capability| user.can(capability)),
            nonce: Box::new(move |action| {
                auth.create_nonce(action, id, &token, now)
                    .unwrap_or_default()
            }),
            verify: Box::new(move |nonce, action| {
                verify_auth
                    .verify_nonce(nonce, action, id, &verify_token, now)
                    .is_some()
            }),
            same_origin,
            files: self
                .request
                .files
                .iter()
                .map(|f| rustpress_core::native::RestFile {
                    field: f.field.clone(),
                    filename: f.filename.clone(),
                    content_type: f.content_type.clone(),
                    bytes: f.bytes.clone(),
                })
                .collect(),
        }
    }

    /// The [`AdminContext`] of the screen `hook_suffix`.
    pub fn plugin_context<'a>(
        &'a self,
        parts: &'a PluginParts,
        hook_suffix: &'a str,
    ) -> AdminContext<'a> {
        AdminContext {
            site: self.env.site,
            writer: self.env.writer,
            user: self.user.id,
            now: self.env.now,
            hook_suffix,
            post: self.request.post,
            request_uri: &self.request.request_uri,
            query: &self.request.query,
            form: &self.request.form,
            same_origin: parts.same_origin,
            can: parts.can.as_ref(),
            nonce: parts.nonce.as_ref(),
            verify_nonce: parts.verify.as_ref(),
            user_agent: self.request.user_agent.as_deref(),
            wp_version: &self.env.loader.version,
            wp_root: self
                .env
                .loader
                .includes
                .parent()
                .unwrap_or(&self.env.loader.includes),
            edited_post: None,
            block_editor: false,
            taxonomy: None,
            edited_term: None,
            screen_id: "",
            typenow: "",
            files: &parts.files,
            mailer: self.env.plugin_mailer.as_deref(),
            remote_addr: self.request.remote_addr.as_deref().unwrap_or_default(),
            referer: self.request.referer.as_deref(),
        }
    }

    /// `wp_nonce_field( $action, $name )`.
    pub fn nonce_field_named(&self, action: &str, name: &str) -> String {
        format!(
            "<input type=\"hidden\" id=\"{name}\" name=\"{name}\" value=\"{}\" /><input type=\"hidden\" name=\"_wp_http_referer\" value=\"{}\" />",
            self.create_nonce(action),
            referer_field_value(&self.request.request_uri)
        )
    }

    /// `wp_nonce_field( $action )`.
    pub fn nonce_field(&self, action: &str) -> String {
        format!(
            "<input type=\"hidden\" id=\"_wpnonce\" name=\"_wpnonce\" value=\"{}\" /><input type=\"hidden\" name=\"_wp_http_referer\" value=\"{}\" />",
            self.create_nonce(action),
            referer_field_value(&self.request.request_uri)
        )
    }

    /// `settings_fields( $group )`.
    pub fn settings_fields(&self, group: &str) -> String {
        format!(
            "<input type='hidden' name='option_page' value='{}' /><input type=\"hidden\" name=\"action\" value=\"update\" />{}",
            esc_attr(group),
            self.nonce_field(&format!("{group}-options"))
        )
    }
}

/// What a plugin sends itself while a page loads: the headers of the administration area, then its own (`header()`
/// replaces one of the same name, which moves to the end).
pub(crate) fn plugin_output(own: Vec<(String, String)>, body: String) -> AdminResponse {
    let mut headers = page_headers();
    for (name, value) in own {
        headers.retain(|(n, _)| !n.eq_ignore_ascii_case(&name));
        headers.push((name, value));
    }
    AdminResponse {
        status: 200,
        headers,
        cookies: Vec::new(),
        body,
        bytes: Vec::new(),
    }
}

/// `nocache_headers()` and the frame headers of the administration area.
pub fn page_headers() -> Vec<(String, String)> {
    vec![
        ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
        (
            "Cache-Control".into(),
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        ),
        (
            "Referrer-Policy".into(),
            "strict-origin-when-cross-origin".into(),
        ),
        ("X-Frame-Options".into(), "SAMEORIGIN".into()),
        (
            "Content-Security-Policy".into(),
            "frame-ancestors 'self';".into(),
        ),
        ("Content-Type".into(), "text/html; charset=UTF-8".into()),
    ]
}

fn paths(site: &Site) -> CookiePaths {
    CookiePaths::from_urls(&site.settings.home, &site.settings.siteurl)
}

/// `wp_user_settings()`: the cookies that carry the user's interface settings.
async fn user_settings_cookies(
    env: &AdminEnv<'_>,
    request: &AdminRequest,
    user_id: u64,
) -> Vec<SetCookie> {
    let key = format!("{}user-settings", env.db.table_prefix());
    let stored = env
        .db
        .user_meta(user_id, &key)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let stored_time: i64 = env
        .db
        .user_meta(
            user_id,
            &format!("{}user-settings-time", env.db.table_prefix()),
        )
        .await
        .ok()
        .flatten()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    if let Some(cookie) = request.cookie(&format!("wp-settings-{user_id}")) {
        let cleaned: String = cookie
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '=' | '&' | '-' | '_'))
            .collect();
        if cleaned == stored {
            return Vec::new();
        }
        let current: i64 = request
            .cookie(&format!("wp-settings-time-{user_id}"))
            .map(|t| t.chars().filter(char::is_ascii_digit).collect::<String>())
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        if current > stored_time {
            return Vec::new();
        }
    }
    let site_path = paths(env.site).site;
    let secure = env.site.settings.siteurl.starts_with("https");
    let year = 31_536_000;
    let value = if stored.is_empty() {
        "deleted".to_owned()
    } else {
        stored.clone()
    };
    let first_expires = if stored.is_empty() { 1 } else { env.now + year };
    vec![
        SetCookie {
            name: format!("wp-settings-{user_id}"),
            value,
            expires: Some(first_expires),
            path: site_path.clone(),
            domain: None,
            secure,
            http_only: false,
        },
        SetCookie {
            name: format!("wp-settings-time-{user_id}"),
            value: env.now.to_string(),
            expires: Some(env.now + year),
            path: site_path,
            domain: None,
            secure,
            http_only: false,
        },
    ]
}

/// `( is_ssl() ? 'https://' : 'http://' ) . $_SERVER['HTTP_HOST']`: where the request went, the site's own address
/// when the request names no host.
pub fn request_origin(env: &AdminEnv<'_>, request: &AdminRequest) -> String {
    match request.host.as_deref().filter(|h| !h.is_empty()) {
        Some(host) => format!("{}://{host}", if env.https { "https" } else { "http" }),
        None => {
            let siteurl = &env.site.settings.siteurl;
            match siteurl.split_once("://") {
                Some((scheme, rest)) => {
                    format!("{scheme}://{}", rest.split('/').next().unwrap_or_default())
                }
                None => siteurl.clone(),
            }
        }
    }
}

/// `auth_redirect()` for somebody who is not signed in.
pub(crate) fn auth_redirect(env: &AdminEnv<'_>, request: &AdminRequest) -> AdminResponse {
    let current = format!("{}{}", request_origin(env, request), request.request_uri);
    let login = format!(
        "{}?redirect_to={}&reauth=1",
        env.site.site_url("wp-login.php"),
        rustpress_core::canonical::php_urlencode(&current)
    );
    redirect(&login)
}

/// `wp_die()` for the administration area.
pub fn die(env: &AdminEnv<'_>, status: u16, title: &str, message: &str) -> AdminResponse {
    AdminResponse {
        status,
        headers: page_headers(),
        cookies: Vec::new(),
        body: crate::die::page(env.site, &env.site.tr(title), message),
        bytes: Vec::new(),
    }
}

/// What the preview of the Customizer prints at the end of a page of the website for the signed-in user of the
/// request (`customize_preview_settings()` and the exports of the widgets and of selective refresh).
pub async fn customize_preview_exports(
    env: &AdminEnv<'_>,
    original: &rustpress_core::Site,
    request: &AdminRequest,
    q: &rustpress_core::QueryResult,
    preview: &rustpress_core::customize::Preview,
) -> String {
    // The website knows the user from the cookie of `logged_in`.
    let name = env.auth.cookie_name(Scheme::LoggedIn);
    let session = match request.cookie(&name) {
        Some(cookie) => env
            .auth
            .validate_cookie(env.db, cookie, Scheme::LoggedIn, env.now, false)
            .await
            .ok()
            .flatten(),
        None => None,
    };
    // A visitor may look at a changeset that exists; the exports then have no settings.
    let (user, token) = match session {
        Some(session) => match CurrentUser::load(env.db, env.roles, &session.user).await {
            Ok(user) => (user, session.token),
            Err(_) => return String::new(),
        },
        None => (CurrentUser::nobody(), String::new()),
    };
    let stored = AdminEnv {
        site: original,
        db: env.db,
        writer: env.writer,
        auth: env.auth,
        roles: env.roles,
        loader: env.loader.clone(),
        https: env.https,
        now: env.now,
        languages: env.languages.clone(),
        available_translations: Vec::new(),
        block_theme: env.block_theme,
        theme: env.theme,
        registry: env.registry,
        mailer: env.mailer.clone(),
        plugin_mailer: env.plugin_mailer.clone(),
    };
    let stored_ctx = Ctx {
        env: &stored,
        request,
        user: user.clone(),
        token: token.clone(),
    };
    let ctx = Ctx {
        env,
        request,
        user,
        token,
    };
    customize::preview_exports(&ctx, &stored_ctx, q, preview).await
}

/// Handles a request to a file in `wp-admin`.
pub async fn handle(env: &AdminEnv<'_>, request: &AdminRequest) -> AdminResponse {
    if request.file == "admin-ajax.php" || request.file == "async-upload.php" {
        return ajax::handle(env, request).await;
    }
    // Pages of an installed site that need no sign-in.
    match request.file.as_str() {
        "install.php" => return bare_pages::install(env),
        "upgrade.php" => return bare_pages::upgrade(env),
        "setup-config.php" => return bare_pages::setup_config(env),
        _ => {}
    }
    // The signed-in user: the `auth` cookie of this connection's scheme.
    let (scheme, name) = if env.https {
        (Scheme::SecureAuth, env.auth.cookie_name(Scheme::SecureAuth))
    } else {
        (Scheme::Auth, env.auth.cookie_name(Scheme::Auth))
    };
    let session = match request.cookie(&name) {
        Some(cookie) => env
            .auth
            .validate_cookie(env.db, cookie, scheme, env.now, false)
            .await
            .ok()
            .flatten(),
        None => None,
    };
    let Some(session) = session else {
        return auth_redirect(env, request);
    };
    let Ok(user) = CurrentUser::load(env.db, env.roles, &session.user).await else {
        return die(
            env,
            500,
            "WordPress &rsaquo; Error",
            "<p>The user could not be loaded.</p>",
        );
    };
    let ctx = Ctx {
        env,
        request,
        user,
        token: session.token.clone(),
    };
    // `admin.php` saves the Screen Options before any page runs.
    if let Some(response) = common::set_screen_options(&ctx).await {
        return response;
    }
    // `user_can_access_admin_page()`: the pages of the menu are only for those the menu is for.
    if let Some(capabilities) = menu_capabilities(&request.file)
        && !capabilities.iter().any(|capability| ctx.can(capability))
    {
        return access_denied(&ctx);
    }
    // The menu of a classic theme has this page.
    if request.file == "nav-menus.php" && !env.block_theme && !ctx.can("edit_theme_options") {
        return access_denied(&ctx);
    }
    // `admin.php`: the parent of a plugin page is `{$pagenow}?post_type={$typenow}` when the request names a post type.
    let typed_parent = request
        .request("post_type")
        .filter(|t| env.site.types.post_type_exists(t))
        .map(|t| format!("{}?post_type={t}", request.file));
    if let Some(slug) = request.get("page").filter(|p| !p.is_empty())
        && let Some((plugin, page)) = typed_parent
            .as_deref()
            .and_then(|parent| env.site.plugins.admin_page_of(env.site, parent, slug))
            .or_else(|| {
                env.site
                    .plugins
                    .admin_page_of(env.site, &request.file, slug)
            })
    {
        if !ctx.can(page.capability) {
            return die(
                env,
                403,
                "WordPress &rsaquo; Error",
                &ctx.tr("Sorry, you are not allowed to access this page."),
            );
        }
        return plugin_page(&ctx, plugin, &page).await;
    }
    // `Custom_Image_Header::init()` adds the page with `add_theme_page()`.
    if request.file == "themes.php"
        && request.get("page") == Some("custom-header")
        && custom_header::available(&ctx)
    {
        if !ctx.can("edit_theme_options") {
            return die(
                env,
                403,
                "WordPress &rsaquo; Error",
                &ctx.tr("Sorry, you are not allowed to access this page."),
            );
        }
        return custom_header::page(&ctx).await;
    }
    let mut response = match request.file.as_str() {
        "" | "index.php" => dashboard::page(&ctx).await,
        "options-general.php" => general::page(&ctx).await,
        "options-writing.php" => settings::writing(&ctx).await,
        "options-reading.php" => settings::reading(&ctx).await,
        "options-discussion.php" => settings::discussion(&ctx).await,
        "options-media.php" => settings::media(&ctx).await,
        "edit.php" => posts::page(&ctx).await,
        "post.php" => post_edit::post_php(&ctx).await,
        "post-new.php" => post_edit::post_new(&ctx).await,
        "options.php" => options::handle(&ctx).await,
        "edit-tags.php" => terms::page(&ctx).await,
        "term.php" => terms::edit_page(&ctx).await,
        "upload.php" => media_lib::upload_php(&ctx).await,
        "media-new.php" => media_lib::media_new(&ctx).await,
        "media-upload.php" => media_upload::media_upload(&ctx).await,
        "edit-comments.php" => comments::page(&ctx).await,
        "comment.php" => comments::comment_php(&ctx).await,
        "users.php" => users::page(&ctx).await,
        "profile.php" => user_edit::profile(&ctx).await,
        "user-edit.php" => user_edit::user_edit(&ctx).await,
        "user-new.php" => user_edit::user_new(&ctx).await,
        "tools.php" => pages::tools(&ctx).await,
        "theme-editor.php" => file_editor::theme_editor(&ctx).await,
        "plugin-editor.php" => file_editor::plugin_editor(&ctx).await,
        "import.php" => pages::import(&ctx).await,
        "export.php" => export::page(&ctx).await,
        "options-permalink.php" => permalink::page(&ctx).await,
        "options-privacy.php" => privacy::page(&ctx).await,
        "privacy-policy-guide.php" => privacy::guide(&ctx).await,
        "themes.php" => themes::page(&ctx).await,
        "site-editor.php" => site_editor::page(&ctx).await,
        "revision.php" => revision::page(&ctx).await,
        "font-library.php" => boot_page::font_library(&ctx).await,
        "options-connectors.php" => boot_page::connectors(&ctx).await,
        "plugins.php" => plugins::page(&ctx).await,
        "plugin-install.php" => install::plugin_install(&ctx).await,
        "theme-install.php" => install::theme_install(&ctx).await,
        "update.php" => {
            if !matches!(request.get("action"), Some("upload-plugin" | "upload-theme" | "install-plugin" | "install-theme" | "upgrade-plugin" | "upgrade-theme" | "update-selected" | "update-selected-themes" | "activate-plugin")) {
                bare_pages::empty()
            } else {
                install::update_php(&ctx).await
            }
        }
        "menu.php" | "admin-header.php" => bare_pages::empty(),
        "admin.php" => {
            // `admin.php?page=...`: a page of a plugin's menu, and there is none.
            if request.request("page").is_some_and(|p| !p.is_empty()) {
                die(env, 403, "WordPress &rsaquo; Error", &ctx.tr("Sorry, you are not allowed to access this page."))
            } else {
                bare_pages::empty()
            }
        }
        "media.php" => bare_pages::media(&ctx.admin_url("")),
        // The screens of themes that are not block themes.
        "nav-menus.php" => nav_menus::nav_menus(&ctx).await,
        // The menu of a classic theme has the page, and `wp-admin/includes/menu.php` stops who may not use it.
        "widgets.php" if !env.block_theme && !ctx.can("edit_theme_options") => access_denied(&ctx),
        "widgets.php" if !ctx.can("edit_theme_options") => higher_permission(&ctx, "Sorry, you are not allowed to edit theme options on this site.", 403),
        "widgets.php" if !env.block_theme => widgets::page(&ctx).await,
        "widgets.php" => die(env, 500, "WordPress &rsaquo; Error", &ctx.tr("The theme you are currently using is not widget-aware, meaning that it has no sidebars that you are able to change. For information on making your theme widget-aware, please <a href=\"https://developer.wordpress.org/themes/functionality/widgets/\">follow these instructions</a>.")),
        "link-manager.php" | "link-add.php" | "link.php" if !(ctx.user.can_manage_links_if_enabled() && ctx.can("install_plugins")) => die(env, 500, "WordPress &rsaquo; Error", &ctx.tr("Sorry, you are not allowed to edit the links for this site.")),
        "network.php" if !ctx.can("setup_network") => die_message(env, 500, &ctx.tr("Sorry, you are not allowed to manage options for this site.")),
        // `WP_Customize_Manager::setup_theme()` dies before the translations are loaded.
        "customize.php" if !ctx.can("edit_theme_options") => AdminResponse {
            status: 403,
            headers: page_headers(),
            cookies: Vec::new(),
            body: crate::die::page_before_translations(env.site, "WordPress &rsaquo; Error", "<h1>You need a higher level of permission.</h1><p>Sorry, you are not allowed to customize this site.</p>"),
            bytes: Vec::new(),
        },
        "customize.php" => customize::page(&ctx).await,
        "press-this.php" if !ctx.can("edit_posts") => die(env, 403, &ctx.tr("You need a higher level of permission."), &ctx.tr("Sorry, you are not allowed to create posts as this user.")),
        "press-this.php" if !ctx.can("activate_plugins") => die(env, 200, &ctx.tr("Installation Required"), &ctx.tr("Press This is not available. Please contact your site administrator.")),
        "link-manager.php" | "link-add.php" | "link.php" => {
            let url = ctx.admin_url(&format!("update.php?action=install-plugin&plugin=link-manager&_wpnonce={}", ctx.create_nonce("install-plugin_link-manager")));
            die(env, 500, "WordPress &rsaquo; Error", &sprintf_html(&ctx.tr("If you are looking to use the link manager, please install the <a href=\"%s\">Link Manager plugin</a>."), &rustpress_core::formatting::esc_url(&url)))
        }
        "ms-admin.php" | "ms-edit.php" => redirect(&ctx.admin_url("")),
        // Without a network the files of its administration send the user to the pages of the site.
        "ms-options.php" => redirect(&ctx.admin_url("settings.php")),
        "ms-sites.php" => redirect(&ctx.admin_url("sites.php")),
        "ms-themes.php" => redirect(&ctx.admin_url("themes.php")),
        "ms-upgrade-network.php" => redirect(&ctx.admin_url("upgrade.php")),
        "ms-users.php" => redirect(&ctx.admin_url("users.php")),
        "moderation.php" => redirect(&ctx.admin_url("edit-comments.php?comment_status=moderated")),
        "ms-delete-site.php" | "my-sites.php" => die_message(env, 500, &ctx.tr("Multisite support is not enabled.")),
        "network.php" => die_message(env, 500, &rustpress_core::i18n::sprintf(&ctx.tr("You must define the %1$s constant as true in your %2$s file to allow creation of a Network."), &["<code>WP_ALLOW_MULTISITE</code>", "<code>wp-config.php</code>"])),
        "press-this.php" => {
            let url = ctx.admin_url(&format!("update.php?action=install-plugin&plugin=press-this&from=press-this&_wpnonce={}", ctx.create_nonce("install-plugin_press-this")));
            let link = format!("<a href=\"{}\" class=\"install-now\" data-slug=\"press-this\" data-name=\"press-this\" aria-label=\"{}\">{}</a>", rustpress_core::formatting::esc_url(&url), esc_attr(&ctx.site().trx("Install Now", "plugin")), ctx.site().trx("Install Now", "plugin"));
            let mut response = die(env, 200, &ctx.tr("Installation Required"), &format!("{}<br />{link}", ctx.tr("The Press This plugin is required.")));
            response.status = 200;
            response
        }
        // Files that only define functions or print parts of a screen.
        "custom-background.php" | "custom-header.php" | "edit-form-advanced.php" | "edit-form-blocks.php" | "edit-form-comment.php" | "edit-link-form.php" | "edit-tag-form.php" | "install-helper.php" | "link-parse-opml.php" | "options-head.php" | "site-health-info.php" | "widgets-form.php" | "widgets-form-blocks.php" => bare_pages::include_only(200),
        "upgrade-functions.php" => bare_pages::include_only(500),
        "authorize-application.php" => authorize_app::page(&ctx).await,
        "about.php" | "credits.php" | "freedoms.php" | "contribute.php" | "privacy.php" => pages::about(&ctx, &request.file).await,
        "site-health.php" => site_health::page(&ctx).await,
        "export-personal-data.php" => privacy_requests::page(&ctx, privacy_requests::Kind::Export).await,
        "erase-personal-data.php" => privacy_requests::page(&ctx, privacy_requests::Kind::Erase).await,
        "update-core.php" => update_core::page(&ctx).await,
        other => unavailable(&ctx, other).await,
    };
    let mut cookies = user_settings_cookies(env, request, ctx.user.id).await;
    cookies.extend(std::mem::take(&mut response.cookies));
    response.cookies = cookies;
    response
}

/// `wp_die( $message )` of a plain message: the title is the one of an error.
fn die_message(env: &AdminEnv<'_>, status: u16, message: &str) -> AdminResponse {
    die(env, status, "WordPress &rsaquo; Error", message)
}

/// `wp_die( '<h1>…permission</h1><p>message</p>', 403 )`.
fn higher_permission(ctx: &Ctx<'_>, message: &str, status: u16) -> AdminResponse {
    die(
        ctx.env,
        status,
        "WordPress &rsaquo; Error",
        &format!(
            "<h1>{}</h1><p>{}</p>",
            ctx.tr("You need a higher level of permission."),
            ctx.tr(message)
        ),
    )
}

/// The `wp_die()` of `wp-admin/includes/menu.php`, which comes before `admin_init` sends the frame headers.
fn access_denied(ctx: &Ctx<'_>) -> AdminResponse {
    let mut response = die(
        ctx.env,
        403,
        "WordPress &rsaquo; Error",
        &ctx.tr("Sorry, you are not allowed to access this page."),
    );
    response.headers.retain(|(name, _)| {
        !matches!(
            name.as_str(),
            "Referrer-Policy" | "X-Frame-Options" | "Content-Security-Policy"
        )
    });
    response
}

/// `get_site_icon_url()` for 32 and 64 pixels.
async fn site_icon(site: &rustpress_core::Site) -> Option<(String, String)> {
    let id = site.options.u64("site_icon", 0);
    if id == 0 {
        return None;
    }
    let rows = site.db.post_meta(id).await.ok()?;
    let value = |key: &str| {
        rows.iter()
            .find(|m| m.meta_key.as_deref() == Some(key))
            .and_then(|m| m.meta_value.clone())
    };
    let full = rustpress_blocks::images::attachment_url(site, &value("_wp_attached_file")?);
    let meta = value("_wp_attachment_metadata")
        .and_then(|raw| rustpress_blocks::images::Metadata::parse(&raw))?;
    let url = |size: u64| {
        rustpress_blocks::images::intermediate_url(&full, &meta, size, size)
            .unwrap_or_else(|| full.clone())
    };
    Some((url(32), url(64)))
}

/// `sprintf()` with one string, not escaped.
fn sprintf_html(format: &str, value: &str) -> String {
    rustpress_core::i18n::sprintf(format, &[value])
}

/// The capabilities (any of them) the menu of WordPress asks for a page.
fn menu_capabilities(file: &str) -> Option<&'static [&'static str]> {
    Some(match file {
        "options-general.php"
        | "options-writing.php"
        | "options-reading.php"
        | "options-discussion.php"
        | "options-media.php"
        | "options-permalink.php"
        | "options-connectors.php" => &["manage_options"],
        "options-privacy.php" => &["manage_privacy_options"],
        "plugins.php" => &["activate_plugins"],
        "plugin-install.php" => &["install_plugins"],
        "plugin-editor.php" => &["edit_plugins"],
        "themes.php" => &["switch_themes", "edit_theme_options"],
        "theme-editor.php" => &["edit_themes"],
        "site-editor.php" | "font-library.php" => &["edit_theme_options"],
        "edit.php" | "post-new.php" | "edit-comments.php" | "tools.php" => &["edit_posts"],
        "upload.php" | "media-new.php" => &["upload_files"],
        "import.php" => &["import"],
        "export.php" => &["export"],
        "site-health.php" => &["view_site_health_checks"],
        "update-core.php" => &["update_core"],
        "export-personal-data.php" => &["export_others_personal_data"],
        "erase-personal-data.php" => &["erase_others_personal_data"],
        _ => return None,
    })
}

/// A screen of WordPress that RustPress does not have yet.
async fn unavailable(ctx: &Ctx<'_>, file: &str) -> AdminResponse {
    let exists = ctx
        .env
        .loader
        .includes
        .parent()
        .is_some_and(|root| rustpress_core::files::is_file(&root.join("wp-admin").join(file)));
    if !exists {
        return die(
            ctx.env,
            404,
            "WordPress &rsaquo; Error",
            &format!("<p>{}</p>", ctx.tr("The requested page does not exist.")),
        );
    }
    let content = format!(
        "<div class=\"wrap\">\n<h1>{}</h1>\n{}\n</div>\n\n",
        esc_html(file),
        notices::admin_notice(
            "This screen is not available in RustPress yet.",
            &["notice-warning"]
        )
    );
    let mut response = render(
        ctx,
        &Screen {
            file: file.to_owned(),
            title: file.to_owned(),
            ..Default::default()
        },
        &content,
        &Assets::default(),
    )
    .await;
    response.status = 501;
    response
}

/// The closures behind an [`AdminContext`].
pub struct PluginParts {
    can: Box<dyn Fn(&str) -> bool + Send + Sync>,
    nonce: Box<dyn Fn(&str) -> String + Send + Sync>,
    verify: Box<dyn Fn(&str, &str) -> bool + Send + Sync>,
    same_origin: bool,
    files: Vec<rustpress_core::native::RestFile>,
}

/// A page a plugin added to the menu (`admin.php?page=` or `<parent>?page=`): the plugin's output in the frame.
async fn plugin_page(ctx: &Ctx<'_>, plugin: &dyn ActivePlugin, page: &AdminPage) -> AdminResponse {
    let hook = ctx.site().plugins.page_hook(ctx.site(), page);
    // A page of a plugin's own menu is `admin.php`, its parent the slug of that menu.
    let own_menu = page.is_top_level()
        || ctx
            .site()
            .plugins
            .admin_pages(ctx.site())
            .iter()
            .any(|p| p.is_top_level() && p.slug == page.parent);
    let (file, parent_file) = match (page.is_top_level(), own_menu) {
        (true, _) => ("admin.php", page.slug),
        (false, true) => ("admin.php", page.parent),
        (false, false) => (page.parent, page.parent),
    };
    let parts = ctx.plugin_parts();
    let plugin_ctx = ctx.plugin_context(&parts, &hook);
    let mut load_notices = String::new();
    match plugin.admin_page_load(page.slug, &plugin_ctx).await {
        Ok(Some(rustpress_core::native::PageLoad::Redirect(location))) => {
            return redirect(&location);
        }
        Ok(Some(rustpress_core::native::PageLoad::Die {
            status,
            title,
            message,
        })) => return die(ctx.env, status, &title, &message),
        Ok(Some(rustpress_core::native::PageLoad::Output { headers, body })) => {
            return plugin_output(headers, body);
        }
        Ok(Some(rustpress_core::native::PageLoad::Notices(html))) => load_notices = html,
        Ok(None) => {}
        Err(e) => tracing::error!(page = page.slug, error = %e, "loading the plugin page failed"),
    }
    let content = match plugin.admin_page_parts(page.slug, &plugin_ctx).await {
        // A page with meta boxes: `do_meta_boxes()` where the callback calls it, with what the user changed.
        Ok(Some((parts, boxes))) => {
            let state = meta_boxes::BoxState::load(ctx, &hook, "").await;
            let boxes: Vec<meta_boxes::MetaBox> = boxes
                .into_iter()
                .map(meta_boxes::MetaBox::from_plugin)
                .collect();
            parts
                .into_iter()
                .map(|part| match part {
                    rustpress_core::native::FormPart::Html(html) => html,
                    rustpress_core::native::FormPart::MetaBoxes(context) => {
                        meta_boxes::do_meta_boxes(ctx, &boxes, &context, &state)
                    }
                })
                .collect()
        }
        Ok(None) => plugin
            .admin_page(page.slug, &plugin_ctx)
            .await
            .unwrap_or_else(|e| {
                tracing::error!(page = page.slug, error = %e, "plugin page failed");
                String::new()
            }),
        Err(e) => {
            tracing::error!(page = page.slug, error = %e, "plugin page failed");
            String::new()
        }
    };
    let plugin_help = ctx
        .site()
        .plugins
        .admin_page_help(ctx.site(), page.slug, &ctx.request.query);
    // The screen options of a plugin's list: its columns as `render_list_table_columns_preferences()` lists them.
    let options = match plugin.admin_screen_options(page.slug, ctx.site(), &ctx.request.query) {
        Some(options) => {
            let hidden = common::hidden_columns(ctx, &hook).await;
            let columns = options
                .columns
                .into_iter()
                .filter(|(key, label)| {
                    ![
                        "_title", "cb", "comment", "media", "name", "title", "username", "blogname",
                    ]
                    .contains(&key.as_str())
                        && !label.is_empty()
                })
                .map(|(key, label)| {
                    let is_hidden = hidden.contains(&key);
                    (key, label, is_hidden)
                });
            let columns: Vec<(String, String, bool)> = columns.collect();
            let per_page = match options.per_page {
                Some((option, default)) => Some((
                    option.to_owned(),
                    common::items_per_page(ctx, option, default).await,
                )),
                None => None,
            };
            // `meta_box_prefs()` of a plugin's dashboard: the boxes the user hid.
            let meta_boxes = if options.meta_boxes.is_empty() {
                None
            } else {
                let hidden: Vec<String> =
                    common::user_option(ctx, &format!("metaboxhidden_{hook}"))
                        .await
                        .and_then(|raw| rustpress_phpser::unserialize(raw.as_bytes()).ok())
                        .and_then(|v| {
                            v.as_array().map(|items| {
                                items
                                    .iter()
                                    .filter_map(|(_, v)| v.as_str().map(str::to_owned))
                                    .collect()
                            })
                        })
                        .unwrap_or_default();
                Some(
                    options
                        .meta_boxes
                        .into_iter()
                        .map(|(id, title)| {
                            let is_hidden = hidden.contains(&id);
                            (id, title, is_hidden)
                        })
                        .collect(),
                )
            };
            Some(chrome::ScreenOptions {
                columns,
                per_page,
                meta_boxes,
                ..Default::default()
            })
        }
        None => None,
    };
    let help = chrome::Help {
        tabs: plugin_help
            .tabs
            .into_iter()
            .map(|t| chrome::HelpTab {
                id: t.id,
                title: t.title,
                content: t.content,
            })
            .collect(),
        sidebar: plugin_help.sidebar,
    };
    let screen = Screen {
        file: file.to_owned(),
        parent_file: parent_file.to_owned(),
        submenu_file: Some(page.slug.to_owned()),
        title: page.page_title.clone(),
        help: Some(help),
        options,
        hook_suffix: Some(hook.clone()),
        // The callback prints its markup right after the header.
        content_inline: true,
        // `$typenow` of `admin.php`: the post type of the request, if it exists.
        post_type: ctx
            .request
            .request("post_type")
            .filter(|t| ctx.site().types.post_type_exists(t))
            .unwrap_or_default()
            .to_owned(),
        ..Default::default()
    };
    // `options-head.php` below Settings: the messages of `options.php`, and "Settings saved." for `updated`.
    let mut assets = Assets {
        notices: load_notices,
        ..Default::default()
    };
    if page.parent == "options-general.php" {
        if ctx.request.get("updated").is_some() {
            let saved = notices::SettingsError {
                setting: "general".into(),
                code: "settings_updated".into(),
                message: ctx.tr("Settings saved."),
                kind: "success".into(),
            };
            assets.notices = notices::render_settings_errors(&[saved], false);
        } else {
            assets.notices = common::settings_errors(ctx).await;
        }
    }
    render(ctx, &screen, &content, &assets).await
}

/// `media_buttons()` counts its calls in a static variable: only the first button of a page has the `id`, wherever
/// the editors and fields that print one sit.
fn first_media_button_id(body: String) -> String {
    const ID: &str = " id=\"insert-media-button\" class=\"button insert-media add_media\"";
    let Some(first) = body.find(ID) else {
        return body;
    };
    let split = first + ID.len();
    let (head, tail) = body.split_at(split);
    if !tail.contains(ID) {
        return body;
    }
    format!(
        "{head}{}",
        tail.replace(ID, " class=\"button insert-media add_media\"")
    )
}

/// The menu of the signed-in user.
async fn admin_menu(ctx: &Ctx<'_>) -> AdminMenu {
    let updates = crate::updates::counts(ctx.env.site, ctx.env.loader.includes.parent()).await;
    let pending = ctx
        .env
        .db
        .count_comments_with_status("0")
        .await
        .unwrap_or(0);
    menu_with(ctx, &updates, pending)
}

fn menu_with(ctx: &Ctx<'_>, updates: &crate::updates::UpdateCounts, pending: u64) -> AdminMenu {
    let env = ctx.env;
    let menu_context = MenuContext {
        request_uri: ctx.request.request_uri.clone(),
        block_theme: env.block_theme,
        pending_comments: pending,
        updates: (updates.total(), updates.plugins, updates.themes),
        site_title: env.site.settings.blogname.clone(),
    };
    AdminMenu::core(env.site, &ctx.user, &menu_context)
        .with_plugin_pages(&env.site.plugins.admin_pages(env.site))
        .prepare(&ctx.user)
}

/// RustPress' own notice on every screen while the active theme is a classic PHP theme without a port, for the users
/// who can switch themes: the website shows a notice of its own instead of the theme's pages.
fn unsupported_theme_notice(ctx: &Ctx<'_>) -> String {
    let env = ctx.env;
    if !ctx.user.can("switch_themes") || !rustpress_theme::classic::is_unsupported(env.theme) {
        return String::new();
    }
    let tr = |text: &str| env.site.tr(text);
    let message = tr("RustPress cannot show the active theme %1$s: it is a classic PHP theme without a port, so visitors see a notice instead of the site. Choose a block theme or Twenty Seventeen, Twenty Twenty or Twenty Twenty-One under %2$s.")
        .replacen(
            "%1$s",
            &format!(
                "<strong>{}</strong>",
                rustpress_core::formatting::esc_html(&env.theme.stylesheet)
            ),
            1,
        )
        .replacen(
            "%2$s",
            &format!(
                "<a href=\"{}\">{} &gt; {}</a>",
                rustpress_core::formatting::esc_url(&env.site.site_url("wp-admin/themes.php")),
                tr("Appearance"),
                tr("Themes"),
            ),
            1,
        );
    crate::screens::notices::notice(&message, "error", false, "", &[], true)
}

/// The frame around `content` for the signed-in user.
pub async fn render(
    ctx: &Ctx<'_>,
    screen: &Screen,
    content: &str,
    assets: &Assets,
) -> AdminResponse {
    let env = ctx.env;
    let updates = crate::updates::counts(env.site, env.loader.includes.parent()).await;
    let pending = env.db.count_comments_with_status("0").await.unwrap_or(0);
    let menu = menu_with(ctx, &updates, pending);
    // `admin_enqueue_scripts` and `admin_notices` of the plugins.
    let hook_suffix = screen
        .hook_suffix
        .clone()
        .unwrap_or_else(|| screen.file.clone());
    let parts = ctx.plugin_parts();
    let mut plugin_ctx = ctx.plugin_context(&parts, &hook_suffix);
    plugin_ctx.edited_post = screen.edited_post.as_ref();
    plugin_ctx.block_editor = screen.block_editor;
    plugin_ctx.taxonomy = screen.taxonomy.as_deref();
    plugin_ctx.edited_term = screen.edited_term.as_ref();
    let screen_id = screen.screen_id();
    let typenow = screen.typenow();
    plugin_ctx.screen_id = &screen_id;
    plugin_ctx.typenow = &typenow;
    // The help plugins add on `current_screen` comes before the screen's own tabs.
    let mut screen = screen.clone();
    if !env.site.plugins.is_empty() {
        let parent_file = if screen.parent_file.is_empty() {
            screen.file.clone()
        } else {
            screen.parent_file.clone()
        };
        screen.parent_file = env.site.plugins.parent_file(&plugin_ctx, parent_file);
        let submenu_file = screen
            .submenu_file
            .clone()
            .unwrap_or_else(|| screen.file.clone());
        screen.submenu_file = Some(env.site.plugins.submenu_file(&plugin_ctx, submenu_file));
    }
    if let Some(help) = env.site.plugins.screen_help(&plugin_ctx) {
        let own = screen.help.take().unwrap_or_default();
        let mut tabs: Vec<crate::chrome::HelpTab> = help
            .tabs
            .into_iter()
            .map(|tab| crate::chrome::HelpTab {
                id: tab.id,
                title: tab.title,
                content: tab.content,
            })
            .collect();
        tabs.extend(own.tabs);
        screen.help = Some(crate::chrome::Help {
            tabs,
            sidebar: if own.sidebar.is_empty() {
                help.sidebar
            } else {
                own.sidebar
            },
        });
    }
    let screen = &screen;
    let plugin_assets = env.site.plugins.admin_assets(&plugin_ctx);
    let notices = env
        .site
        .plugins
        .admin_notices(&plugin_ctx)
        .await
        .unwrap_or_else(|e| {
            tracing::error!(error = %e, "plugin notices failed");
            String::new()
        });
    let notices = format!("{}{notices}", unsupported_theme_notice(ctx));

    let mut loader = env.loader.clone();
    {
        let auth: Arc<Auth> = Arc::new(env.auth.clone());
        let (id, token, now) = (ctx.user.id, ctx.token.clone(), env.now);
        loader.nonce = Some(Arc::new(move |action: &str| {
            auth.create_nonce(action, id, &token, now)
                .unwrap_or_default()
        }));
    }
    let chrome_env = ChromeEnv {
        site: env.site,
        loader,
        user: &ctx.user,
        menu: &menu,
        bar: BarContext {
            updates: updates.total(),
            pending_comments: pending,
            logout_nonce: ctx.create_nonce("log-out"),
            view_item: None,
            view_archive: false,
            view_preview: None,
            command_palette: true,
            site_icon: site_icon(env.site).await,
        },
        stylesheet: env.site.settings.stylesheet.clone(),
        cookie_path: paths(env.site).cookie,
        now: env.now,
        secure: env.https,
        request_uri: ctx.request.request_uri.clone(),
        host: ctx.request.host.clone(),
        head_styles: format!(
            "{}{}{}",
            include_str!("../data/head_styles.html"),
            rustpress_theme::document::font_faces(env.theme),
            rustpress_theme::document::font_faces_from_style_variations(env.theme)
        ),
    };
    // What the command palette's scripts need on every screen: the fetch layer, the data and preferences persistence.
    let mut assets = assets.clone();
    assets.site_icon = rustpress_theme::classic::wp_site_icon(env.site)
        .await
        .unwrap_or_default();
    assets.rest_root = env.site.rest_url("/");
    if env
        .db
        .option("can_compress_scripts")
        .await
        .ok()
        .flatten()
        .is_none()
    {
        assets.compression_test = include_str!("../data/compression_test.html")
            .replace("@NONCE@", &ctx.create_nonce("update_can_compress_scripts"));
    }
    // `wp_dequeue_script()` of the plugins.
    for handle in &plugin_assets.dequeue {
        for list in [
            &mut assets.scripts,
            &mut assets.early_scripts,
            &mut assets.late_scripts,
            &mut assets.post_header_scripts,
        ] {
            list.retain(|h| h != handle);
        }
        assets.localize.retain(|(h, _, _)| h != handle);
    }
    assets.plugin_scripts.extend(plugin_assets.scripts);
    // `admin_notices` comes before `options-head.php`.
    assets.notices = format!("{notices}{}", assets.notices);
    assets.footer_text = env.site.plugins.admin_footer_text(&plugin_ctx);
    assets.update_footer = env.site.plugins.update_footer(&plugin_ctx);
    assets.admin_header = env
        .site
        .plugins
        .in_admin_header(&plugin_ctx)
        .await
        .unwrap_or_else(|e| {
            tracing::error!(error = %e, "plugin in_admin_header failed");
            String::new()
        });
    assets.plugin_body_classes = env.site.plugins.admin_body_class(&plugin_ctx);
    assets.plugin_print_styles = env.site.plugins.admin_print_styles(&plugin_ctx);
    // What the screen printed on `admin_head-{$hook_suffix}` comes first.
    let plugin_head = env
        .site
        .plugins
        .admin_head(&plugin_ctx)
        .await
        .unwrap_or_else(|e| {
            tracing::error!(error = %e, "plugin admin_head failed");
            String::new()
        });
    assets.plugin_admin_head.push_str(&plugin_head);
    // The stylesheets of the plugins: one WordPress registers joins the styles of the screen; a plugin's own comes after
    // its dependencies among the plugins' stylesheets, those of priority 10 before the emoji styles, later ones after.
    let mut printed: Vec<String> = Vec::new();
    fn plugin_style(
        style: &rustpress_core::native::Asset,
        all: &[rustpress_core::native::Asset],
        printed: &mut Vec<String>,
        out: &mut String,
    ) {
        if printed.contains(&style.handle) {
            return;
        }
        printed.push(style.handle.clone());
        for dep in &style.deps {
            if let Some(found) = all.iter().find(|s| s.handle == *dep && !s.src.is_empty()) {
                plugin_style(found, all, printed, out);
            }
        }
        let href = style.ver.as_ref().map_or_else(
            || style.src.clone(),
            |ver| rustpress_core::urls::add_query_arg(&style.src, "ver", ver),
        );
        out.push_str(&format!(
            "<link rel='stylesheet' id='{}-css' href='{}' media='{}' />\n",
            esc_attr(&style.handle),
            rustpress_core::formatting::esc_url(&href),
            esc_attr(&style.media)
        ));
    }
    // A stylesheet of WordPress a plugin enqueues late (`wp_enqueue_media()` of ACF's uploader) joins the concatenated
    // ones; its dependencies outside `load-styles.php` print in the order of the queue, after the plugin's styles before
    // it.
    let mut core_registry: Option<crate::styles::Styles> = None;
    fn late_core_style(
        registry: &mut crate::styles::Styles,
        handle: &str,
        screen_styles: &[String],
        printed: &mut Vec<String>,
        assets: &mut Assets,
    ) {
        if printed.iter().any(|h| h == handle) || screen_styles.iter().any(|h| h == handle) {
            return;
        }
        printed.push(handle.to_owned());
        let Some(dependency) = registry.deps.get(handle).cloned() else {
            return;
        };
        for dep in &dependency.deps {
            late_core_style(registry, dep, screen_styles, printed, assets);
        }
        let src = dependency.src.unwrap_or_default();
        if src.is_empty()
            || registry
                .default_dirs
                .iter()
                .any(|d| src.starts_with(d.as_str()))
        {
            assets.plugin_core_styles.push(handle.to_owned());
        } else {
            assets
                .plugin_late_styles
                .push_str(&registry.print_one(handle));
            assets.plugin_done_styles.push(handle.to_owned());
        }
    }
    // The screen's own stylesheets and their dependencies are in the queue already.
    fn closure(registry: &crate::styles::Styles, handle: &str, out: &mut Vec<String>) {
        if out.iter().any(|h| h == handle) {
            return;
        }
        out.push(handle.to_owned());
        for dep in registry
            .deps
            .get(handle)
            .map(|d| d.deps.clone())
            .unwrap_or_default()
        {
            closure(registry, &dep, out);
        }
    }
    let mut screen_styles: Vec<String> = Vec::new();
    for style in plugin_assets.styles.iter().filter(|s| !s.registered_only) {
        if style.src.is_empty() {
            if style.priority > 10 {
                if core_registry.is_none() {
                    let registry = crate::registry::default_styles(&env.loader);
                    for handle in &assets.styles {
                        closure(&registry, handle, &mut screen_styles);
                    }
                    core_registry = Some(registry);
                }
                let registry = core_registry.as_mut().expect("just set");
                late_core_style(
                    registry,
                    &style.handle,
                    &screen_styles,
                    &mut printed,
                    &mut assets,
                );
            } else {
                assets.plugin_core_styles.push(style.handle.clone());
            }
            continue;
        }
        let target = if style.priority > 10 {
            &mut assets.plugin_late_styles
        } else {
            &mut assets.plugin_styles
        };
        plugin_style(style, &plugin_assets.styles, &mut printed, target);
    }
    assets.plugin_footer = env
        .site
        .plugins
        .admin_footer(&plugin_ctx)
        .await
        .unwrap_or_else(|e| {
            tracing::error!(error = %e, "plugin admin_footer failed");
            String::new()
        });
    assets.plugin_footer_scripts = env
        .site
        .plugins
        .admin_print_footer_scripts(&plugin_ctx)
        .await
        .unwrap_or_else(|e| {
            tracing::error!(error = %e, "plugin admin_print_footer_scripts failed");
            String::new()
        });
    if !assets
        .inline
        .iter()
        .any(|(handle, _, _)| handle == "wp-api-fetch")
    {
        let nonce = ctx.create_nonce("wp_rest");
        assets.inline.push((
            "wp-api-fetch".into(),
            format!(
                "wp.apiFetch.use( wp.apiFetch.createRootURLMiddleware( {} ) );\nwp.apiFetch.nonceMiddleware = wp.apiFetch.createNonceMiddleware( {} );\nwp.apiFetch.use( wp.apiFetch.nonceMiddleware );\nwp.apiFetch.use( wp.apiFetch.mediaUploadMiddleware );\nwp.apiFetch.nonceEndpoint = {};",
                serde_json::json!(env.site.rest_url("/")),
                serde_json::json!(nonce),
                serde_json::json!(env.site.site_url("wp-admin/admin-ajax.php?action=rest-nonce"))
            ),
            "after".into(),
        ));
    }
    // `wp_set_client_side_media_processing_flag()` on `admin_init`: the browser resizes images when the page is a
    // secure context (SharedArrayBuffer).
    if client_side_media_processing(ctx) {
        assets.inline.push((
            "wp-block-editor".into(),
            "window.__clientSideMediaProcessing = true;".into(),
            "before".into(),
        ));
        let chromium = ctx
            .request
            .user_agent
            .as_deref()
            .and_then(|ua| ua.split_once("Chrome/"))
            .map(|(_, rest)| {
                rest.bytes()
                    .take_while(u8::is_ascii_digit)
                    .fold(0u64, |n, d| {
                        n.saturating_mul(10).saturating_add(u64::from(d - b'0'))
                    })
            });
        if chromium.is_some_and(|version| version >= 137) {
            assets.inline.push((
                "wp-block-editor".into(),
                "window.__documentIsolationPolicy = true;".into(),
                "before".into(),
            ));
        }
    }
    if !assets
        .inline
        .iter()
        .any(|(handle, _, _)| handle == "mediaelement-core")
    {
        // `var mejsL10n`: the strings of MediaElement.js, read from the script loader of WordPress and translated.
        let mut strings = serde_json::Map::new();
        if let Some(php) =
            rustpress_core::files::read(&env.loader.includes.join("script-loader.php"))
        {
            let re = rustpress_core::formatting::cached_plain_regex(
                r"'(mejs\.[a-z-]+)'\s*=>\s*__\(\s*'((?:[^'\\]|\\.)*)'\s*\)",
            );
            for found in re.captures_iter(&php) {
                strings.insert(
                    found[1].to_owned(),
                    serde_json::Value::from(ctx.tr(&found[2].replace("\\'", "'"))),
                );
            }
        }
        let language = env
            .site
            .locale()
            .split(['_', '-'])
            .next()
            .unwrap_or("en")
            .to_lowercase();
        let json = rustpress_blocks::php_json::encode_with(
            &serde_json::json!({"language": language, "strings": strings}),
            rustpress_blocks::php_json::Flags {
                unescaped_slashes: true,
                unescaped_unicode: false,
            },
        );
        let json = json
            .replace('<', &format!("{}u003C", char::from(92u8)))
            .replace('>', &format!("{}u003E", char::from(92u8)));
        assets.inline.push((
            "mediaelement-core".into(),
            format!("var mejsL10n = {json};"),
            "before".into(),
        ));
    }
    if !assets
        .inline
        .iter()
        .any(|(handle, _, _)| handle == "moment")
    {
        // `moment.updateLocale()` and `wp.date.setSettings()` (`wp_default_packages_inline_scripts()`).
        let site = env.site;
        let locale = site.locale_data();
        let flags = rustpress_blocks::php_json::Flags {
            unescaped_slashes: true,
            unescaped_unicode: false,
        };
        let hex_tags = |json: String| {
            json.replace('<', &format!("{}u003C", char::from(92u8)))
                .replace('>', &format!("{}u003E", char::from(92u8)))
        };
        let time_format = site.options.string("time_format", &ctx.tr("g:i a"));
        let date_format = site.options.string("date_format", &ctx.tr("F j, Y"));
        let start_of_week = site
            .options
            .string("start_of_week", "0")
            .parse::<i64>()
            .unwrap_or(0);
        let user_locale = site.locale();
        let moment = serde_json::json!({
            "months": locale.month, "monthsShort": locale.month_abbrev, "weekdays": locale.weekday, "weekdaysShort": locale.weekday_abbrev,
            "week": {"dow": start_of_week},
            "longDateFormat": {"LT": time_format, "LTS": null, "L": null, "LL": date_format, "LLL": ctx.tr("F j, Y g:i a"), "LLLL": null}
        });
        assets.inline.push((
            "moment".into(),
            format!(
                "moment.updateLocale( '{user_locale}', {} );",
                rustpress_blocks::php_json::encode_with(&moment, flags)
            ),
            "after".into(),
        ));
        let gmt_offset = site.options.string("gmt_offset", "0");
        let offset: f64 = gmt_offset.parse().unwrap_or(0.0);
        let timezone_string = site.options.string("timezone_string", "UTC");
        let abbr = if timezone_string.is_empty() {
            String::new()
        } else {
            site.date("T", env.now)
        };
        let offset_value = if offset.fract() == 0.0 {
            serde_json::json!(offset as i64)
        } else {
            serde_json::json!(offset)
        };
        let relative = serde_json::json!({
            "future": ctx.tr("%s from now"), "past": ctx.tr("%s ago"), "s": ctx.tr("a second"), "ss": ctx.tr("%d seconds"), "m": ctx.tr("a minute"), "mm": ctx.tr("%d minutes"),
            "h": ctx.tr("an hour"), "hh": ctx.tr("%d hours"), "d": ctx.tr("a day"), "dd": ctx.tr("%d days"), "M": ctx.tr("a month"), "MM": ctx.tr("%d months"), "y": ctx.tr("a year"), "yy": ctx.tr("%d years")
        });
        let date = serde_json::json!({
            "l10n": {
                "locale": user_locale, "months": locale.month, "monthsShort": locale.month_abbrev, "weekdays": locale.weekday, "weekdaysShort": locale.weekday_abbrev,
                "meridiem": {"am": locale.meridiem[0], "pm": locale.meridiem[1], "AM": locale.meridiem[2], "PM": locale.meridiem[3]},
                "relative": relative, "startOfWeek": start_of_week
            },
            "formats": {"time": time_format, "date": date_format, "datetime": ctx.tr("F j, Y g:i a"), "datetimeAbbreviated": ctx.tr("M j, Y g:i a")},
            "timezone": {"offset": offset_value, "offsetFormatted": gmt_offset.replace(".25", ":15").replace(".5", ":30").replace(".75", ":45"), "string": timezone_string, "abbr": abbr}
        });
        assets.inline.push((
            "wp-date".into(),
            hex_tags(format!(
                "wp.date.setSettings( {} );",
                rustpress_blocks::php_json::encode_with(&date, flags)
            )),
            "after".into(),
        ));
    }
    if !assets
        .inline
        .iter()
        .any(|(handle, _, _)| handle == "wp-data")
    {
        assets.inline.push((
            "wp-data".into(),
            format!("( function() {{\n\tvar userId = {};\n\tvar storageKey = \"WP_DATA_USER_\" + userId;\n\twp.data\n\t\t.use( wp.data.plugins.persistence, {{ storageKey: storageKey }} );\n}} )();", ctx.user.id),
            "after".into(),
        ));
    }
    if !assets
        .inline
        .iter()
        .any(|(handle, _, _)| handle == "wp-preferences")
    {
        let preferences = env
            .db
            .user_meta(
                ctx.user.id,
                &format!("{}persisted_preferences", env.db.table_prefix()),
            )
            .await
            .ok()
            .flatten()
            .and_then(|raw| rustpress_phpser::unserialize(raw.as_bytes()).ok())
            .map_or_else(
                || serde_json::json!(""),
                |value| rustpress_core::options::php_to_json(&value),
            );
        let preferences = rustpress_blocks::php_json::encode_with(
            &preferences,
            rustpress_blocks::php_json::Flags {
                unescaped_slashes: true,
                unescaped_unicode: true,
            },
        );
        assets.inline.push((
            "wp-preferences".into(),
            format!("( function() {{\n\t\t\t\tvar serverData = {};\n\t\t\t\tvar userId = \"{}\";\n\t\t\t\tvar persistenceLayer = wp.preferencesPersistence.__unstableCreatePersistenceLayer( serverData, userId );\n\t\t\t\tvar preferencesStore = wp.preferences.store;\n\t\t\t\twp.data.dispatch( preferencesStore ).setPersistenceLayer( persistenceLayer );\n\t\t\t}} ) ();", preferences, ctx.user.id),
            "after".into(),
        ));
    }
    let body = first_media_button_id(chrome::render(&chrome_env, screen, content, &assets));
    // Output buffers plugins start on `admin_init`.
    let body = env.site.plugins.admin_page_output(&plugin_ctx, body);
    AdminResponse {
        status: 200,
        headers: page_headers(),
        cookies: Vec::new(),
        body,
        bytes: Vec::new(),
    }
}

/// A redirect (`wp_redirect()` and `exit`).
pub fn redirect(location: &str) -> AdminResponse {
    AdminResponse {
        status: 302,
        headers: vec![
            ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
            (
                "Cache-Control".into(),
                "no-cache, must-revalidate, max-age=0, no-store, private".into(),
            ),
            (
                "Referrer-Policy".into(),
                "strict-origin-when-cross-origin".into(),
            ),
            ("X-Frame-Options".into(), "SAMEORIGIN".into()),
            (
                "Content-Security-Policy".into(),
                "frame-ancestors 'self';".into(),
            ),
            ("X-Redirect-By".into(), "WordPress".into()),
            ("Location".into(), location.to_owned()),
            ("Content-Type".into(), "text/html; charset=UTF-8".into()),
        ],
        cookies: Vec::new(),
        body: String::new(),
        bytes: Vec::new(),
    }
}
