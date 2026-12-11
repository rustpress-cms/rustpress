//! `wp-login.php`: the sign-in form, signing in, signing out, and (in `actions`) everything else the script does.

mod actions;

use rustpress_auth::password::{check_password, hash_password, needs_rehash};
use rustpress_auth::setcookie::{CookiePaths, SetCookie};
use rustpress_auth::{Auth, CurrentUser, Roles, Scheme, session};
use rustpress_core::OrLog;
use rustpress_core::Site;
use rustpress_core::formatting::{esc_attr, esc_html, esc_url};
use rustpress_db::{AuthUser, Db, Val, Writer};

use crate::deps::Ver;
use crate::registry::{LoaderEnv, default_scripts, default_styles};
use crate::tags::{Attr, inline_script_tag};

/// One installed language for the switcher at the bottom of the page.
#[derive(Debug, Clone)]
pub struct LanguageOption {
    pub locale: String,
    pub native_name: String,
    /// `lang` attribute: the first ISO code, empty when the name list does not know the language.
    pub lang: String,
}

/// How e-mail leaves the site (`wp_mail()`).
pub trait Mail: Send + Sync {
    /// Sends a plain text message; `false` when it could not be sent.
    fn send<'a>(
        &'a self,
        to: &'a str,
        subject: &'a str,
        message: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>>;

    /// The same with the extra header lines of `wp_mail()` (`From:`, `Reply-To:`).
    fn send_with_headers<'a>(
        &'a self,
        to: &'a str,
        subject: &'a str,
        message: &'a str,
        _headers: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>> {
        self.send(to, subject, message)
    }
}

/// What the sign-in page needs from the site.
pub struct LoginEnv<'a> {
    pub site: &'a Site,
    pub db: &'a Db,
    /// Present when writing is allowed; without it nobody can sign in.
    pub writer: Option<&'a Writer>,
    pub auth: &'a Auth,
    pub roles: &'a Roles,
    pub loader: LoaderEnv,
    pub languages: Vec<LanguageOption>,
    /// The title of the privacy policy page and its address, if it is published.
    pub privacy_policy: Option<(String, String)>,
    /// Whether the page is served over TLS (`is_ssl()`).
    pub https: bool,
    pub now: i64,
    /// Sends e-mail; without it every message fails, like `wp_mail()` on a server that cannot send.
    pub mailer: Option<std::sync::Arc<dyn Mail>>,
}

/// A request to `wp-login.php`.
#[derive(Debug, Clone, Default)]
pub struct LoginRequest {
    pub post: bool,
    /// The path of the request (`/wp-login.php`) and the whole request URI.
    pub path: String,
    pub request_uri: String,
    /// The `Referer` header.
    pub referer: Option<String>,
    pub query: Vec<(String, String)>,
    pub form: Vec<(String, String)>,
    pub cookies: Vec<(String, String)>,
    pub remote_addr: Option<String>,
    pub user_agent: Option<String>,
}

