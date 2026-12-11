//! `wp-admin/update-core.php`: what the update transients announce for WordPress, plugins, themes and translations.
//! Plugins, themes and translations are not fetched; re-installing WordPress puts the files of the release RustPress
//! follows into the site (`do_core_upgrade()`), whatever version the site had.

use rustpress_core::formatting::{esc_attr, esc_html, esc_url};
use rustpress_core::i18n::sprintf;
use rustpress_phpser::{Key, Value};

use super::directory;
use super::{AdminResponse, Ctx, die, render};
use crate::chrome::{Assets, Screen};

/// A property of an object or an entry of an array.
fn field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    let props = match value {
        Value::Object { props, .. } => props,
        Value::Array(items) => items,
        _ => return None,
    };
    props.iter().find_map(|(k, v)| match k {
        Key::Str(s) if s == name.as_bytes() => Some(v),
        _ => None,
    })
}

fn text(value: &Value, name: &str) -> String {
    field(value, name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

async fn transient(ctx: &Ctx<'_>, name: &str) -> Option<Value> {
    let site = ctx.site();
    let raw = site
        .options
        .fetch(&site.db, &format!("_site_transient_{name}"))
        .await
        .ok()
        .flatten()?;
    rustpress_phpser::unserialize(raw.as_bytes()).ok()
}

pub(super) fn wp_root(ctx: &Ctx<'_>) -> std::path::PathBuf {
    ctx.env
        .loader
        .includes
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default()
}

fn nonce_fields(ctx: &Ctx<'_>) -> String {
    nonce_fields_for(ctx, "upgrade-core")
}

/// `wp_nonce_field( $action )`.
fn nonce_fields_for(ctx: &Ctx<'_>, action: &str) -> String {
    format!(
        "<input type=\"hidden\" id=\"_wpnonce\" name=\"_wpnonce\" value=\"{}\" /><input type=\"hidden\" name=\"_wp_http_referer\" value=\"{}\" />",
        ctx.create_nonce(action),
        super::referer_field_value(&ctx.request.request_uri)
    )
}

/// `list_core_update()` for one offer.
fn list_core_update(ctx: &Ctx<'_>, update: &Value, version: &str) -> String {
    let tr = |s: &str| ctx.tr(s);
    let response = text(update, "response");
    let current = text(update, "current");
    let locale = text(update, "locale");
    let site_locale = ctx.site().locale();
    let version_string = if locale == "en_US" && site_locale == "en_US" {
        current.clone()
    } else {
        format!("{current}&ndash;{site_locale}")
    };
    let is_current = response.is_empty() || response == "latest";
    let (mut message, mut action, mut submit) = (
        String::new(),
        "update-core.php?action=do-core-upgrade",
        sprintf(&tr("Update to version %s"), &[&version_string]),
    );
    if response == "development" {
        message = tr("You can update to the latest nightly build manually:");
    } else if is_current {
        submit = sprintf(&tr("Re-install version %s"), &[&version_string]);
        action = "update-core.php?action=do-core-reinstall";
    } else {
        let version_url = format!(
            "https://wordpress.org/documentation/wordpress-version/version-{}/",
            rustpress_core::slug::sanitize_title(&current)
        );
        message = sprintf(
            &tr(
                "You can update from WordPress %1$s to <a href=\"%2$s\">WordPress %3$s</a> manually:",
            ),
            &[version, &esc_url(&version_url), &version_string],
        );
    }
    let mut out = format!(
        "<p>{message}</p><form method=\"post\" action=\"{}\" name=\"upgrade\" class=\"upgrade\">{}",
        esc_url(action),
        nonce_fields(ctx)
    );
    out.push_str(&format!("<p><input name=\"version\" value=\"{}\" type=\"hidden\" /><input name=\"locale\" value=\"{}\" type=\"hidden\" />", esc_attr(&current), esc_attr(&locale)));
    out.push_str(&format!(
        "<input type=\"submit\" name=\"upgrade\" id=\"upgrade\" class=\"button\" value=\"{}\"  />",
        esc_attr(&submit)
    ));
    if locale != "en_US" {
        let dismissed = matches!(field(update, "dismissed"), Some(Value::Bool(true)));
        let (name, label) = if dismissed {
            ("undismiss", tr("Bring back this update"))
        } else {
            ("dismiss", tr("Hide this update"))
        };
        out.push_str(&format!("<input type=\"submit\" name=\"{name}\" id=\"{name}\" class=\"button\" value=\"{}\"  />", esc_attr(&label)));
    }
    out.push_str("</p>");
    if locale != "en_US" {
        out.push_str(&format!("<p class=\"hint\">{}</p>", tr("This localized version contains both the translation and various other localization fixes.")));
    } else if site_locale != "en_US"
        && text(field(update, "packages").unwrap_or(update), "partial").is_empty()
        && text(update, "partial_version") == version
    {
        // Partial builds don't need language-specific warnings.
        out.push_str(&format!("<p class=\"hint\">{}</p>", sprintf(&tr("You are about to install WordPress %s <strong>in English (US)</strong>. There is a chance this update will break your translation. You may prefer to wait for the localized version to be released."), &[if response == "development" { "" } else { &current }])));
    }
    out.push_str("</form>");
    out
}

/// The version the first core offer upgrades to, when there is one.
pub(super) async fn core_upgrade_version(ctx: &Ctx<'_>) -> Option<String> {
    let core = transient(ctx, "update_core").await?;
    let Some(Value::Array(updates)) = field(&core, "updates") else {
        return None;
    };
    updates
        .iter()
        .map(|(_, u)| u)
        .find(|u| text(u, "response") == "upgrade")
        .map(|u| text(u, "current"))
}

/// The offer of [crate::install::fetch::VERSION] in the shape of the `update_core` transient.
fn own_offer(ctx: &Ctx<'_>, version: &str) -> Value {
    let field = |name: &str, value: &str| {
        (
            Key::Str(name.as_bytes().to_vec()),
            Value::Str(value.as_bytes().to_vec()),
        )
    };
    let target = crate::install::fetch::VERSION;
    let response = if version == target {
        "latest"
    } else {
        "upgrade"
    };
    Value::Object {
        class: b"stdClass".to_vec(),
        props: vec![
            field("response", response),
            field("current", target),
            field("locale", &ctx.site().locale()),
        ],
    }
}

/// `do_core_upgrade()`: downloads the release, checks it and copies the core files over the site's.
async fn do_core_upgrade(ctx: &Ctx<'_>) -> AdminResponse {
    let tr = |s: &str| ctx.tr(s);
    let locale = ctx
        .request
        .post_field("locale")
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| ctx.site().locale());
    let mut lines = vec![format!(
        "<p>{}</p>",
        sprintf(
            &tr("Downloading update from %s&#8230;"),
            &[&format!(
                "<span class=\"code pre\">{}</span>",
                esc_html(&crate::install::fetch::package_url(&locale))
            )]
        )
    )];
    let root = wp_root(ctx);
    let fetch_locale = locale.clone();
    let result = tokio::task::spawn_blocking(move || {
        crate::install::fetch::install(&root, &fetch_locale, crate::install::fetch::Mode::Replace)
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(_) => {
            for step in [
                "Unpacking the update&#8230;",
                "Verifying the unpacked files&#8230;",
                "Preparing to install the latest version&#8230;",
                "Copying the required files&#8230;",
            ] {
                lines.push(format!("<p>{}</p>", tr(step)));
            }
            let about = esc_url(&ctx.admin_url("about.php?updated"));
            lines.push(format!(
                "<h2>{}</h2>\n<script type=\"text/javascript\">\nwindow.location = '{}';\n</script>",
                sprintf(&tr("Welcome to WordPress %1$s. You will be redirected to the About WordPress screen. If not, click <a href=\"%2$s\">here</a>."), &[crate::install::fetch::VERSION, &about]),
                ctx.admin_url("about.php?updated")
            ));
        }
        Err(e) => {
            lines.push(format!("<p>{}</p>", esc_html(&e)));
            lines.push(format!(
                "<p><strong>{}</strong></p>",
                tr("Installation failed.")
            ));
        }
    }
    let content = format!(
        "\t<div class=\"wrap\">\n\t<h1>{}</h1>\n{}\n\t</div>\n",
        tr("Update WordPress"),
        lines.join("\n")
    );
    let screen = Screen {
        file: "update-core.php".into(),
        parent_file: "index.php".into(),
        submenu_file: Some("update-core.php".into()),
        title: tr("WordPress Updates"),
        ..Default::default()
    };
    render(ctx, &screen, &content, &Assets::default()).await
}

/// `core_upgrade_preamble()`.
async fn core_section(ctx: &Ctx<'_>, version: &str) -> String {
    let tr = |s: &str| ctx.tr(s);
    let core = transient(ctx, "update_core").await;
    let updates: Vec<&Value> = core
        .as_ref()
        .and_then(|c| field(c, "updates"))
        .map(|u| match u {
            Value::Array(items) => items.iter().map(|(_, v)| v).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default();
    let mut updates = updates;
    // The release RustPress follows is always on offer: as an update when the files are of another version.
    let own = own_offer(ctx, version);
    if !updates
        .iter()
        .any(|u| text(u, "current") == crate::install::fetch::VERSION)
    {
        updates.insert(0, &own);
    }
    let newer = updates.first().filter(|u| text(u, "response") == "upgrade");
    let mut out = String::new();
    if newer.is_some() {
        out.push_str(&format!(
            "<h2 class=\"response\">{}</h2>",
            tr("An updated version of WordPress is available.")
        ));
        let message = sprintf(
            &tr(
                "<strong>Important:</strong> Before updating, please <a href=\"%1$s\">back up your database and files</a>. For help with updates, visit the <a href=\"%2$s\">Updating WordPress</a> documentation page.",
            ),
            &[
                &tr("https://developer.wordpress.org/advanced-administration/security/backup/"),
                &tr("https://wordpress.org/documentation/article/updating-wordpress/"),
            ],
        );
        out.push_str(&format!(
            "<div class=\"notice notice-warning inline\"><p>{message}</p></div>\n"
        ));
    } else if version.contains("alpha") || version.contains("beta") || version.contains("RC") {
        out.push_str(&format!(
            "<h2 class=\"response\">{}</h2>",
            tr("You are using a development version of WordPress.")
        ));
    } else {
        out.push_str(&format!(
            "<h2 class=\"response\">{}</h2>",
            tr("You have the latest version of WordPress.")
        ));
    }
    out.push_str("<ul class=\"core-updates\">");
    for update in &updates {
        out.push_str("<li>");
        out.push_str(&list_core_update(ctx, update, version));
        out.push_str("</li>");
    }
    out.push_str("</ul>");
    if !updates.is_empty() && (updates.len() > 1 || text(updates[0], "response") != "latest") {
        out.push_str(&format!("<p>{}</p>", tr("While your site is being updated, it will be in maintenance mode. As soon as your updates are complete, this mode will be deactivated.")));
    } else if updates.is_empty() {
        let normalized = version.split('-').next().unwrap_or(version);
        out.push_str(&format!(
            "<p>{}</p>",
            sprintf(
                &tr("<a href=\"%1$s\">Learn more about WordPress %2$s</a>."),
                &[&esc_url(&ctx.admin_url("about.php")), normalized]
            )
        ));
    }
    out
}

/// `core_auto_updates_settings()`: the paragraph about automatic updates.
fn auto_update_status(ctx: &Ctx<'_>) -> String {
    let tr = |s: &str| ctx.tr(s);
    let site = ctx.site();
    let minor = site.options.string("auto_update_core_minor", "enabled") == "enabled";
    let major = site.options.string("auto_update_core_major", "unset") == "enabled";
    let action_url = ctx.admin_url("update-core.php?action=core-major-auto-updates-settings");
    let link = |value: &str, class: &str, label: String| {
        format!(
            "<br /><a href=\"{}\" class=\"core-auto-update-settings-link {class}\">{label}</a>",
            esc_url(&format!(
                "{action_url}&value={value}&_wpnonce={}",
                ctx.create_nonce("core-major-auto-updates-nonce")
            ))
            .replace("&#038;", "&amp;")
        )
    };
    let body = if major {
        format!(
            "{}{}",
            tr("This site is automatically kept up to date with each new version of WordPress."),
            link(
                "disable",
                "core-auto-update-settings-link-disable",
                tr("Switch to automatic updates for maintenance and security releases only.")
            )
        )
    } else if minor {
        format!(
            "{}{}",
            tr(
                "This site is automatically kept up to date with maintenance and security releases of WordPress only."
            ),
            link(
                "enable",
                "core-auto-update-settings-link-enable",
                tr("Enable automatic updates for all new versions of WordPress.")
            )
        )
    } else {
        tr("This site will not receive automatic updates for new versions of WordPress.")
    };
    format!("\t<p class=\"auto-update-status\">\n\t\t{body}\t</p>\n")
}

/// `list_plugin_updates()`.
async fn plugin_section(ctx: &Ctx<'_>, version: &str) -> String {
    let tr = |s: &str| ctx.tr(s);
    let root = wp_root(ctx);
    // The plugins of the plugin directory of RustPress get the update of their module's release instead of the one
    // of WordPress.org (`crate::updates::plugin_update_list`).
    let catalog = rustpress_core::native::catalog();
    let transient = transient(ctx, "update_plugins").await;
    let mut entries: Vec<(String, Option<&Value>, Option<crate::updates::PluginUpdate>)> =
        match transient.as_ref().and_then(|t| field(t, "response")) {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|(k, v)| {
                    if let Key::Str(name) = k {
                        Some((String::from_utf8_lossy(name).into_owned(), Some(v), None))
                    } else {
                        None
                    }
                })
                .filter(|(file, _, _)| !catalog.iter().any(|l| l.file == file))
                .collect(),
            _ => Vec::new(),
        };
    entries.extend(
        crate::updates::directory_updates(&root)
            .into_iter()
            .map(|(file, update)| (file, None, Some(update))),
    );
    if entries.is_empty() {
        return format!(
            "<h2>{}</h2><p>{}</p>",
            tr("Plugins"),
            tr("Your plugins are all up to date.")
        );
    }
    let installed: Vec<_> = crate::plugins::installed(&root)
        .iter()
        .map(|p| super::plugins::translated(ctx, &root, p))
        .collect();
    let current_version = version.split('-').next().unwrap_or(version).to_owned();
    let mut rows = String::new();
    let empty = Value::Array(Vec::new());
    for (file, stored, directory) in &entries {
        let update = stored.unwrap_or(&empty);
        let info = installed.iter().find(|p| &p.file == file);
        let name = info.map_or(file.clone(), |p| p.name.clone());
        let installed_version = info.map(|p| p.version.clone()).unwrap_or_default();
        let new_version = directory
            .as_ref()
            .map_or_else(|| text(update, "new_version"), |d| d.new_version.clone());
        let slug = directory
            .as_ref()
            .map_or_else(|| text(update, "slug"), |d| d.slug.clone());
        let icon = ["svg", "2x", "1x", "default"]
            .iter()
            .find_map(|k| {
                field(update, "icons")
                    .and_then(|i| field(i, k))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(|s| {
                        format!(
                            "<img src=\"{}\" alt=\"\" class=\"plugin-icon\" />",
                            esc_url(s)
                        )
                    })
            })
            .unwrap_or_else(|| {
                "<span class=\"dashicons dashicons-admin-plugins\"></span>".to_owned()
            });
        let tested = text(update, "tested");
        let compat = if directory.is_some() {
            directory::own(
                &ctx.site().i18n().locale,
                "<strong>Native module</strong> in RustPress",
            )
        } else if !tested.is_empty() && tested >= current_version {
            sprintf(
                &tr("Compatibility with WordPress %s: Yes (according to its author)"),
                &[&current_version],
            )
        } else {
            sprintf(
                &tr("Compatibility with WordPress %s: Not tested"),
                &[&current_version],
            )
        };
        let (details_url, details_attributes) = if directory.is_some() {
            (
                format!("https://wordpress.org/plugins/{slug}/"),
                "target=\"_blank\" rel=\"noopener\"",
            )
        } else {
            (
                ctx.admin_url(&format!("plugin-install.php?tab=plugin-information&plugin={slug}&section=changelog&TB_iframe=true&width=640&height=662")),
                "class=\"thickbox open-plugin-details-modal\"",
            )
        };
        let details = format!(
            "<a href=\"{}\" {details_attributes} aria-label=\"{}\">{}</a>",
            esc_url(&details_url),
            esc_attr(&sprintf(
                &tr("View %1$s version %2$s details"),
                &[&name, &new_version]
            )),
            sprintf(&tr("View version %s details."), &[&new_version])
        );
        let notice = field(update, "upgrade_notice")
            .and_then(Value::as_str)
            .map(|n| format!("<br />{}", rustpress_core::formatting::strip_tags(n)))
            .unwrap_or_default();
        let checkbox_id = format!("checkbox_{}", crate::deps::md5_hex(file));
        rows.push_str(&format!(
            "\t<tr>\n\t\t<td class=\"check-column\">\n\t\t\t\t\t\t\t<input type=\"checkbox\" name=\"checked[]\" id=\"{checkbox_id}\" value=\"{}\" />\n\t\t\t\t<label for=\"{checkbox_id}\">\n\t\t\t\t\t<span class=\"screen-reader-text\">\n\t\t\t\t\t{}\t\t\t\t\t</span>\n\t\t\t\t</label>\n\t\t\t\t\t</td>\n\t\t<td class=\"plugin-title\"><p>\n\t\t\t{icon}\t\t\t<strong>{name}</strong>\n\t\t\t{} {details}<br />{compat}{notice}\t\t</p></td>\n\t</tr>\n\t\t\t",
            esc_attr(file),
            sprintf(&tr("Select %s"), &[&name]),
            sprintf(&tr("You have version %1$s installed. Update to %2$s."), &[&installed_version, &new_version])
        ));
    }
    format!(
        "<h2>\n\t{} <span class=\"count\">({})</span></h2>\n<p>{}</p>\n<form method=\"post\" action=\"update-core.php?action=do-plugin-upgrade\" name=\"upgrade-plugins\" class=\"upgrade\">\n\t{}<p><input id=\"upgrade-plugins\" class=\"button\" type=\"submit\" value=\"{}\" name=\"upgrade\" /></p>\n<table class=\"widefat updates-table\" id=\"update-plugins-table\">\n\t<thead>\n\t<tr>\n\t\t<td class=\"manage-column check-column\"><input type=\"checkbox\" id=\"plugins-select-all\" /></td>\n\t\t<td class=\"manage-column\"><label for=\"plugins-select-all\">{}</label></td>\n\t</tr>\n\t</thead>\n\n\t<tbody class=\"plugins\">\n\t{rows}\t</tbody>\n\n\t<tfoot>\n\t<tr>\n\t\t<td class=\"manage-column check-column\"><input type=\"checkbox\" id=\"plugins-select-all-2\" /></td>\n\t\t<td class=\"manage-column\"><label for=\"plugins-select-all-2\">{}</label></td>\n\t</tr>\n\t</tfoot>\n</table>\n<p><input id=\"upgrade-plugins-2\" class=\"button\" type=\"submit\" value=\"{}\" name=\"upgrade\" /></p>\n</form>\n\t",
        tr("Plugins"),
        entries.len(),
        tr(
            "The following plugins have new versions available. Check the ones you want to update and then click &#8220;Update Plugins&#8221;."
        ),
        nonce_fields(ctx),
        esc_attr(&tr("Update Plugins")),
        tr("Select All"),
        tr("Select All"),
        esc_attr(&tr("Update Plugins"))
    )
}

/// `list_theme_updates()`.
async fn theme_section(ctx: &Ctx<'_>) -> String {
    let tr = |s: &str| ctx.tr(s);
    let updates = crate::updates::theme_updates(ctx.site()).await;
    let raw = crate::themes::installed(&wp_root(ctx));
    let installed: Vec<_> = raw
        .iter()
        .map(|t| super::themes::translated(ctx, t))
        .collect();
    let mut entries: Vec<(&crate::themes::ThemeInfo, &crate::updates::ThemeUpdate)> = installed
        .iter()
        .filter_map(|t| updates.get(&t.stylesheet).map(|u| (t, u)))
        .collect();
    entries.sort_by_key(|(t, _)| t.name.to_lowercase());
    if entries.is_empty() {
        return format!(
            "<h2>{}</h2><p>{}</p>",
            tr("Themes"),
            tr("Your themes are all up to date.")
        );
    }
    let siteurl = ctx.site().settings.siteurl.trim_end_matches('/').to_owned();
    let mut rows = String::new();
    for (theme, update) in &entries {
        // `$theme->get( 'Name' )`: the name as the theme has it.
        let raw_name = raw
            .iter()
            .find(|t| t.stylesheet == theme.stylesheet)
            .map_or(theme.name.as_str(), |t| t.name.as_str());
        let checkbox_id = format!("checkbox_{}", crate::deps::md5_hex(raw_name));
        let screenshot = theme.screenshot.as_ref().map(|file| format!("\t\t\t<img src=\"{siteurl}/wp-content/themes/{}/{file}?ver={}\" width=\"85\" height=\"64\" class=\"updates-table-screenshot\" alt=\"\" />\n", theme.stylesheet, theme.version)).unwrap_or_default();
        rows.push_str(&format!(
            "\t<tr>\n\t\t<td class=\"check-column\">\n\t\t\t\t\t\t\t<input type=\"checkbox\" name=\"checked[]\" id=\"{checkbox_id}\" value=\"{}\" />\n\t\t\t\t<label for=\"{checkbox_id}\">\n\t\t\t\t\t<span class=\"screen-reader-text\">\n\t\t\t\t\t{}\t\t\t\t\t</span>\n\t\t\t\t</label>\n\t\t\t\t\t</td>\n\t\t<td class=\"plugin-title\"><p>\n{screenshot}\t\t\t<strong>{}</strong>\n\t\t\t{} \t\t</p></td>\n\t</tr>\n\t\t\t",
            esc_attr(&theme.stylesheet),
            sprintf(&tr("Select %s"), &[&theme.name]),
            esc_html(&theme.name),
            sprintf(&tr("You have version %1$s installed. Update to %2$s."), &[&theme.version, &update.new_version])
        ));
    }
    format!(
        "<h2>\n\t{} <span class=\"count\">({})</span></h2>\n<p>{}</p>\n<p>\n\t{}</p>\n<form method=\"post\" action=\"update-core.php?action=do-theme-upgrade\" name=\"upgrade-themes\" class=\"upgrade\">\n\t{}<p><input id=\"upgrade-themes\" class=\"button\" type=\"submit\" value=\"{}\" name=\"upgrade\" /></p>\n<table class=\"widefat updates-table\" id=\"update-themes-table\">\n\t<thead>\n\t<tr>\n\t\t<td class=\"manage-column check-column\"><input type=\"checkbox\" id=\"themes-select-all\" /></td>\n\t\t<td class=\"manage-column\"><label for=\"themes-select-all\">{}</label></td>\n\t</tr>\n\t</thead>\n\n\t<tbody class=\"plugins\">\n\t{rows}\t</tbody>\n\n\t<tfoot>\n\t<tr>\n\t\t<td class=\"manage-column check-column\"><input type=\"checkbox\" id=\"themes-select-all-2\" /></td>\n\t\t<td class=\"manage-column\"><label for=\"themes-select-all-2\">{}</label></td>\n\t</tr>\n\t</tfoot>\n</table>\n<p><input id=\"upgrade-themes-2\" class=\"button\" type=\"submit\" value=\"{}\" name=\"upgrade\" /></p>\n</form>\n\t",
        tr("Themes"),
        entries.len(),
        tr(
            "The following themes have new versions available. Check the ones you want to update and then click &#8220;Update Themes&#8221;."
        ),
        sprintf(
            &tr(
                "<strong>Please Note:</strong> Any customizations you have made to theme files will be lost. Please consider using <a href=\"%s\">child themes</a> for modifications."
            ),
            &[&tr(
                "https://developer.wordpress.org/themes/advanced-topics/child-themes/"
            )]
        ),
        nonce_fields(ctx),
        esc_attr(&tr("Update Themes")),
        tr("Select All"),
        tr("Select All"),
        esc_attr(&tr("Update Themes"))
    )
}

/// One entry of `wp_get_translation_update_data()`.
struct TranslationUpdate {
    id: String,
    kind: String,
    slug: String,
    language_code: String,
    version: String,
    deferred: bool,
}

/// `wp_get_translation_update_id()`: the MD5 of the JSON of type, slug, language and version.
fn translation_update_id(kind: &str, slug: &str, language: &str, version: &str) -> String {
    let mut map = serde_json::Map::new();
    map.insert("type".into(), kind.into());
    map.insert("slug".into(), slug.into());
    map.insert("language".into(), language.into());
    map.insert("version".into(), version.into());
    let json = rustpress_blocks::php_json::encode(&serde_json::Value::Object(map));
    format!("{:x}", md5::compute(json.as_bytes()))
}

/// The `type`, `slug`, `language` and `version` of a stored translation update.
fn translation_keys(value: &Value) -> [String; 4] {
    ["type", "slug", "language", "version"].map(|key| match field(value, key) {
        Some(Value::Str(_)) => text(value, key),
        Some(Value::Int(n)) => n.to_string(),
        _ => String::new(),
    })
}

/// `wp_get_translation_updates()` with `wp_get_deferred_translation_updates()`: the updates of the core, plugin and
/// theme transients, each marked when its identifier is in the site option `deferred_translation_updates`.
async fn translation_updates(ctx: &Ctx<'_>) -> Vec<TranslationUpdate> {
    let deferred: std::collections::HashSet<String> = ctx
        .site()
        .options
        .fetch(&ctx.site().db, "deferred_translation_updates")
        .await
        .ok()
        .flatten()
        .and_then(|raw| rustpress_phpser::unserialize(raw.as_bytes()).ok())
        .map(|stored| match stored {
            Value::Array(items) => items
                .iter()
                .filter(|(_, item)| matches!(item, Value::Array(_)))
                .map(|(_, item)| {
                    let [kind, slug, language, version] = translation_keys(item);
                    translation_update_id(&kind, &slug, &language, &version)
                })
                .collect(),
            _ => Default::default(),
        })
        .unwrap_or_default();
    let mut updates = Vec::new();
    for name in ["update_core", "update_plugins", "update_themes"] {
        let Some(transient) = transient(ctx, name).await else {
            continue;
        };
        let Some(Value::Array(items)) = field(&transient, "translations") else {
            continue;
        };
        for (_, item) in items {
            let [kind, slug, language_code, version] = translation_keys(item);
            let id = translation_update_id(&kind, &slug, &language_code, &version);
            updates.push(TranslationUpdate {
                deferred: deferred.contains(&id),
                id,
                kind,
                slug,
                language_code,
                version,
            });
        }
    }
    updates
}

/// `wp_get_translation_update_language()`: the native name of the locale from `available_translations`.
async fn translation_update_language(ctx: &Ctx<'_>, locale: &str) -> String {
    if let Some(translations) = transient(ctx, "available_translations").await
        && let Some(entry) = field(&translations, locale)
        && let Some(name) = field(entry, "native_name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
    {
        return sprintf(&ctx.tr("%1$s (%2$s)"), &[name, locale]);
    }
    locale.to_owned()
}

/// `wp_get_translation_update_name()` (with `wp_get_translation_update_plugin_names()`).
async fn translation_update_name(ctx: &Ctx<'_>, update: &TranslationUpdate) -> String {
    let root = wp_root(ctx);
    match update.kind.as_str() {
        "core" => return "WordPress".into(),
        "theme" => {
            if let Some(theme) = crate::themes::find(&root, &update.slug) {
                return theme.name;
            }
        }
        "plugin" => {
            let plugins = crate::plugins::installed(&root);
            let mut names: std::collections::HashMap<String, String> = Default::default();
            for plugin in &plugins {
                let base = plugin.file.rsplit('/').next().unwrap_or(&plugin.file);
                names.insert(
                    base.strip_suffix(".php").unwrap_or(base).to_owned(),
                    plugin.name.clone(),
                );
            }
            for plugin in &plugins {
                names.insert(plugin.file.clone(), plugin.name.clone());
                if let Some((dir, _)) = plugin.file.split_once('/') {
                    names.insert(dir.to_owned(), plugin.name.clone());
                }
            }
            if let Some(transient) = transient(ctx, "update_plugins").await {
                for list in ["response", "no_update"] {
                    if let Some(Value::Array(items)) = field(&transient, list) {
                        for (key, data) in items {
                            let Key::Str(file) = key else { continue };
                            let file = String::from_utf8_lossy(file);
                            let slug = text(data, "slug");
                            if let Some(plugin) = plugins.iter().find(|p| p.file == file)
                                && !slug.is_empty()
                                && !plugin.name.is_empty()
                            {
                                names.insert(slug, plugin.name.clone());
                            }
                        }
                    }
                }
            }
            if let Some(name) = names.get(&update.slug).filter(|n| !n.is_empty()) {
                return name.clone();
            }
        }
        _ => {}
    }
    update.slug.clone()
}

/// The values of a form array (`name[]` or `name[key]`).
fn form_array<'a>(fields: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    fields
        .iter()
        .filter(|(k, _)| {
            k == name
                || k.strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with('[') && rest.ends_with(']'))
        })
        .map(|(_, v)| v.as_str())
        .collect()
}

/// `do-translation-upgrade` in WordPress 7.2: `wp_process_translation_update_selection()` stores the unchecked updates
/// of the form in `deferred_translation_updates` and redirects when nothing is left to install. RustPress does not
/// install translations, so a selection with updates goes on to the overview as before (`None`).
async fn translation_selection(ctx: &Ctx<'_>) -> Option<AdminResponse> {
    let unique = |values: Vec<&str>| {
        let mut out: Vec<String> = Vec::new();
        for value in values {
            let value = value.trim().to_owned();
            if !out.contains(&value) {
                out.push(value);
            }
        }
        out
    };
    let request = &ctx.request;
    let (ids, selected) = if !form_array(&request.form, "translations").is_empty() {
        (
            unique(form_array(&request.form, "translations")),
            unique(form_array(&request.form, "checked")),
        )
    } else if let Some(list) = request.get("translations") {
        let ids = unique(list.split(',').collect());
        (ids.clone(), ids)
    } else {
        (Vec::new(), Vec::new())
    };
    let overview = ctx.admin_url("update-core.php");
    if ids.is_empty() {
        return Some(super::redirect(&overview));
    }
    let current = translation_updates(ctx).await;
    let in_form: Vec<&TranslationUpdate> = current.iter().filter(|u| ids.contains(&u.id)).collect();
    if in_form.is_empty() {
        return Some(super::redirect(&overview));
    }
    let chosen = in_form.iter().any(|u| selected.contains(&u.id));
    // Deferred before and not in the form, then the unchecked ones of the form, keyed by identifier.
    let deferred: Vec<&TranslationUpdate> = current
        .iter()
        .filter(|u| u.deferred && !ids.contains(&u.id))
        .chain(
            in_form
                .iter()
                .copied()
                .filter(|u| !selected.contains(&u.id)),
        )
        .collect();
    if let Some(writer) = ctx.env.writer {
        if deferred.is_empty() {
            writer
                .delete_option("deferred_translation_updates")
                .await
                .ok();
        } else {
            let mut items = Vec::new();
            for update in &deferred {
                let entry = [
                    ("type", &update.kind),
                    ("slug", &update.slug),
                    ("language", &update.language_code),
                    ("version", &update.version),
                ]
                .into_iter()
                .map(|(k, v)| {
                    (
                        Key::Str(k.as_bytes().to_vec()),
                        Value::Str(v.as_bytes().to_vec()),
                    )
                })
                .collect();
                if !items
                    .iter()
                    .any(|(k, _): &(Key, Value)| *k == Key::Str(update.id.as_bytes().to_vec()))
                {
                    items.push((Key::Str(update.id.as_bytes().to_vec()), Value::Array(entry)));
                }
            }
            let raw = rustpress_phpser::serialize(&Value::Array(items));
            writer
                .update_option(
                    "deferred_translation_updates",
                    &String::from_utf8_lossy(&raw),
                )
                .await
                .ok();
        }
    }
    if !chosen {
        return Some(super::redirect(&format!(
            "{overview}?translation_updates=deferred"
        )));
    }
    None
}

/// `checked()`.
fn checked(on: bool) -> &'static str {
    if on { " checked='checked'" } else { "" }
}

/// `list_translation_updates()`.
async fn translation_section(ctx: &Ctx<'_>, updates: &[TranslationUpdate]) -> String {
    let tr = |s: &str| ctx.tr(s);
    if updates.is_empty() {
        if ctx.site().locale() == "en_US" {
            return String::new();
        }
        return format!(
            "<h2>{}</h2><p>{}</p>",
            tr("Translations"),
            tr("Your translations are all up to date.")
        );
    }
    let all_checked = checked(updates.iter().all(|u| !u.deferred));
    let mut rows = String::new();
    for update in updates {
        let checkbox_id = format!("checkbox_{:x}", md5::compute(update.id.as_bytes()));
        let name = esc_html(&translation_update_name(ctx, update).await);
        let language = esc_html(&translation_update_language(ctx, &update.language_code).await);
        let deferred = if update.deferred {
            format!(
                " {}",
                esc_html(&tr(
                    "This translation update will remain available until you select it."
                ))
            )
        } else {
            String::new()
        };
        rows.push_str(&format!(
            "\t\t\t\t\t\t\t\t<tr>\n\t\t\t\t\t<td class=\"check-column\">\n\t\t\t\t\t\t<input type=\"hidden\" name=\"translations[]\" value=\"{id}\" />\n\t\t\t\t\t\t<input type=\"checkbox\" name=\"checked[]\" id=\"{checkbox_id}\" value=\"{id}\" {} />\n\t\t\t\t\t\t<label for=\"{checkbox_id}\">\n\t\t\t\t\t\t\t<span class=\"screen-reader-text\">\n\t\t\t\t\t\t\t{}\t\t\t\t\t\t\t</span>\n\t\t\t\t\t\t</label>\n\t\t\t\t\t</td>\n\t\t\t\t\t<td class=\"plugin-title\"><p>\n\t\t\t\t\t\t<strong>{name}</strong>\n\t\t\t\t\t\t{}{deferred}\t\t\t\t\t</p></td>\n\t\t\t\t</tr>\n\t\t\t",
            checked(!update.deferred),
            sprintf(
                &esc_html(&tr("Select the translation update for %1$s in %2$s")),
                &[&name, &language]
            ),
            sprintf(
                &esc_html(&tr("%1$s translation is available for version %2$s.")),
                &[&language, &esc_html(&update.version)]
            ),
            id = esc_attr(&update.id),
            checkbox_id = esc_attr(&checkbox_id),
        ));
    }
    let select_all = tr("Select All");
    let button = esc_attr(&tr("Update Translations"));
    format!(
        "\t<h2>\n\t{} <span class=\"count\">({})</span>\t</h2>\n\t<form method=\"post\" action=\"update-core.php?action=do-translation-upgrade\" name=\"upgrade-translations\" class=\"upgrade\">\n\t\t<p>{}</p>\n\t\t<p>{}</p>\n\t\t{}\t\t<p><input id=\"upgrade-translations\" class=\"button\" type=\"submit\" value=\"{button}\" name=\"upgrade\" /></p>\n\t\t<table class=\"widefat updates-table\" id=\"update-translations-table\">\n\t\t\t<thead>\n\t\t\t<tr>\n\t\t\t\t<td class=\"manage-column check-column\"><input type=\"checkbox\" id=\"translations-select-all\" {all_checked} /></td>\n\t\t\t\t<td class=\"manage-column\"><label for=\"translations-select-all\">{select_all}</label></td>\n\t\t\t</tr>\n\t\t\t</thead>\n\n\t\t\t<tbody class=\"plugins\">\n\t\t\t{rows}\t\t\t</tbody>\n\n\t\t\t<tfoot>\n\t\t\t<tr>\n\t\t\t\t<td class=\"manage-column check-column\"><input type=\"checkbox\" id=\"translations-select-all-2\" {all_checked} /></td>\n\t\t\t\t<td class=\"manage-column\"><label for=\"translations-select-all-2\">{select_all}</label></td>\n\t\t\t</tr>\n\t\t\t</tfoot>\n\t\t</table>\n\t\t<p><input id=\"upgrade-translations-2\" class=\"button\" type=\"submit\" value=\"{button}\" name=\"upgrade\" /></p>\n\t</form>\n\t",
        tr("Translations"),
        ctx.site().number_i18n(updates.len() as u64),
        tr(
            "The following translation updates are available. Leave any translation updates unchecked if you want to install them later, then click &#8220;Update Translations&#8221;."
        ),
        tr("Translation updates you leave unchecked will remain available until you select them."),
        nonce_fields_for(ctx, "upgrade-translations"),
    )
}

/// `date_i18n( 'g:i a T' )`: a site with a UTC offset instead of a timezone shows `GMT+0200`.
fn time_with_zone(ctx: &Ctx<'_>, timestamp: i64) -> String {
    let site = ctx.site();
    let format = tr_format(ctx);
    if site.options.string("timezone_string", "").is_empty()
        && let Some(format) = format.strip_suffix('T')
    {
        let offset = site
            .options
            .string("gmt_offset", "0")
            .parse::<f64>()
            .unwrap_or(0.0);
        let zone = format!(
            "GMT{}",
            rustpress_core::datetime::offset_string((offset * 3600.0) as i32, false)
        );
        return format!("{}{zone}", site.date(format, timestamp));
    }
    site.date(&format, timestamp)
}

fn tr_format(ctx: &Ctx<'_>) -> String {
    ctx.tr("g:i a T")
}

/// The notice when no plugin or theme was chosen to update, if there are updates to choose from.
async fn upgrade_error_notice(ctx: &Ctx<'_>, upgrade_error: Option<&str>) -> String {
    let available = match upgrade_error {
        Some("themes") => {
            let updates = crate::updates::theme_updates(ctx.site()).await;
            crate::themes::installed(&wp_root(ctx))
                .iter()
                .any(|t| updates.contains_key(&t.stylesheet))
        }
        Some(_) => {
            let response = transient(ctx, "update_plugins").await;
            let files: Vec<String> = match response.as_ref().and_then(|t| field(t, "response")) {
                Some(Value::Array(items)) => items
                    .iter()
                    .filter_map(|(k, _)| {
                        if let Key::Str(name) = k {
                            Some(String::from_utf8_lossy(name).into_owned())
                        } else {
                            None
                        }
                    })
                    .collect(),
                _ => Vec::new(),
            };
            crate::plugins::installed(&wp_root(ctx))
                .iter()
                .any(|p| files.contains(&p.file))
        }
        None => false,
    };
    if !available {
        return String::new();
    }
    let message = if upgrade_error == Some("themes") {
        ctx.tr("Please select one or more themes to update.")
    } else {
        ctx.tr("Please select one or more plugins to update.")
    };
    super::notices::notice(&message, "", false, "", &["error"], true)
}

pub async fn page(ctx: &Ctx<'_>) -> AdminResponse {
    let tr = |s: &str| ctx.tr(s);
    if !(ctx.can("update_core")
        || ctx.can("update_themes")
        || ctx.can("update_plugins")
        || ctx.can("update_languages"))
    {
        return die(
            ctx.env,
            403,
            "WordPress &rsaquo; Error",
            &format!(
                "<h1>{}</h1><p>{}</p>",
                tr("You need a higher level of permission."),
                tr("Sorry, you are not allowed to update this site.")
            ),
        );
    }
    // The update actions check the capability and the nonce first; only the core update is carried out, a valid
    // request for the others shows the overview.
    // Updating plugins or themes without choosing any goes back to the overview with a notice.
    let mut action = ctx.request.get("action").unwrap_or("upgrade-core");
    let chosen = ctx
        .request
        .form
        .iter()
        .any(|(k, _)| k == "checked" || k.starts_with("checked["));
    let mut upgrade_error = None;
    if (action == "do-theme-upgrade"
        || (action == "do-plugin-upgrade" && ctx.request.get("plugins").is_none()))
        && !chosen
    {
        upgrade_error = Some(if action == "do-theme-upgrade" {
            "themes"
        } else {
            "plugins"
        });
        action = "upgrade-core";
    }
    let gate = match action {
        "do-core-upgrade" | "do-core-reinstall" => Some(("update_core", "upgrade-core")),
        "do-plugin-upgrade" => Some(("update_plugins", "upgrade-core")),
        "do-theme-upgrade" => Some(("update_themes", "upgrade-core")),
        "do-translation-upgrade" => Some(("update_languages", "upgrade-translations")),
        _ => None,
    };
    if let Some((capability, nonce_action)) = gate {
        if !ctx.can(capability) {
            return die(
                ctx.env,
                500,
                "WordPress &rsaquo; Error",
                &tr("Sorry, you are not allowed to update this site."),
            );
        }
        if !ctx.verify_nonce(nonce_action) {
            return die(
                ctx.env,
                403,
                &tr("An error occurred."),
                &tr("The link you followed has expired."),
            );
        }
        if capability == "update_core" {
            return do_core_upgrade(ctx).await;
        }
        if capability == "update_plugins" {
            return directory::bulk_update_page(ctx).await;
        }
        if capability == "update_languages"
            && let Some(response) = translation_selection(ctx).await
        {
            return response;
        }
    }
    let site = ctx.site();
    let version = ctx.env.loader.version.clone();
    let core = transient(ctx, "update_core").await;
    let last_checked = core
        .as_ref()
        .and_then(|c| field(c, "last_checked"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let last = if last_checked > 0 {
        let link = format!(
            "<a href=\"{}\">{}</a>",
            esc_url(&ctx.admin_url("update-core.php?force-check=1")),
            tr("Check again.")
        );
        format!(
            "<p class=\"update-last-checked\">{} {link}</p>",
            sprintf(
                &tr("Last checked on %1$s at %2$s."),
                &[
                    &site.date(&tr("F j, Y"), last_checked),
                    &time_with_zone(ctx, last_checked)
                ]
            )
        )
    } else {
        String::new()
    };
    let translations = translation_updates(ctx).await;
    // WordPress 7.2: after a selection that deferred every translation update.
    let deferred_notice = if ctx
        .request
        .get("translation_updates")
        .is_some_and(|status| rustpress_blocks::style_engine::sanitize_key(status) == "deferred")
    {
        super::notices::notice(
            &tr("The unchecked translation updates will remain available until you select them."),
            "success",
            false,
            "",
            &[],
            true,
        )
    } else {
        String::new()
    };
    let content = format!(
        "\t<div class=\"wrap\">\n\t<h1>{}</h1>\n\t<p>{}</p>\n\n\t{}<h2 class=\"wp-current-version\">{}</h2>{last}\n{}\n\t{}{}{}{}</div>",
        tr("WordPress Updates"),
        tr(
            "Updates may take several minutes to complete. If there is no feedback after 5 minutes, or if there are errors please refer to the Help section above."
        ),
        upgrade_error_notice(ctx, upgrade_error).await + &deferred_notice,
        sprintf(&tr("Current version: %s"), &[&version]),
        auto_update_status(ctx),
        core_section(ctx, &version).await,
        plugin_section(ctx, &version).await,
        theme_section(ctx).await,
        translation_section(ctx, &translations).await
    );
    // `$updates_howto`.
    let mut help = super::pages::load(ctx, "update-core").help;
    if ctx.site().locale() != "en_US"
        && let Some(tab) = help.tabs.iter_mut().find(|tab| tab.id == "how-to-update")
    {
        tab.content.push_str(&format!("<p>{}</p>", tr("<strong>Translations</strong> &mdash; Translation updates are selected for installation by default. Leave any translation updates unchecked if you want to install them later, then <strong>click the &#8220;Update Translations&#8221;</strong> button. Translation updates you leave unchecked will remain available until you select them.")));
    }
    let screen = Screen {
        file: "update-core.php".into(),
        content_inline: true,
        parent_file: "index.php".into(),
        submenu_file: Some("update-core.php".into()),
        title: tr("WordPress Updates"),
        help: Some(help),
        ..Default::default()
    };
    let counts = crate::updates::counts(site, ctx.env.loader.includes.parent()).await;
    let totals = crate::updates::update_data(ctx.site(), counts);
    let assets = Assets {
        scripts: vec!["plugin-install".into(), "updates".into(), "thickbox".into()],
        styles: vec!["plugin-install".into(), "thickbox".into()],
        localize: vec![(
            "updates".into(),
            "_wpUpdatesItemCounts".into(),
            serde_json::json!({"totals": totals}),
        )],
        no_auth_check: true,
        ..Default::default()
    };
    render(ctx, &screen, &content, &assets).await
}