impl LoginRequest {
    fn get(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn post_field(&self, name: &str) -> Option<&str> {
        self.form
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// `$_REQUEST`: the form wins over the query string.
    fn request(&self, name: &str) -> Option<&str> {
        self.post_field(name).or_else(|| self.get(name))
    }

    fn cookie(&self, name: &str) -> Option<&str> {
        self.cookies
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// The answer: a page or a redirect, with headers and cookies.
#[derive(Debug, Clone, Default)]
pub struct LoginResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub cookies: Vec<SetCookie>,
    pub body: String,
    /// Sent instead of `body` when it is not empty (an image).
    pub bytes: Vec<u8>,
}

/// One entry of a `WP_Error`.
#[derive(Debug, Clone)]
pub(crate) struct LoginError {
    pub(crate) code: &'static str,
    pub(crate) message: String,
    /// `message` shows as information, anything else as an error.
    pub(crate) is_message: bool,
}

pub(crate) fn error(code: &'static str, message: String) -> LoginError {
    LoginError {
        code,
        message,
        is_message: false,
    }
}

/// `nocache_headers()` and the frame headers of the sign-in page.
pub(crate) fn page_headers() -> Vec<(String, String)> {
    vec![
        ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
        (
            "Cache-Control".into(),
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        ),
    ]
}

pub(crate) fn frame_headers() -> Vec<(String, String)> {
    vec![
        ("X-Frame-Options".into(), "SAMEORIGIN".into()),
        (
            "Content-Security-Policy".into(),
            "frame-ancestors 'self';".into(),
        ),
        (
            "Referrer-Policy".into(),
            "strict-origin-when-cross-origin".into(),
        ),
        ("Content-Type".into(), "text/html; charset=UTF-8".into()),
    ]
}

/// `sanitize_user()` without strict mode: tags and a few characters go, the rest is trimmed.
pub(crate) fn sanitize_user(raw: &str) -> String {
    let stripped = rustpress_core::formatting::strip_tags(raw);
    let mut out = String::new();
    for c in stripped.chars() {
        if c.is_control() || matches!(c, '%' | '<' | '>' | '&') {
            continue;
        }
        out.push(c);
    }
    out.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_owned()
}

/// `wp_validate_redirect()`: the address is cleaned first (`wp_sanitize_redirect()`), then only `http`/`https`
/// addresses of this site (or relative ones) pass; everything else becomes `fallback`.
pub(crate) fn validate_redirect(site: &Site, location: &str, fallback: &str) -> String {
    let home = site
        .settings
        .home
        .split_once("://")
        .map_or("", |(_, r)| r.split(['/', ':']).next().unwrap_or(""));
    validate_redirect_for_host(home, location, fallback)
}

/// [`validate_redirect`] for the host of the site.
fn validate_redirect_for_host(home: &str, location: &str, fallback: &str) -> String {
    let mut location =
        sanitize_redirect(location.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{8}', '\u{b}']));
    // Browsers obey a redirect to `//host`.
    if location.starts_with("//") {
        location = format!("http:{location}");
    }
    let test = location
        .split_once('?')
        .map_or(location.as_str(), |(before, _)| before);
    // `parse_url()`: a scheme is letters, digits, `+`, `-` and `.` before the first colon.
    let scheme = test.split_once(':').map(|(s, _)| s).filter(|s| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            && !s.contains('/')
    });
    if scheme.is_some_and(|s| s != "http" && s != "https") {
        return fallback.to_owned();
    }
    let authority = test
        .split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or_default());
    let Some(authority) = authority else {
        // Without a host there may be no scheme, user, password or port.
        if scheme.is_some() {
            return fallback.to_owned();
        }
        return location;
    };
    // `user:pass@host:port`: none of the parts may hold the characters that end them.
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((userinfo, hostport)) => (Some(userinfo), hostport),
        None => (None, authority),
    };
    if userinfo.is_some_and(|u| {
        u.is_empty() || u.contains(['/', '?', '#', '@']) || u.split(':').count() > 2
    }) {
        return fallback.to_owned();
    }
    let host = hostport.split(':').next().unwrap_or_default();
    if host.is_empty() || host.contains(['/', '?', '#', '@', ':']) {
        return fallback.to_owned();
    }
    // `allowed_redirect_hosts`: the host of the site as written, or the lower case of it.
    if host != home && host != home.to_lowercase() {
        return fallback.to_owned();
    }
    location
}

/// `wp_sanitize_redirect()`: spaces and characters outside ASCII are percent-encoded, only the characters that
/// belong in an address stay, control characters and encoded line breaks go.
pub(crate) fn sanitize_redirect(location: &str) -> String {
    let mut encoded = String::with_capacity(location.len());
    for c in location.chars() {
        if c == ' ' {
            encoded.push_str("%20");
        } else if c.is_ascii() {
            encoded.push(c);
        } else {
            let mut buffer = [0u8; 4];
            for byte in c.encode_utf8(&mut buffer).bytes() {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    let kept: String = encoded
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-~+_.?#=&;,/:%!*[]()@".contains(*c))
        .collect();
    let mut out = rustpress_core::kses::no_null(&kept, true);
    // `_deep_replace()`: encoded line breaks go, however often they were nested.
    loop {
        let next = out
            .replace("%0d", "")
            .replace("%0a", "")
            .replace("%0D", "")
            .replace("%0A", "");
        if next == out {
            return out;
        }
        out = next;
    }
}

impl LoginEnv<'_> {
    fn tr(&self, text: &str) -> String {
        self.site.tr(text)
    }

    fn login_url(&self) -> String {
        self.site.site_url("wp-login.php")
    }

    fn lostpassword_url(&self) -> String {
        format!("{}?action=lostpassword", self.login_url())
    }

    fn admin_url(&self) -> String {
        self.site.site_url("wp-admin/")
    }

    fn paths(&self) -> CookiePaths {
        CookiePaths::from_urls(&self.site.settings.home, &self.site.settings.siteurl)
    }

    fn secure_cookie_default(&self) -> bool {
        self.https
    }

    fn test_cookies(&self) -> Vec<SetCookie> {
        let paths = self.paths();
        let make = |path: &str| SetCookie {
            name: "wordpress_test_cookie".into(),
            value: "WP Cookie check".into(),
            expires: None,
            path: path.to_owned(),
            domain: None,
            secure: self.login_url().starts_with("https"),
            http_only: true,
        };
        let mut cookies = vec![make(&paths.cookie)];
        if paths.site != paths.cookie {
            cookies.push(make(&paths.site));
        }
        cookies
    }

    // ------------------------------------------------------------------ authentication

    /// `wp_authenticate()` through the filters of a default install.
    async fn authenticate(&self, login: &str, password: &str) -> Result<AuthUser, Vec<LoginError>> {
        let username = sanitize_user(login);
        let password = password.trim();
        // `wp_authenticate_username_password()`
        if username.is_empty() || password.is_empty() {
            let mut errors = Vec::new();
            if username.is_empty() {
                errors.push(error(
                    "empty_username",
                    self.tr("<strong>Error:</strong> The username field is empty."),
                ));
            }
            if password.is_empty() {
                errors.push(error(
                    "empty_password",
                    self.tr("<strong>Error:</strong> The password field is empty."),
                ));
            }
            return Err(errors);
        }
        let by_login = self.db.auth_user_by_login(&username).await.ok().flatten();
        let by_email = if by_login.is_none() && username.contains('@') {
            self.db.auth_user_by_email(&username).await.ok().flatten()
        } else {
            None
        };
        let is_email = by_login.is_none() && username.contains('@');
        let Some(mut user) = by_login.or(by_email) else {
            if is_email {
                return Err(vec![error(
                    "invalid_email",
                    self.tr("Unknown email address. Check again or try your username."),
                )]);
            }
            return Err(vec![error(
                "invalid_username",
                rustpress_core::i18n::sprintf(&self.tr("<strong>Error:</strong> The username <strong>%s</strong> is not registered on this site. If you are unsure of your username, try your email address instead."), &[&esc_html(&username)]),
            )]);
        };
        if !check_password(password, &user.user_pass) {
            let subject = if is_email {
                rustpress_core::i18n::sprintf(&self.tr("<strong>Error:</strong> The password you entered for the email address %s is incorrect."), &[&format!("<strong>{}</strong>", esc_html(&username))])
            } else {
                rustpress_core::i18n::sprintf(&self.tr("<strong>Error:</strong> The password you entered for the username %s is incorrect."), &[&format!("<strong>{}</strong>", esc_html(&username))])
            };
            return Err(vec![error(
                "incorrect_password",
                format!(
                    "{subject} <a href=\"{}\">{}</a>",
                    self.lostpassword_url(),
                    self.tr("Lost your password?")
                ),
            )]);
        }
        // `wp_password_needs_rehash()` and `wp_set_password()`. The sign-in cookie is made from the new hash, as
        // `wp_generate_auth_cookie()` reads the user again. Without write access the stored hash stays.
        if let (true, Some(writer)) = (needs_rehash(&user.user_pass), self.writer) {
            let hash = hash_password(password);
            writer
                .update_rows(
                    "users",
                    "ID",
                    user.id,
                    &[
                        ("user_pass", Val::Str(hash.clone())),
                        ("user_activation_key", Val::Str(String::new())),
                    ],
                )
                .await
                .or_log();
            user.user_pass = hash;
        }
        Ok(user)
    }

    /// `wp_validate_auth_cookie()` for the sign-in cookie, as `wp_authenticate_cookie()` uses it.
    async fn user_of_auth_cookie(&self, request: &LoginRequest) -> Option<AuthUser> {
        let (scheme, name) = if self.secure_cookie_default() {
            (
                Scheme::SecureAuth,
                self.auth.cookie_name(Scheme::SecureAuth),
            )
        } else {
            (Scheme::Auth, self.auth.cookie_name(Scheme::Auth))
        };
        let cookie = request.cookie(&name)?;
        let session = self
            .auth
            .validate_cookie(self.db, cookie, scheme, self.now, request.post)
            .await
            .ok()
            .flatten()?;
        Some(session.user)
    }

    // ------------------------------------------------------------------ the page

    fn login_title(&self, title: &str) -> String {
        let site = &self.site.settings.blogname;
        rustpress_core::i18n::sprintf(
            &self.tr("%1$s &lsaquo; %2$s &#8212; WordPress"),
            &[title, site],
        )
    }

    fn robots(&self) -> String {
        let mut directives: Vec<&str> = Vec::new();
        if self
            .site
            .options
            .get("blog_public")
            .is_some_and(|v| v != "0")
        {
            directives.push("max-image-preview:large");
        } else {
            directives.push("noindex");
            directives.push("nofollow");
        }
        for extra in ["noindex", "noarchive"] {
            if !directives.contains(&extra) {
                directives.push(extra);
            }
        }
        format!(
            "<meta name='robots' content='{}' />\n",
            directives.join(", ")
        )
    }

    /// `login_header()`: `head_scripts` are enqueued before the head is printed, `interim` is the login of the
    /// session-expired dialog.
    pub(crate) fn header_with(
        &self,
        action: &str,
        title: &str,
        message: &str,
        errors: &[LoginError],
        head_scripts: &[&str],
        interim: bool,
    ) -> String {
        let rtl = self.site.is_rtl();
        let mut styles = default_styles(&self.loader);
        styles.enqueue("login");
        let admin_styles = styles.print_admin_styles(false);
        let language = self.site.language_tag();
        let mut lang_attrs = format!("lang=\"{}\"", esc_attr(&language));
        if rtl {
            lang_attrs = format!("dir=\"rtl\" {lang_attrs}");
        }
        let mut classes = vec![
            format!("login-action-{action}"),
            "wp-core-ui".to_owned(),
            "admin-color-modern".to_owned(),
        ];
        if rtl {
            classes.push("rtl".to_owned());
        }
        if interim {
            classes.push("interim-login".to_owned());
        }
        classes.push(format!(
            "locale-{}",
            rustpress_core::formatting::sanitize_html_class(
                &self.site.locale().replace('_', "-").to_lowercase()
            )
        ));
        let logo_text = self.tr("Powered by WordPress");
        let logo_url = self.tr("https://wordpress.org/");

        let mut out = String::new();
        out.push_str(&format!("<!DOCTYPE html>\n\t<html {lang_attrs}>\n\t<head>\n\t<meta http-equiv=\"Content-Type\" content=\"text/html; charset=UTF-8\" />\n\t<title>{}</title>\n\t", self.login_title(title)));
        // Signing out removes what the editor kept in the browser.
        if errors.first().is_some_and(|e| e.code == "loggedout") {
            out.push_str(&inline_script_tag("if(\"sessionStorage\" in window){try{for(var key in sessionStorage){if(key.indexOf(\"wp-autosave-\")!=-1){sessionStorage.removeItem(key)}}}catch(e){}};", &[]));
        }
        out.push_str(&self.robots());
        // `wp_resource_hints()` on `login_head` at priority 8.
        out.push_str(&rustpress_core::native::resource_hints(
            self.site,
            &rustpress_core::native::Assets::default(),
        ));
        if !head_scripts.is_empty() {
            let mut scripts = default_scripts(&self.loader);
            self.user_settings(&mut scripts);
            for handle in head_scripts {
                scripts.enqueue(handle);
            }
            out.push_str(&scripts.print_head_scripts(false));
        }
        out.push_str(&admin_styles);
        // The RustPress logo above the form (`rustpress_core::brand`).
        if rustpress_core::brand::active() {
            out.push_str(&rustpress_core::brand::login_style());
        }
        // `login_head` of the plugins at priority 10, before `wp_strict_cross_origin_referrer()` (also 10, hooked later).
        out.push_str(&self.site.plugins.login_head(self.site));
        out.push_str("\t<meta name='referrer' content='strict-origin-when-cross-origin' />\n\t");
        out.push_str(
            "\t<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />\n\t",
        );
        if interim {
            out.push_str("\t\t<style>html{background-color: transparent;}</style>\n\t\t");
        }
        out.push_str("\t</head>\n");
        out.push_str(&format!(
            "\t<body class=\"login no-js {}\">\n\t",
            esc_attr(&classes.join(" "))
        ));
        out.push_str(&inline_script_tag(
            "document.body.className = document.body.className.replace('no-js','js');",
            &[],
        ));
        out.push('\n');
        if action != "confirm_admin_email" && !title.is_empty() {
            out.push_str(&format!(
                "\t\t\t\t<h1 class=\"screen-reader-text\">{title}</h1>\n"
            ));
        }
        out.push_str(&format!("\t\t\t<div id=\"login\">\n\t\t<h1 role=\"presentation\" class=\"wp-login-logo\"><a href=\"{}\">{logo_text}</a></h1>\n\t", esc_url(&logo_url)));
        if !message.is_empty() {
            out.push_str(&format!("{message}\n"));
        }
        out.push_str(&self.notices(errors));
        out
    }

    /// The error and message notices of `login_header()`.
    fn notices(&self, errors: &[LoginError]) -> String {
        let mut out = String::new();
        let list: Vec<&LoginError> = errors
            .iter()
            .filter(|e| !e.is_message && !(e.code.is_empty() && e.message.is_empty()))
            .collect();
        let messages: String = errors
            .iter()
            .filter(|e| e.is_message)
            .map(|e| format!("<p>{}</p>", e.message))
            .collect();
        if !list.is_empty() {
            let inner = if list.len() > 1 {
                format!(
                    "<ul class=\"login-error-list\">{}</ul>",
                    list.iter()
                        .map(|e| format!("<li>{}</li>", e.message))
                        .collect::<String>()
                )
            } else {
                format!("<p>{}</p>", list[0].message)
            };
            out.push_str(&format!(
                "<div class=\"notice notice-error\" id=\"login_error\">{inner}</div>"
            ));
        }
        if !messages.is_empty() {
            out.push_str(&format!(
                "<div class=\"notice notice-info message\" id=\"login-message\">{messages}</div>"
            ));
        }
        out
    }

    /// `login_footer()` without the focus script and the footer scripts.
    pub(crate) fn footer_for(&self, request: &LoginRequest, interim: bool) -> String {
        let mut out = String::new();
        if !interim {
            let blogname = &self.site.settings.blogname;
            let link = format!(
                "<a href=\"{}\">{}</a>",
                esc_url(&self.site.home_url("/")),
                rustpress_core::i18n::sprintf(
                    &self.site.trx("&larr; Go to %s", "site"),
                    &[blogname]
                )
            );
            out.push_str(&format!(
                "\t\t<p id=\"backtoblog\">\n\t\t\t{link}\t\t</p>\n\t\t"
            ));
            if let Some((title, url)) = &self.privacy_policy {
                out.push_str(&format!("<div class=\"privacy-policy-page-link\"><a class=\"privacy-policy-link\" href=\"{}\" rel=\"privacy-policy\">{}</a></div>", esc_url(url), esc_html(title)));
            }
        }
        out.push_str("\t</div>");
        out.push_str("\n\t");
        if !interim && !self.languages.is_empty() {
            out.push_str(&self.language_switcher(request));
        }
        out.push_str("\n\t");
        out
    }

    /// The script that moves the focus into the form (`login_footer( $input_id )`).
    pub(crate) fn focus_script(&self, input_id: &str) -> String {
        inline_script_tag(
            &format!(
                "\t\ttry{{document.getElementById('{input_id}').focus();}}catch(e){{}}\n\t\tif(typeof wpOnload==='function')wpOnload();\n\t\t"
            ),
            &[],
        )
    }

    fn language_switcher(&self, request: &LoginRequest) -> String {
        let current = self.site.locale();
        // WordPress compares the empty string with the selected locale here, so this entry is never selected.
        let mut options = String::from(
            "<option value=\"en_US\" lang=\"en\" data-installed=\"1\">English (United States)</option>\n",
        );
        for language in &self.languages {
            options.push_str(&format!(
                "<option value=\"{}\" lang=\"{}\"{} data-installed=\"1\">{}</option>\n",
                esc_attr(&language.locale),
                esc_attr(&language.lang),
                if language.locale == current {
                    " selected='selected'"
                } else {
                    ""
                },
                esc_html(&language.native_name)
            ));
        }
        let options = options.trim_end_matches('\n');
        // The fields the form keeps from the address: where to go and which action. WordPress 7.2 dropped the
        // `interim-login` field, since the switcher never shows in the dialog.
        let mut hidden = String::new();
        for (condition, field) in [
            (
                request.get("redirect_to").is_some_and(|v| !v.is_empty()),
                format!(
                    "<input type=\"hidden\" name=\"redirect_to\" value=\"{}\" />",
                    rustpress_core::formatting::esc_url_raw(
                        request.get("redirect_to").unwrap_or_default()
                    )
                ),
            ),
            (
                request.get("action").is_some_and(|v| !v.is_empty()),
                format!(
                    "<input type=\"hidden\" name=\"action\" value=\"{}\" />",
                    esc_attr(request.get("action").unwrap_or_default())
                ),
            ),
        ] {
            hidden.push_str("\n\t\t\t\t\t");
            if condition {
                hidden.push_str(&format!("\t\t\t\t\t\t{field}\n\t\t\t\t\t"));
            }
        }
        format!(
            "\t\t\t<div class=\"language-switcher\">\n\t\t\t\t<form id=\"language-switcher\" method=\"get\">\n\n\t\t\t\t\t<label for=\"language-switcher-locales\">\n\t\t\t\t\t\t{}<span class=\"dashicons dashicons-translation\" aria-hidden=\"true\"></span>\n\t\t\t\t\t</label>\n\n\t\t\t\t\t<select name=\"wp_lang\" id=\"language-switcher-locales\">{options}</select>{hidden}\n\t\t\t\t\t\t<input type=\"submit\" class=\"button\" value=\"{}\">\n\n\t\t\t\t\t</form>\n\t\t\t\t</div>\n\t\t\t",
            self.tr("Language"),
            esc_attr(&self.tr("Change"))
        )
    }

    /// The scripts the page prints at the end (`wp_print_footer_scripts()`) and the prefetching after them.
    fn footer_scripts(&self, request: &LoginRequest, enqueue: &[&str]) -> String {
        self.footer_scripts_after(request, &[], enqueue)
    }

    /// The scripts of the head and the footer come from one queue: what the head printed is not printed again.
    /// `wp_prefetch_admin_assets()` follows on `login_footer` at priority 21.
    pub(crate) fn footer_scripts_after(
        &self,
        request: &LoginRequest,
        head: &[&str],
        enqueue: &[&str],
    ) -> String {
        let mut scripts = default_scripts(&self.loader);
        self.user_settings(&mut scripts);
        for handle in head {
            scripts.enqueue(handle);
        }
        if !head.is_empty() {
            let _ = scripts.print_head_scripts(false);
        }
        for handle in enqueue {
            scripts.enqueue(handle);
        }
        let mut out = scripts.print_footer_scripts(false);
        out.push_str(&self.prefetch_admin_assets(request, &scripts));
        out
    }

    /// `wp_prefetch_admin_assets()` on the login screen: when the login lands in the admin of this host and
    /// scheme, the stylesheets and head scripts of every admin screen (and those of the block editor when it
    /// lands there) that this page does not load, as prefetch links, and the fallback script.
    fn prefetch_admin_assets(&self, request: &LoginRequest, scripts: &crate::Scripts) -> String {
        let admin_url = self.admin_url();
        let next_screen = match request.request("redirect_to").filter(|v| !v.is_empty()) {
            Some(to) => validate_redirect(self.site, to, &admin_url),
            None => admin_url.clone(),
        };
        let admin = parse_url(&admin_url);
        let next = parse_url(&next_screen);
        let mut next_path = next.path.to_owned();
        if !next_path.ends_with('/') {
            next_path.push('/');
        }
        if admin.path.is_empty() || !next_path.starts_with(admin.path) {
            return String::new();
        }
        if let Some(host) = next.host {
            let default_port = |scheme: &str| match scheme {
                "http" => Some(80),
                "https" => Some(443),
                _ => None,
            };
            let admin_scheme = admin.scheme.unwrap_or_default().to_ascii_lowercase();
            let next_scheme = next.scheme.unwrap_or_default().to_ascii_lowercase();
            if !host.eq_ignore_ascii_case(admin.host.unwrap_or_default())
                || next_scheme != admin_scheme
                || next.port.or(default_port(&next_scheme))
                    != admin.port.or(default_port(&admin_scheme))
            {
                return String::new();
            }
        }
        let file = next.path.rsplit('/').next().unwrap_or_default();
        // `wp_parse_str()`.
        let decode = |s: &str| {
            String::from_utf8_lossy(&rustpress_core::rewrite::urldecode(s.as_bytes())).into_owned()
        };
        let query: Vec<(String, String)> = next
            .query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                (decode(k), decode(v))
            })
            .collect();
        let query_arg = |name: &str| {
            query
                .iter()
                .rev()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        let mut block_editor =
            file == "post-new.php" || (file == "post.php" && query_arg("action") == Some("edit"));
        if block_editor {
            let post_type = query_arg("post_type").unwrap_or("post");
            let supported = match post_type {
                "post" | "page" => true,
                other => self
                    .site
                    .types
                    .post_type(other)
                    .is_some_and(|t| t.show_in_rest && t.supports("editor")),
            };
            block_editor = supported
                && self
                    .site
                    .plugins
                    .use_block_editor_for_post_type(self.site, post_type, true);
        }
        let mut style_roots = vec![
            "wp-admin",
            "buttons",
            "admin-bar",
            "wp-auth-check",
            "wp-commands",
        ];
        if block_editor {
            style_roots.extend([
                "wp-edit-post",
                "wp-block-directory",
                "wp-format-library",
                "editor-buttons",
                "media-views",
                "imgareaselect",
            ]);
        }
        // The login screen is no admin screen: `wp_should_load_separate_core_block_assets()` is true there (for a block
        // theme, and for a classic one through `wp_load_classic_theme_block_styles_on_demand()`), so
        // `wp-block-library` stands for `common.css`.
        let mut loader = self.loader.clone();
        loader.separate_block_assets = true;
        let mut styles = default_styles(&loader);
        styles.enqueue("login");
        let _ = styles.print_admin_styles(false);
        let mut resources: Vec<(String, &str)> = Vec::new();
        for href in scripts.prefetch_srcs(&["jquery", "utils"]) {
            resources.push((href, "script"));
        }
        for href in styles.prefetch_hrefs(&style_roots) {
            resources.push((href, "style"));
        }
        let mut seen: Vec<String> = Vec::new();
        let mut out = String::new();
        for (href, kind) in resources {
            let href = esc_url(&href);
            if href.is_empty() || seen.contains(&href) {
                continue;
            }
            out.push_str(&format!(
                "<link rel='prefetch' href='{href}' as='{kind}' />\n"
            ));
            seen.push(href);
        }
        if !out.is_empty() {
            out.push_str(crate::chrome::PREFETCH_SCRIPT);
        }
        out
    }

    /// The data `wp_default_scripts()` gives `utils`: where the cookies of the settings go.
    fn user_settings(&self, scripts: &mut crate::Scripts) {
        scripts.relocalize("utils", "userSettings", &serde_json::json!({"url": self.paths().site, "uid": 0, "time": self.now, "secure": if self.https { "1" } else { "" }}));
    }

    /// The form of the default action.
    #[allow(clippy::too_many_arguments)]
    fn form(
        &self,
        errors: &[LoginError],
        user_login: &str,
        remember: bool,
        redirect_to: &str,
        interim: bool,
    ) -> String {
        let has_errors = errors
            .iter()
            .any(|e| !e.code.is_empty() || !e.message.is_empty());
        let describe = if has_errors {
            if errors.first().is_some_and(|e| e.is_message) {
                " aria-describedby=\"login-message\""
            } else {
                " aria-describedby=\"login_error\""
            }
        } else {
            ""
        };
        let help = self.tr("Selecting \"Remember Me\" increases the length of time until you&#8217;re asked to log in again on this device. To keep your account secure, use this option only on your personal devices.");
        let toggletip = toggletip(
            &help,
            "rememberme-help-toggletip",
            &self.tr("Help"),
            &self.tr("Close"),
        );
        let register = if self
            .site
            .options
            .get("users_can_register")
            .is_some_and(|v| v != "0" && !v.is_empty())
        {
            format!(
                "<a class=\"wp-login-register\" href=\"{}\">{}</a>{}",
                esc_url(&self.site.site_url("wp-login.php?action=register")),
                self.tr("Register"),
                esc_html(" | ")
            )
        } else {
            String::new()
        };
        let mut html = format!(
            "\n\t\t<form name=\"loginform\" id=\"loginform\" action=\"{action}\" method=\"post\">\n\t\t\t<p>\n\t\t\t\t<label for=\"user_login\">{label_login}</label>\n\t\t\t\t<input type=\"text\" name=\"log\" id=\"user_login\"{describe} class=\"input ltr\" value=\"{login}\" size=\"20\" autocapitalize=\"off\" autocomplete=\"username\" required=\"required\" />\n\t\t\t</p>\n\n\t\t\t<div class=\"user-pass-wrap\">\n\t\t\t\t<label for=\"user_pass\">{label_pass}</label>\n\t\t\t\t<div class=\"wp-pwd\">\n\t\t\t\t\t<input type=\"password\" name=\"pwd\" id=\"user_pass\"{describe} class=\"input password-input ltr\" value=\"\" size=\"20\" autocomplete=\"current-password\" spellcheck=\"false\" required=\"required\" />\n\t\t\t\t\t<button type=\"button\" class=\"button button-secondary wp-hide-pw hide-if-no-js\" data-toggle=\"0\" aria-label=\"{show}\">\n\t\t\t\t\t\t<span class=\"dashicons dashicons-visibility\" aria-hidden=\"true\"></span>\n\t\t\t\t\t</button>\n\t\t\t\t</div>\n\t\t\t</div>\n\t\t\t\t\t\t\t\t\t<p class=\"forgetmenot\">\n\t\t\t\t<input name=\"rememberme\" type=\"checkbox\" id=\"rememberme\" value=\"forever\" {checked} />\n\t\t\t\t<label for=\"rememberme\">{remember_label}</label>\n\t\t\t\t{toggletip}\t\t\t</p>\n\t\t\t<p class=\"submit\">\n\t\t\t\t<input type=\"submit\" name=\"wp-submit\" id=\"wp-submit\" class=\"button button-primary button-large\" value=\"{submit}\" />\n\t\t\t\t\t\t\t\t\t<input type=\"hidden\" name=\"redirect_to\" value=\"{redirect}\" />\n\t\t\t\t\t\t\t\t\t<input type=\"hidden\" name=\"testcookie\" value=\"1\" />\n\t\t\t</p>\n\t\t</form>\n\n\t\t\t\t\t<p id=\"nav\">\n\t\t\t\t{register}<a class=\"wp-login-lost-password\" href=\"{lost}\">{lost_label}</a>\t\t\t</p>\n",
            action = esc_url(&self.login_url()),
            label_login = self.tr("Username or Email Address"),
            label_pass = self.tr("Password"),
            show = esc_attr(&self.tr("Show password")),
            checked = if remember { "checked='checked'" } else { "" },
            remember_label = esc_html(&self.tr("Remember Me")),
            submit = esc_attr(&self.tr("Log In")),
            login = esc_attr(user_login),
            redirect = esc_attr(redirect_to),
            lost = esc_url(&self.lostpassword_url()),
            lost_label = self.tr("Lost your password?"),
        );
        if interim {
            // The dialog of an expired session has no link to the lost password and goes back to the page it is on.
            html = html.replace(
                &format!(
                    "<input type=\"hidden\" name=\"redirect_to\" value=\"{}\" />",
                    esc_attr(redirect_to)
                ),
                "<input type=\"hidden\" name=\"interim-login\" value=\"1\" />",
            );
            if let Some(end) = html.find("</form>\n") {
                html.truncate(end + "</form>\n".len());
                html.push_str("\n\t\t");
            }
        }
        html
    }

    /// The default action: the form, with the outcome of a sign-in attempt.
    async fn login_action(&self, request: &LoginRequest) -> LoginResponse {
        let mut response = LoginResponse {
            status: 200,
            headers: page_headers(),
            cookies: self.test_cookies(),
            body: String::new(),
            bytes: Vec::new(),
        };
        response.headers.extend(frame_headers());

        let redirect_to_requested = request.request("redirect_to").map(str::to_owned);
        let redirect_to = redirect_to_requested
            .clone()
            .unwrap_or_else(|| self.admin_url());
        let reauth = request.request("reauth").is_some_and(|v| !v.is_empty());
        let interim = request.request("interim-login").is_some();

        let login = request
            .post_field("log")
            .filter(|l| !l.is_empty())
            .unwrap_or_default();
        let password = request
            .post_field("pwd")
            .filter(|p| !p.is_empty())
            .unwrap_or_default();
        let remember = request
            .post_field("rememberme")
            .is_some_and(|v| !v.is_empty());

        let mut outcome = self.authenticate(login, password).await;
        // `wp_authenticate_cookie()`: no credentials, but a valid sign-in cookie.
        if outcome.is_err()
            && login.is_empty()
            && password.is_empty()
            && !reauth
            && let Some(user) = self.user_of_auth_cookie(request).await
        {
            outcome = Ok(user);
        }
        let credentials_given = !login.is_empty() || !password.is_empty();
        let mut signed_in: Option<AuthUser> = None;
        let mut errors: Vec<LoginError> = Vec::new();
        match outcome {
            Ok(user) => {
                // `wp_signon()`: a successful sign-in clears `user_activation_key`.
                if let Some(writer) = self.writer
                    && !self
                        .db
                        .user_activation_key(user.id)
                        .await
                        .unwrap_or_default()
                        .is_empty()
                {
                    writer
                        .update_rows(
                            "users",
                            "ID",
                            user.id,
                            &[("user_activation_key", Val::Str(String::new()))],
                        )
                        .await
                        .or_log();
                }
                if credentials_given {
                    // Sign in: a session and the cookies.
                    let Some(writer) = self.writer else {
                        errors.push(error("writes_disabled", self.tr("<strong>Error:</strong> Signing in is not possible: this site was started without write access.")));
                        return self.login_page(
                            request,
                            response,
                            errors,
                            login,
                            remember,
                            &redirect_to,
                            false,
                        );
                    };
                    let expiration = Auth::login_expiration(remember, self.now);
                    match session::create_session(
                        self.db,
                        writer,
                        user.id,
                        expiration,
                        request.remote_addr.as_deref(),
                        request.user_agent.as_deref(),
                        self.now,
                    )
                    .await
                    {
                        Ok(token) => {
                            let secure = self.secure_cookie_default();
                            let home_https = self.site.settings.home.starts_with("https");
                            response.cookies.extend(self.auth.login_cookies(
                                &user,
                                remember,
                                secure,
                                home_https,
                                &token,
                                self.now,
                                expiration,
                                &self.paths(),
                            ));
                            signed_in = Some(user);
                        }
                        Err(e) => {
                            tracing_error(&e);
                            errors.push(error(
                                "session",
                                self.tr("<strong>Error:</strong> Could not start a session."),
                            ));
                        }
                    }
                } else {
                    signed_in = Some(user);
                }
            }
            Err(e) => errors = e,
        }

        // Cookies must work: the sign-in cookie, or at least the test cookie.
        if signed_in.is_none() || (signed_in.is_some() && !credentials_given) {
            // The logged-in cookie of this request counts as set after a sign-in.
        }
        let logged_in_cookie_present = request
            .cookie(&self.auth.cookie_name(Scheme::LoggedIn))
            .is_some_and(|c| !c.is_empty())
            || (signed_in.is_some() && credentials_given);
        if !logged_in_cookie_present
            && request.post_field("testcookie").is_some()
            && request
                .cookie("wordpress_test_cookie")
                .is_none_or(str::is_empty)
        {
            signed_in = None;
            errors = vec![error(
                "test_cookie",
                rustpress_core::i18n::sprintf(
                    &self.tr("<strong>Error:</strong> Cookies are blocked or not supported by your browser. You must <a href=\"%s\">enable cookies</a> to use WordPress."),
                    &[&self.tr("https://developer.wordpress.org/advanced-administration/wordpress/cookies/#enable-cookies-in-your-browser")],
                ),
            )];
        }

        if let Some(user) = &signed_in
            && !reauth
        {
            if interim {
                // The dialog of an expired session closes itself.
                let mut page = self
                    .header_with(
                        "login",
                        "",
                        "<p class=\"message\">You have logged in successfully.</p>",
                        &[],
                        &[],
                        true,
                    )
                    .replace(
                        "<p class=\"message\">You have logged in successfully.</p>",
                        &format!(
                            "<p class=\"message\">{}</p>",
                            self.tr("You have logged in successfully.")
                        ),
                    );
                page = page.replace("<body class=\"login no-js login-action-login wp-core-ui admin-color-modern interim-login locale", "<body class=\"login no-js login-action-login wp-core-ui admin-color-modern interim-login interim-login-success locale");
                page.push_str("\t\t\t\t</div>\n\t\t\t\t");
                page.push_str(&self.footer_scripts(request, &[]));
                page.push_str("\t\t\t\t</body></html>\n\t\t\t\t");
                response.body = page;
                return response;
            }
            // Where to go: `wp_redirect()` for the admin, `wp_safe_redirect()` for anything else.
            let mut redirect_to = redirect_to.clone();
            // Every half year the administration e-mail address has to be confirmed.
            if let Ok(current) = CurrentUser::load(self.db, self.roles, user).await
                && current.can("manage_options")
            {
                let lifespan = self
                    .site
                    .options
                    .string("admin_email_lifespan", "0")
                    .parse::<i64>()
                    .unwrap_or(0);
                if self.now > lifespan {
                    let locale = self
                        .db
                        .user_meta(user.id, "locale")
                        .await
                        .ok()
                        .flatten()
                        .filter(|l| !l.is_empty())
                        .unwrap_or_else(|| self.site.locale());
                    redirect_to = format!(
                        "{}&action=confirm_admin_email&wp_lang={locale}",
                        self.login_url_for(&redirect_to)
                    );
                }
            }
            let mut target = redirect_to.clone();
            let admin_url = self.admin_url();
            if target.is_empty() || target == "wp-admin/" || target == admin_url {
                let current = CurrentUser::load(self.db, self.roles, user).await.ok();
                if let Some(current) = &current
                    && !current.can("edit_posts")
                {
                    target = if current.can("read") {
                        self.site.site_url("wp-admin/profile.php")
                    } else {
                        self.site.home_url("/")
                    };
                }
                response.status = 302;
                response
                    .headers
                    .push(("X-Redirect-By".into(), "WordPress".into()));
                response
                    .headers
                    .push(("Location".into(), sanitize_redirect(&target)));
                return response;
            }
            let safe = validate_redirect(self.site, &target, &admin_url);
            response.status = 302;
            response
                .headers
                .push(("X-Redirect-By".into(), "WordPress".into()));
            response
                .headers
                .push(("Location".into(), sanitize_redirect(&safe)));
            return response;
        }
        if signed_in.is_some() && reauth {
            errors.clear();
        }
        // A forced sign-in starts from nothing.
        if reauth {
            response.cookies.extend(self.auth.clear_cookies(
                0,
                self.now,
                self.auth.cookie_hash(),
                &self.paths(),
            ));
        }
        // The cookie of a password reset is used up once the form is left.
        let rp_cookie = format!("wp-resetpass-{}", self.auth.cookie_hash());
        if request.cookie(&rp_cookie).is_some() {
            response.cookies.push(SetCookie {
                name: rp_cookie,
                value: " ".into(),
                expires: Some(self.now - 365 * 86_400),
                path: request
                    .request_uri
                    .split('?')
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                domain: None,
                secure: self.https,
                http_only: true,
            });
        }
        self.login_page(
            request,
            response,
            errors,
            login,
            remember,
            &redirect_to,
            reauth,
        )
    }

    /// Builds the form page with `errors`.
    #[allow(clippy::too_many_arguments)]
    fn login_page(
        &self,
        request: &LoginRequest,
        mut response: LoginResponse,
        mut errors: Vec<LoginError>,
        login: &str,
        remember: bool,
        redirect_to: &str,
        reauth: bool,
    ) -> LoginResponse {
        let interim = request.request("interim-login").is_some();
        if request.get("loggedout").is_some_and(|v| !v.is_empty()) || reauth {
            errors.retain(|e| e.is_message);
        }
        let only_empty = errors.len() == 2
            && errors[0].code == "empty_username"
            && errors[1].code == "empty_password";
        if !request.post && only_empty {
            errors.clear();
        }
        if interim {
            if errors.is_empty() {
                errors.push(LoginError {
                    code: "expired",
                    message: self.tr(
                        "Your session has expired. Please log in to continue where you left off.",
                    ),
                    is_message: true,
                });
            }
        } else if request.get("loggedout").is_some_and(|v| !v.is_empty()) {
            errors.push(LoginError {
                code: "loggedout",
                message: self.tr("You are now logged out."),
                is_message: true,
            });
        } else if request.get("registration") == Some("disabled") {
            errors.push(error(
                "registerdisabled",
                self.tr("<strong>Error:</strong> User registration is currently not allowed."),
            ));
        } else if redirect_to.contains("about.php?updated") {
            errors.push(LoginError { code: "updated", message: self.tr("<strong>You have successfully updated WordPress!</strong> Please log back in to see what&#8217;s new."), is_message: true });
        } else if let Some(authorize) = request
            .get("redirect_to")
            .filter(|r| r.contains("wp-admin/authorize-application.php"))
        {
            let app_name = authorize
                .split_once('?')
                .and_then(|(_, q)| q.split('&').find_map(|p| p.strip_prefix("app_name=")))
                .map(|v| {
                    String::from_utf8_lossy(&rustpress_core::rewrite::urldecode(
                        v.replace('+', " ").as_bytes(),
                    ))
                    .into_owned()
                })
                .filter(|v| !v.is_empty());
            let blogname = &self.site.settings.blogname;
            let message = match app_name {
                Some(name) => rustpress_core::i18n::sprintf(
                    &self.tr("Please log in to %1$s to authorize %2$s to connect to your account."),
                    &[blogname, &format!("<strong>{}</strong>", esc_html(&name))],
                ),
                None => rustpress_core::i18n::sprintf(
                    &self.tr("Please log in to %s to proceed with authorization."),
                    &[blogname],
                ),
            };
            errors.push(LoginError {
                code: "authorize_application",
                message,
                is_message: true,
            });
        }
        let user_login = if request.post_field("log").is_some()
            && errors
                .first()
                .is_some_and(|e| e.code == "incorrect_password" || e.code == "empty_password")
        {
            request.post_field("log").unwrap_or_default()
        } else {
            ""
        };
        let _ = login;
        let title = self.tr("Log In");
        let mut body = self.header_with("login", &title, "", &errors, &[], interim);
        body.push_str(&self.form(&errors, user_login, remember, redirect_to, interim));
        // The focus script.
        let mut script = String::from("function wp_attempt_focus() {setTimeout( function() {try {");
        if !user_login.is_empty() {
            script.push_str("d = document.getElementById( \"user_pass\" ); d.value = \"\";");
        } else {
            script.push_str("d = document.getElementById( \"user_login\" );");
            if errors.first().is_some_and(|e| e.code == "invalid_username") {
                script.push_str("d.value = \"\";");
            }
        }
        script.push_str("d.focus(); d.select();} catch( er ) {}}, 200);}\n");
        script.push_str("wp_attempt_focus();\n");
        script.push_str("if ( typeof wpOnload === 'function' ) { wpOnload() }");
        body.push_str(&format!(
            "{}{}",
            if interim { "" } else { "\t\t\t" },
            inline_script_tag(&script, &[])
        ));
        if interim {
            body.push_str(&inline_script_tag("\t\t\t( function() {\n\t\t\t\ttry {\n\t\t\t\t\tvar i, links = document.getElementsByTagName( 'a' );\n\t\t\t\t\tfor ( i in links ) {\n\t\t\t\t\t\tif ( links[i].href ) {\n\t\t\t\t\t\t\tlinks[i].target = '_blank';\n\t\t\t\t\t\t}\n\t\t\t\t\t}\n\t\t\t\t} catch( er ) {}\n\t\t\t}());\n\t\t\t", &[]));
            body.push_str("\t</div>\n\t\n\t");
        } else {
            body.push_str(&self.footer_for(request, false));
        }
        if errors.first().is_some_and(|e| {
            matches!(
                e.code,
                "empty_password"
                    | "empty_email"
                    | "invalid_email"
                    | "invalidcombo"
                    | "empty_username"
                    | "invalid_username"
                    | "incorrect_password"
            )
        }) {
            // `wp_shake_js()`
            body.push_str(&inline_script_tag(
                "document.querySelector('form').classList.add('shake');",
                &[],
            ));
        }
        body.push_str(&self.footer_scripts(request, &["user-profile", "wp-tooltip"]));
        body.push_str("\t</body>\n\t</html>\n\t");
        response.body = body;
        response
    }

    // ------------------------------------------------------------------ other actions

    /// `wp-login.php?action=logout`.
    async fn logout_action(&self, request: &LoginRequest) -> LoginResponse {
        let mut response = LoginResponse {
            status: 200,
            headers: page_headers(),
            cookies: self.test_cookies(),
            body: String::new(),
            bytes: Vec::new(),
        };
        response.headers.extend(frame_headers());
        // The session of the logged-in cookie, and the nonce of the sign-out link.
        let cookie_name = self.auth.cookie_name(Scheme::LoggedIn);
        let session = match request.cookie(&cookie_name) {
            Some(cookie) => self
                .auth
                .validate_cookie(self.db, cookie, Scheme::LoggedIn, self.now, request.post)
                .await
                .ok()
                .flatten(),
            None => None,
        };
        let (user_id, token) = session
            .as_ref()
            .map(|s| (s.user.id, s.token.clone()))
            .unwrap_or((0, String::new()));
        let nonce = request.request("_wpnonce").unwrap_or_default();
        if self
            .auth
            .verify_nonce(nonce, "log-out", user_id, &token, self.now)
            .is_none()
        {
            // `wp_nonce_ays( 'log-out' )`
            let blogname = &self.site.settings.blogname;
            let title = rustpress_core::i18n::sprintf(
                &self.tr("You are attempting to log out of %s"),
                &[blogname],
            );
            let mut url = self.site.site_url("wp-login.php?action=logout");
            if let Some(redirect) = request.request("redirect_to").filter(|r| !r.is_empty()) {
                url = format!(
                    "{url}&redirect_to={}",
                    rustpress_core::canonical::php_urlencode(redirect)
                );
            }
            let link = esc_html(&format!(
                "{url}&_wpnonce={}",
                self.auth
                    .create_nonce("log-out", user_id, &token, self.now)
                    .unwrap_or_default()
            ));
            let html = format!(
                "{title}</p><p>{}",
                rustpress_core::i18n::sprintf(
                    &self.tr("Do you really want to <a href=\"%s\">log out</a>?"),
                    &[&link]
                )
            );
            response.status = 403;
            response.body = crate::die::page(self.site, &title, &html);
            return response;
        }
        // `wp_logout()`: end the session, clear the cookies.
        if let (Some(session), Some(writer)) = (&session, self.writer) {
            session::destroy_session(self.db, writer, session.user.id, &session.token, self.now)
                .await
                .or_log();
        }
        response.cookies.extend(self.auth.clear_cookies(
            user_id,
            self.now,
            self.auth.cookie_hash(),
            &self.paths(),
        ));
        let target = match request.request("redirect_to").filter(|r| !r.is_empty()) {
            Some(redirect) => redirect.to_owned(),
            None => format!(
                "{}?loggedout=true&wp_lang={}",
                self.login_url(),
                self.site.locale()
            ),
        };
        let safe = validate_redirect(self.site, &target, &self.admin_url());
        response.status = 302;
        response
            .headers
            .push(("X-Redirect-By".into(), "WordPress".into()));
        response
            .headers
            .push(("Location".into(), sanitize_redirect(&safe)));
        response
    }
}

/// `wp_get_toggletip()` for the default button; WordPress 7.2 adds the hint bubble with the label.
fn toggletip(content: &str, id: &str, label: &str, close: &str) -> String {
    let text = esc_html(content);
    let hint = esc_html(label);
    format!(
        "<span class=\"wp-tooltip wp-is-toggletip\">\n\t\t\t\t<button aria-haspopup=\"dialog\" aria-label=\"{label}\" class=\"wp-tooltip__toggle\" popovertarget=\"{id}\" type=\"button\"><span aria-hidden=\"true\" class=\"dashicons dashicons-editor-help\"></span></button>\n\t\t\t\t<span popover=\"hint\" id=\"{id}-hint\" class=\"wp-tooltip__bubble wp-tooltip__hint\" aria-hidden=\"true\"><span class=\"wp-tooltip__text\">{hint}</span></span><span popover=\"auto\" id=\"{id}\" class=\"wp-tooltip__bubble\" role=\"dialog\" aria-label=\"{label}\" tabindex=\"-1\" autofocus><span id=\"{id}-text\" class=\"wp-tooltip__text\">{text}</span><button type=\"button\" class=\"wp-tooltip__close\" popovertarget=\"{id}\" popovertargetaction=\"hide\" aria-label=\"{close}\"><span class=\"dashicons dashicons-no-alt\" aria-hidden=\"true\"></span></button></span></span>"
    )
}

fn tracing_error(error: &rustpress_db::Error) {
    eprintln!("login: {error}");
}

/// Handles a request to `wp-login.php`.
pub async fn handle(env: &LoginEnv<'_>, request: &LoginRequest) -> LoginResponse {
    // `$_REQUEST['action']`, unless a key or a notice of e-mail asks for its own page; unknown actions are the sign-in.
    let mut action = request.request("action").unwrap_or("login");
    if request.get("key").is_some() {
        action = "resetpass";
    }
    if request.get("checkemail").is_some() {
        action = "checkemail";
    }
    const KNOWN: [&str; 11] = [
        "confirm_admin_email",
        "postpass",
        "logout",
        "lostpassword",
        "retrievepassword",
        "resetpass",
        "rp",
        "register",
        "checkemail",
        "confirmaction",
        "login",
    ];
    if !KNOWN.contains(&action) {
        action = "login";
    }
    match action {
        "confirm_admin_email" => env.confirm_admin_email_action(request).await,
        "postpass" => env.postpass_action(request).await,
        "logout" => env.logout_action(request).await,
        "lostpassword" | "retrievepassword" => env.lostpassword_action(request, action).await,
        "resetpass" | "rp" => env.resetpass_action(request, action).await,
        "register" => env.register_action(request).await,
        "checkemail" => env.checkemail_action(request),
        "confirmaction" => env.confirmaction_action(request).await,
        _ => env.login_action(request).await,
    }
}

#[allow(dead_code)]
fn unused(_: Ver, _: &[(&str, Attr)]) {}

/// The parts of an address that `wp_parse_url()` gives `wp_prefetch_admin_assets()`.
struct UrlParts<'a> {
    scheme: Option<&'a str>,
    host: Option<&'a str>,
    port: Option<u16>,
    path: &'a str,
    query: &'a str,
}

/// `wp_parse_url()` for an absolute, protocol-relative or relative address.
fn parse_url(url: &str) -> UrlParts<'_> {
    let url = url.split('#').next().unwrap_or_default();
    let (rest, query) = url.split_once('?').unwrap_or((url, ""));
    let (scheme, rest) = match rest.split_once("://") {
        Some((scheme, rest))
            if !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) =>
        {
            (Some(scheme), Some(rest))
        }
        _ => (None, rest.strip_prefix("//")),
    };
    let Some(rest) = rest else {
        return UrlParts {
            scheme,
            host: None,
            port: None,
            path: url.split('?').next().unwrap_or_default(),
            query,
        };
    };
    let (authority, path) = match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    let hostport = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = match hostport.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
            (host, port.parse().ok())
        }
        _ => (hostport, None),
    };
    UrlParts {
        scheme,
        host: Some(host),
        port,
        path,
        query,
    }
}

#[cfg(test)]
mod redirect_tests {
    use super::{sanitize_redirect, validate_redirect_for_host};

    #[test]
    fn validates_like_wordpress() {
        let check = |input: &str, expected: &str| {
            assert_eq!(
                validate_redirect_for_host("example.org", input, "/fallback"),
                expected,
                "input {input:?}"
            )
        };
        check("/wp-admin/", "/wp-admin/");
        check("http://example.org/x", "http://example.org/x");
        check("https://example.org/x?a=1", "https://example.org/x?a=1");
        check("//evil.example/", "/fallback");
        check("/\"/evil.example", "/fallback");
        check("/\\evil.example", "/evil.example");
        check("/%01/evil.example", "/%01/evil.example");
        check("/\u{1}/evil.example", "/fallback");
        check("http:evil.example", "/fallback");
        check("https://example.org@evil.example/", "/fallback");
        check("javascript:alert(1)", "/fallback");
        check("http://EXAMPLE.ORG/x", "/fallback");
        check("http://evil.example/", "/fallback");
        check("mailto:x@example.org", "/fallback");
        check("edit.php?x=1", "edit.php?x=1");
        check("http://example.org:8080/", "http://example.org:8080/");
    }

    #[test]
    fn sanitizes_like_wordpress() {
        assert_eq!(sanitize_redirect("/a b/ü\"'<>"), "/a%20b/%C3%BC");
        assert_eq!(sanitize_redirect("/x%0d%0ay"), "/xy");
        assert_eq!(sanitize_redirect("/x%0%0dAy"), "/xy");
    }
}
