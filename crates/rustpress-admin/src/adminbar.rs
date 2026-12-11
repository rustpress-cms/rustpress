//! The toolbar (`WP_Admin_Bar`): the black bar at the top of the administration area and of the
//! frontend for signed-in users.

use rustpress_auth::CurrentUser;
use rustpress_core::Site;
use rustpress_core::formatting::{esc_attr, esc_html, esc_url};

/// What the toolbar shows besides the user.
/// `wp_admin_bar_site_menu()`: the class of the site name and its title, with the site icon when there is one.
fn site_name_title(icon: &Option<(String, String)>, site_title: &str) -> (&'static str, String) {
    match icon {
        Some((icon, icon_2x)) => {
            let srcset = if !icon_2x.is_empty() && icon != icon_2x {
                format!(" srcset=\"{} 2x\"", esc_url(icon_2x))
            } else {
                String::new()
            };
            (
                "menupop has-site-icon",
                format!(
                    "<img class=\"site-icon\" src=\"{}\"{srcset} alt=\"\" width=\"20\" height=\"20\" />{}",
                    esc_url(icon),
                    esc_html(site_title)
                ),
            )
        }
        None => ("menupop", esc_html(site_title)),
    }
}

#[derive(Debug, Clone, Default)]
pub struct BarContext {
    /// Updates available (`wp_get_update_data()['counts']['total']`).
    pub updates: u64,
    /// Comments in moderation.
    pub pending_comments: u64,
    /// `wp_create_nonce( 'log-out' )`.
    pub logout_nonce: String,
    /// The "View Post" entry of the screen that edits a post: `(label, address)`.
    pub view_item: Option<(String, String)>,
    /// The entry is the archive of a post type (`View Posts`), not the view of one item.
    pub view_archive: bool,
    /// The item is a draft: the entry is its preview (`preview`, opened in the window `wp-preview-{ID}`).
    pub view_preview: Option<u64>,
    /// The screen loads the command palette (`wp-core-commands` is enqueued).
    pub command_palette: bool,
    /// `get_site_icon_url()` for 32 and 64 pixels.
    pub site_icon: Option<(String, String)>,
    /// `wp-includes` of the WordPress files, for the icons of the toolbar.
    pub includes: std::path::PathBuf,
}

/// `_wp_admin_bar_icon()` (WordPress 7.2): an icon of the toolbar as inline SVG.
fn ab_icon(includes: &std::path::Path, name: &str) -> String {
    let icon = rustpress_blocks::dynamic::icon::wp_get_icon(includes, name, Some(24), "", "");
    if icon.is_empty() {
        return String::new();
    }
    format!("<span class=\"ab-icon svg-icon\" aria-hidden=\"true\">{icon}</span>")
}

/// The custom post types of the "New" menu (`show_in_admin_bar`) with `labels->name_admin_bar`, in the order of their
/// registrations; then the ones only the rewrite rules know.
fn new_content_types(site: &Site) -> Vec<(String, String)> {
    let registered = site.types.admin_post_types();
    let mut out: Vec<(String, String)> = registered
        .iter()
        .filter(|t| t.show_in_admin_bar)
        .map(|t| {
            (
                t.name.clone(),
                t.label("name_admin_bar").unwrap_or_else(|| t.name.clone()),
            )
        })
        .collect();
    for custom in &site.types.post_types {
        if !registered.iter().any(|r| r.name == custom.name) && (custom.public || custom.queryable)
        {
            out.push((custom.name.clone(), custom.singular_label()));
        }
    }
    out
}

fn item(id: &str, class: &str, inner: &str) -> String {
    let class = if class.is_empty() {
        String::new()
    } else {
        format!(" class=\"{class}\"")
    };
    format!("<li role='group' id='wp-admin-bar-{id}'{class}>{inner}</li>")
}

fn link(href: &str, inner: &str, popup: bool) -> String {
    let expanded = if popup {
        " aria-expanded=\"false\""
    } else {
        ""
    };
    format!("<a class='ab-item' role=\"menuitem\"{expanded} href='{href}'>{inner}</a>")
}

fn submenu(label: &str, id: &str, class: &str, items: &[String]) -> String {
    format!(
        "<ul role='menu' aria-label='{}' id='wp-admin-bar-{id}' class=\"{class}\">{}</ul>",
        esc_attr(label),
        items.concat()
    )
}

/// `get_avatar()` the way the toolbar prints it.
fn avatar(site: &Site, email: &str, size: u64) -> String {
    let url = |s: u64| {
        esc_url(&rustpress_blocks::content::avatar_url(
            &site.options,
            email,
            s,
        ))
    };
    format!(
        "<img alt='' src='{}' srcset='{} 2x' class='avatar avatar-{size} photo' height='{size}' width='{size}' loading='lazy' decoding='async'/>",
        url(size),
        url(size * 2)
    )
}

/// The toolbar for the administration area.
/// Whether a plugin turns comments off everywhere for the user ([rustpress_core::native::ActivePlugin::comments_off_everywhere]).
fn comments_off_everywhere(site: &Site, user: &CurrentUser) -> bool {
    if site.plugins.is_empty() {
        return false;
    }
    let caps = user.clone();
    site.plugins.comments_off_everywhere(Some(
        &rustpress_core::Viewer::new(user.id, move |c| caps.can(c)).with_roles(&user.roles),
    ))
}

/// `wp_admin_bar_wp_menu()`: the logo and its menu. With the RustPress branding (`rustpress_core::brand`) it shows
/// the logo of RustPress, and its links lead to RustPress (its site, repository, documentation and issues) instead of
/// the pages about WordPress and wordpress.org.
fn logo_menu(
    tr: &dyn Fn(&str) -> String,
    admin: &dyn Fn(&str) -> String,
    includes: &std::path::Path,
) -> String {
    if rustpress_core::brand::active() {
        return branded_logo_menu(tr);
    }
    let about = tr("About WordPress");
    let logo_primary = vec![
        item("about", "", &link(&admin("about.php"), &about, false)),
        item(
            "contribute",
            "",
            &link(&admin("contribute.php"), &tr("Get Involved"), false),
        ),
    ];
    let logo_secondary = vec![
        item(
            "wporg",
            "",
            &link(&tr("https://wordpress.org/"), &tr("WordPress.org"), false),
        ),
        item(
            "documentation",
            "",
            &link(
                &tr("https://wordpress.org/documentation/"),
                &tr("Documentation"),
                false,
            ),
        ),
        item(
            "learn",
            "",
            &link(
                &tr("https://learn.wordpress.org/"),
                &tr("Learn WordPress"),
                false,
            ),
        ),
        item(
            "support-forums",
            "",
            &link(
                &tr("https://wordpress.org/support/forums/"),
                &tr("Support"),
                false,
            ),
        ),
        item(
            "feedback",
            "",
            &link(
                &tr("https://wordpress.org/support/forum/requests-and-feedback"),
                &tr("Feedback"),
                false,
            ),
        ),
    ];
    item(
        "wp-logo",
        "menupop",
        &format!(
            "{}<div class=\"ab-sub-wrapper\">{}{}</div>",
            link(
                &admin("about.php"),
                &format!(
                    "{}<span class=\"screen-reader-text\">{about}</span>",
                    ab_icon(includes, "core-admin/wordpress")
                ),
                true
            ),
            submenu(&about, "wp-logo-default", "ab-submenu", &logo_primary),
            submenu(
                &about,
                "wp-logo-external",
                "ab-sub-secondary ab-submenu",
                &logo_secondary
            )
        ),
    )
}

/// The menu of the logo with the RustPress branding, in the shape of `wp_admin_bar_wp_menu()`.
fn branded_logo_menu(tr: &dyn Fn(&str) -> String) -> String {
    use rustpress_core::brand;
    let about = tr("About WordPress");
    let home = esc_url(&tr("https://wordpress.org/"));
    let primary = vec![
        item("about", "", &link(&home, &about, false)),
        item(
            "contribute",
            "",
            &link(&esc_url(brand::REPOSITORY_URL), &tr("Get Involved"), false),
        ),
    ];
    let secondary = vec![
        item(
            "documentation",
            "",
            &link(
                &esc_url(&tr("https://wordpress.org/documentation/")),
                &tr("Documentation"),
                false,
            ),
        ),
        item(
            "support-forums",
            "",
            &link(
                &esc_url(&tr("https://wordpress.org/support/forums/")),
                &tr("Support"),
                false,
            ),
        ),
        item(
            "feedback",
            "",
            &link(
                &esc_url(&tr(
                    "https://wordpress.org/support/forum/requests-and-feedback",
                )),
                &tr("Feedback"),
                false,
            ),
        ),
    ];
    item(
        "wp-logo",
        "menupop",
        &format!(
            "{}<div class=\"ab-sub-wrapper\">{}{}</div>",
            link(
                &home,
                &format!(
                    "<span class=\"ab-icon\" aria-hidden=\"true\"></span><span class=\"screen-reader-text\">{about}</span>"
                ),
                true
            ),
            submenu(&about, "wp-logo-default", "ab-submenu", &primary),
            submenu(
                &about,
                "wp-logo-external",
                "ab-sub-secondary ab-submenu",
                &secondary
            )
        ),
    )
}

/// The style of the RustPress logo, printed before the toolbar when the branding is on.
fn brand_style() -> String {
    if rustpress_core::brand::active() {
        rustpress_core::brand::admin_bar_style()
    } else {
        String::new()
    }
}

/// The display name of the toolbar, or the login when it is empty (WordPress 7.2).
fn display_name(user: &CurrentUser) -> String {
    if user.display_name.is_empty() {
        user.login.clone()
    } else {
        user.display_name.clone()
    }
}

/// `wp_admin_bar_my_account_menu()` and `wp_admin_bar_my_account_item()` of WordPress 7.2: the title of the account
/// item (the display name and the avatar) and the item with the greeting, where the login is hidden when it is the
/// display name.
fn my_account(site: &Site, user: &CurrentUser, admin: &dyn Fn(&str) -> String) -> (String, String) {
    let name = display_name(user);
    let title = format!(
        "<span class=\"display-name user-display-name\">{}</span>{}",
        esc_html(&name),
        avatar(site, &user.email, 28)
    );
    let howdy = rustpress_core::i18n::sprintf(
        &site.tr("Howdy, %s"),
        &[&format!(
            "<span class='user-display-name'>{}</span>",
            esc_html(&name)
        )],
    );
    let hidden = if name == user.login { " hidden" } else { "" };
    let info = item(
        "user-info",
        "",
        &link(
            &admin("profile.php"),
            &format!(
                "{}<span class='display-name howdy'>{howdy}</span><span class='username'{hidden}>{}</span><span class='display-name edit-profile'>{}</span>",
                avatar(site, &user.email, 64),
                esc_html(&user.login),
                site.tr("Edit Profile")
            ),
            false,
        ),
    );
    (title, info)
}

pub fn render_admin(site: &Site, user: &CurrentUser, ctx: &BarContext) -> String {
    let tr = |s: &str| site.tr(s);
    let admin = |path: &str| esc_url(&site.site_url(&format!("wp-admin/{path}")));
    let number = |n: u64| site.number_i18n(n);
    let blog_name = site.options.string("blogname", "");

    let mut top: Vec<String> = Vec::new();
    top.push(item(
        "menu-toggle",
        "",
        &link(
            "#",
            &format!(
                "{}<span class=\"screen-reader-text\">{}</span>",
                ab_icon(&ctx.includes, "core-admin/menu"),
                tr("Menu")
            ),
            false,
        ),
    ));

    // WordPress logo
    top.push(logo_menu(&tr, &admin, &ctx.includes));

    // Site name
    let site_title = if blog_name.is_empty() {
        tr("Dashboard")
    } else {
        blog_name.clone()
    };
    let visit = vec![item(
        "view-site",
        "",
        &link(&esc_url(&site.home_url("/")), &tr("Visit Site"), false),
    )];
    let (name_class, name_title) = site_name_title(&ctx.site_icon, &site_title);
    top.push(item(
        "site-name",
        name_class,
        &format!(
            "{}<div class=\"ab-sub-wrapper\">{}</div>",
            link(
                &esc_url(&site.home_url("/")),
                &format!("{}{name_title}", ab_icon(&ctx.includes, "core-admin/home")),
                true
            ),
            submenu(&site_title, "site-name-default", "ab-submenu", &visit)
        ),
    ));

    // Updates
    if ctx.updates > 0
        && ["update_core", "update_plugins", "update_themes"]
            .iter()
            .any(|c| user.can(c))
    {
        let text = rustpress_core::i18n::sprintf(
            &site.trn(
                "%s update available",
                "%s updates available",
                ctx.updates as i64,
            ),
            &[&number(ctx.updates)],
        );
        top.push(item(
            "updates",
            "",
            &link(&admin("update-core.php"), &format!("{}<span class=\"ab-label\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text updates-available-text\">{text}</span>", ab_icon(&ctx.includes, "core-admin/update"), number(ctx.updates)), false),
        ));
    }

    // Command palette
    if ctx.command_palette {
        let shortcut = site.trx("Ctrl+K", "keyboard shortcut to open the command palette");
        let flags = rustpress_blocks::php_json::Flags {
            unescaped_slashes: true,
            unescaped_unicode: false,
        };
        let apple = rustpress_blocks::php_json::encode_with(
            &serde_json::Value::from(
                site.trx("\u{2318}K", "keyboard shortcut to open the command palette"),
            ),
            flags,
        )
        .replace('<', "\\u003C")
        .replace('>', "\\u003E");
        // A nowdoc whose closing marker is indented by one tab: every line loses one.
        let script = format!(
            "( \t( applePattern, appleOSLabel ) => {{\n\t\tif ( ! ( new RegExp( applePattern, 'i' ) ).test( navigator.userAgent ) ) {{\n\t\t\treturn;\n\t\t}}\n\t\tconst kbd = document.querySelector( '#wp-admin-bar-command-palette .ab-label kbd' );\n\t\tif ( kbd ) {{\n\t\t\tkbd.textContent = appleOSLabel;\n\t\t}}\n\t}} )( \"Macintosh|Mac OS X|Mac_PowerPC\", {apple} );\n//# sourceURL=wp_admin_bar_command_palette_menu"
        );
        top.push(format!(
            "<li role='group' id='wp-admin-bar-command-palette' class=\"hide-if-no-js\"><a class='ab-item' role=\"menuitem\" href='#' onclick='wp.data.dispatch( &quot;core/commands&quot; ).open(); return false;'>{}<span class=\"ab-label\"><kbd>{shortcut}</kbd><span class=\"screen-reader-text\"> {}</span></span></a><script>\n{script}\n</script>\n</li>",
            ab_icon(&ctx.includes, "core-admin/search"),
            tr("Open command palette")
        ));
    }

    // Comments; a plugin that turns comments off everywhere removes `wp_admin_bar_comments_menu()`.
    if user.can("edit_posts") && !comments_off_everywhere(site, user) {
        let text = rustpress_core::i18n::sprintf(
            &site.trn(
                "%s Comment in moderation",
                "%s Comments in moderation",
                ctx.pending_comments as i64,
            ),
            &[&number(ctx.pending_comments)],
        );
        top.push(item(
            "comments",
            "",
            &link(
                &admin("edit-comments.php"),
                &format!("{}<span class=\"ab-label awaiting-mod pending-count count-{}\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text comments-in-moderation-text\">{text}</span>", ab_icon(&ctx.includes, "core-admin/comment"), ctx.pending_comments, number(ctx.pending_comments)),
                false,
            ),
        ));
    }

    // New
    let mut new_items: Vec<String> = Vec::new();
    let mut add_new = |id: &str, href: String, label: &str| {
        new_items.push(item(
            &format!("new-{id}"),
            "",
            &link(&href, &esc_html(label), false),
        ))
    };
    if user.can("edit_posts") {
        add_new(
            "post",
            admin("post-new.php"),
            &site.trx("Post", "post type singular name"),
        );
    }
    if user.can("upload_files") {
        add_new(
            "media",
            admin("media-new.php"),
            &site.trx("Media", "add new from admin bar"),
        );
    }
    if user.can("edit_pages") {
        add_new(
            "page",
            admin("post-new.php?post_type=page"),
            &site.trx("Page", "post type singular name"),
        );
    }
    for (name, label) in new_content_types(site) {
        if user.can("edit_posts") {
            add_new(
                &name,
                admin(&format!("post-new.php?post_type={name}")),
                &label,
            );
        }
    }
    if user.can("create_users") || user.can("promote_users") {
        add_new(
            "user",
            admin("user-new.php"),
            &site.trx("User", "add new from admin bar"),
        );
    }
    if !new_items.is_empty() {
        let first = admin(if user.can("edit_posts") {
            "post-new.php"
        } else if user.can("upload_files") {
            "media-new.php"
        } else {
            "user-new.php"
        });
        top.push(item(
            "new-content",
            "menupop",
            &format!(
                "{}<div class=\"ab-sub-wrapper\">{}</div>",
                link(
                    &first,
                    &format!(
                        "{}<span class=\"ab-label\">{}</span>",
                        ab_icon(&ctx.includes, "core-admin/plus"),
                        site.trx("New", "admin bar menu group label")
                    ),
                    true
                ),
                submenu(
                    &site.trx("New", "admin bar menu group label"),
                    "new-content-default",
                    "ab-submenu",
                    &new_items
                )
            ),
        ));
    }

    if let Some((label, url)) = &ctx.view_item {
        match ctx.view_preview {
            Some(id) => top.push(item("preview", "", &format!("<a class='ab-item' role=\"menuitem\" href='{}' target='wp-preview-{id}'>{}</a>", esc_url(url), esc_html(label)))),
            None => top.push(item(if ctx.view_archive { "archive" } else { "view" }, "", &link(&esc_url(url), &esc_html(label), false))),
        }
    }

    // My account
    let (account_title, info) = my_account(site, user, &admin);
    let profile = admin("profile.php");
    let logout_url = esc_url(&format!(
        "{}?action=logout&_wpnonce={}",
        site.site_url("wp-login.php"),
        ctx.logout_nonce
    ));
    let logout = item("logout", "", &link(&logout_url, &tr("Log Out"), false));
    let account = item(
        "my-account",
        "menupop with-avatar",
        &format!(
            "{}<div class=\"ab-sub-wrapper\">{}</div>",
            link(&profile, &account_title, true),
            submenu(
                &display_name(user),
                "user-actions",
                "ab-submenu",
                &[info, logout]
            )
        ),
    );

    format!(
        "{}\n\t\t<div id=\"wpadminbar\" class=\"nojq nojs\">\n\t\t\t\t\t\t<div class=\"quicklinks\" id=\"wp-toolbar\" role=\"navigation\" aria-label=\"{}\">\n\t\t\t\t<ul role='menu' id='wp-admin-bar-root-default' class=\"ab-top-menu\">{}</ul><ul role='menu' id='wp-admin-bar-top-secondary' class=\"ab-top-secondary ab-top-menu\">{}</ul>\t\t\t</div>\n\t\t\t\t\t</div>\n\n\t\t",
        brand_style(),
        esc_attr(&tr("Toolbar")),
        top.concat(),
        account
    )
}

/// What the toolbar of the site shows besides the user.
#[derive(Debug, Clone, Default)]
pub struct FrontContext {
    pub updates: u64,
    pub pending_comments: u64,
    pub logout_nonce: String,
    /// "Edit Site": the address in the site editor, for a block theme.
    pub site_editor_url: Option<String>,
    /// "Edit Post", "Edit Page", "Edit Category": `(label, address)`.
    pub edit: Option<(String, String)>,
    /// `get_site_icon_url()` for 32 and 64 pixels.
    pub site_icon: Option<(String, String)>,
    /// `wp_is_block_theme()` is false: widgets and menus in the site menu, the Customizer.
    pub classic_theme: bool,
    /// `current_theme_supports( 'custom-background' )` of a classic theme (Twenty Twenty and Twenty Twenty-One).
    pub custom_background: bool,
    /// The address of the page, for the Customizer to come back to.
    pub current_url: String,
    /// `changeset_uuid()` when the page is in the preview of the Customizer.
    pub customize_changeset: Option<String>,
    /// `wp-includes` of the WordPress files, for the icons of the toolbar.
    pub includes: std::path::PathBuf,
}

/// `wp_customize_support_script()`.
pub const CUSTOMIZE_SUPPORT_SCRIPT: &str = "<script>\n\t\t(function() {\n\t\t\tvar request, b = document.body, c = 'className', cs = 'customize-support', rcs = new RegExp('(^|\\\\s+)(no-)?'+cs+'(\\\\s+|$)');\n\n\t\t\t\trequest = true;\n\t\n\t\t\tb[c] = b[c].replace( rcs, ' ' );\n\t\t\t// The customizer requires postMessage and CORS (if the site is cross domain).\n\t\t\tb[c] += ( window.postMessage && request ? ' ' : ' no-' ) + cs;\n\t\t}());\n\t\n//# sourceURL=wp_customize_support_script\n</script>\n";

/// The toolbar of the site for a signed-in user (`wp_admin_bar_render()` outside of the administration area).
pub fn render_front(site: &Site, user: &CurrentUser, ctx: &FrontContext) -> String {
    let tr = |s: &str| site.tr(s);
    let admin = |path: &str| esc_url(&site.site_url(&format!("wp-admin/{path}")));
    let number = |n: u64| site.number_i18n(n);
    let blog_name = site.options.string("blogname", "");
    let mut top: Vec<String> = Vec::new();

    // WordPress logo
    top.push(logo_menu(&tr, &admin, &ctx.includes));

    // Site name: the dashboard, plugins and themes
    let site_title = if blog_name.is_empty() {
        tr("Dashboard")
    } else {
        blog_name.clone()
    };
    let mut default_items = vec![item(
        "dashboard",
        "",
        &link(&admin(""), &tr("Dashboard"), false),
    )];
    if user.can("activate_plugins") {
        default_items.push(item(
            "plugins",
            "",
            &link(&admin("plugins.php"), &tr("Plugins"), false),
        ));
    }
    let mut groups = submenu(
        &site_title,
        "site-name-default",
        "ab-submenu",
        &default_items,
    );
    if user.can("switch_themes") || user.can("edit_theme_options") {
        let mut appearance = Vec::new();
        if user.can("switch_themes") {
            appearance.push(item(
                "themes",
                "",
                &link(&admin("themes.php"), &tr("Themes"), false),
            ));
        }
        if ctx.classic_theme && user.can("edit_theme_options") {
            appearance.push(item(
                "widgets",
                "",
                &link(&admin("widgets.php"), &tr("Widgets"), false),
            ));
            appearance.push(item(
                "menus",
                "",
                &link(&admin("nav-menus.php"), &tr("Menus"), false),
            ));
            if ctx.custom_background {
                appearance.push(item(
                    "background",
                    "hide-if-customize",
                    &link(
                        &admin("themes.php?page=custom-background"),
                        &site.trx("Background", "custom background"),
                        false,
                    ),
                ));
            } else {
                // `current_theme_supports( 'custom-header' )`: Twenty Seventeen.
                appearance.push(item(
                    "header",
                    "hide-if-customize",
                    &link(
                        &admin("themes.php?page=custom-header"),
                        &site.trx("Header", "custom image header"),
                        false,
                    ),
                ));
            }
        }
        groups.push_str(&submenu(
            &site_title,
            "appearance",
            "ab-submenu",
            &appearance,
        ));
    }
    let (name_class, name_title) = site_name_title(&ctx.site_icon, &site_title);
    top.push(item(
        "site-name",
        name_class,
        &format!(
            "{}<div class=\"ab-sub-wrapper\">{groups}</div>",
            link(
                &admin(""),
                &format!(
                    "{}{name_title}",
                    ab_icon(&ctx.includes, "core-admin/dashboard")
                ),
                true
            )
        ),
    ));

    // Edit Site
    if let Some(url) = &ctx.site_editor_url {
        top.push(item(
            "site-editor",
            "",
            &link(
                &esc_url(url),
                &format!(
                    "{}{}",
                    ab_icon(&ctx.includes, "core-admin/brush"),
                    tr("Edit Site")
                ),
                false,
            ),
        ));
    }

    // `wp_admin_bar_customize_menu()`
    // A block theme has the menu when something uses the Customizer: in its preview, the Customizer itself.
    let customize =
        (ctx.classic_theme || ctx.customize_changeset.is_some()) && user.can("edit_theme_options");
    if customize {
        // In the preview the Customizer opens the changeset again, and the page comes without it.
        let current = match &ctx.customize_changeset {
            Some(_) => {
                rustpress_core::urls::remove_query_arg(&ctx.current_url, "customize_changeset_uuid")
            }
            None => ctx.current_url.clone(),
        };
        let mut url = rustpress_core::urls::add_query_arg(
            &site.site_url("wp-admin/customize.php"),
            "url",
            &rustpress_core::canonical::php_urlencode(&current),
        );
        if let Some(uuid) = &ctx.customize_changeset {
            url = rustpress_core::urls::add_query_arg(&url, "changeset_uuid", uuid);
        }
        top.push(item(
            "customize",
            "hide-if-no-customize",
            &link(
                &esc_url(&url),
                &format!(
                    "{}{}",
                    ab_icon(&ctx.includes, "core-admin/brush"),
                    tr("Customize")
                ),
                false,
            ),
        ));
    }

    // Updates
    if ctx.updates > 0
        && ["update_core", "update_plugins", "update_themes"]
            .iter()
            .any(|c| user.can(c))
    {
        let text = rustpress_core::i18n::sprintf(
            &site.trn(
                "%s update available",
                "%s updates available",
                ctx.updates as i64,
            ),
            &[&number(ctx.updates)],
        );
        top.push(item(
            "updates",
            "",
            &link(&admin("update-core.php"), &format!("{}<span class=\"ab-label\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text updates-available-text\">{text}</span>", ab_icon(&ctx.includes, "core-admin/update"), number(ctx.updates)), false),
        ));
    }

    // Comments; a plugin that turns comments off everywhere removes `wp_admin_bar_comments_menu()`.
    if user.can("edit_posts") && !comments_off_everywhere(site, user) {
        let text = rustpress_core::i18n::sprintf(
            &site.trn(
                "%s Comment in moderation",
                "%s Comments in moderation",
                ctx.pending_comments as i64,
            ),
            &[&number(ctx.pending_comments)],
        );
        top.push(item(
            "comments",
            "",
            &link(
                &admin("edit-comments.php"),
                &format!("{}<span class=\"ab-label awaiting-mod pending-count count-{}\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text comments-in-moderation-text\">{text}</span>", ab_icon(&ctx.includes, "core-admin/comment"), ctx.pending_comments, number(ctx.pending_comments)),
                false,
            ),
        ));
    }

    // New
    let mut new_items: Vec<String> = Vec::new();
    let mut add_new = |id: &str, href: String, label: &str| {
        new_items.push(item(
            &format!("new-{id}"),
            "",
            &link(&href, &esc_html(label), false),
        ))
    };
    if user.can("edit_posts") {
        add_new(
            "post",
            admin("post-new.php"),
            &site.trx("Post", "post type singular name"),
        );
    }
    if user.can("upload_files") {
        add_new(
            "media",
            admin("media-new.php"),
            &site.trx("Media", "add new from admin bar"),
        );
    }
    if user.can("edit_pages") {
        add_new(
            "page",
            admin("post-new.php?post_type=page"),
            &site.trx("Page", "post type singular name"),
        );
    }
    for (name, label) in new_content_types(site) {
        if user.can("edit_posts") {
            add_new(
                &name,
                admin(&format!("post-new.php?post_type={name}")),
                &label,
            );
        }
    }
    if user.can("create_users") || user.can("promote_users") {
        add_new(
            "user",
            admin("user-new.php"),
            &site.trx("User", "add new from admin bar"),
        );
    }
    if !new_items.is_empty() {
        let first = admin(if user.can("edit_posts") {
            "post-new.php"
        } else if user.can("upload_files") {
            "media-new.php"
        } else {
            "user-new.php"
        });
        top.push(item(
            "new-content",
            "menupop",
            &format!(
                "{}<div class=\"ab-sub-wrapper\">{}</div>",
                link(
                    &first,
                    &format!(
                        "{}<span class=\"ab-label\">{}</span>",
                        ab_icon(&ctx.includes, "core-admin/plus"),
                        site.trx("New", "admin bar menu group label")
                    ),
                    true
                ),
                submenu(
                    &site.trx("New", "admin bar menu group label"),
                    "new-content-default",
                    "ab-submenu",
                    &new_items
                )
            ),
        ));
    }

    // The item of the page
    if let Some((label, url)) = &ctx.edit {
        top.push(item(
            "edit",
            "",
            &link(
                &esc_url(url),
                &format!(
                    "{}{}",
                    ab_icon(&ctx.includes, "core-admin/pencil"),
                    esc_html(label)
                ),
                false,
            ),
        ));
    }

    // My account and the search
    let (account_title, info) = my_account(site, user, &admin);
    let profile = admin("profile.php");
    let logout_url = esc_url(&format!(
        "{}?action=logout&_wpnonce={}",
        site.site_url("wp-login.php"),
        ctx.logout_nonce
    ));
    let logout = item("logout", "", &link(&logout_url, &tr("Log Out"), false));
    let account = item(
        "my-account",
        "menupop with-avatar",
        &format!(
            "{}<div class=\"ab-sub-wrapper\">{}</div>",
            link(&profile, &account_title, true),
            submenu(
                &display_name(user),
                "user-actions",
                "ab-submenu",
                &[info, logout]
            )
        ),
    );
    let search = format!(
        "<li role='group' id='wp-admin-bar-search' class=\"admin-bar-search\"><div class=\"ab-item ab-empty-item\" tabindex=\"-1\" role=\"menuitem\"><form action=\"{}\" method=\"get\" id=\"adminbarsearch\">{}<input class=\"adminbar-input\" name=\"s\" id=\"adminbar-search\" type=\"text\" value=\"\" maxlength=\"150\" /><label for=\"adminbar-search\" class=\"screen-reader-text\">{}</label><input type=\"submit\" class=\"adminbar-button\" value=\"{}\" /></form></div></li>",
        esc_url(&site.home_url("/")),
        ab_icon(&ctx.includes, "core-admin/search"),
        tr("Search"),
        tr("Search")
    );

    let script = if customize {
        CUSTOMIZE_SUPPORT_SCRIPT
    } else {
        ""
    };
    format!(
        // WordPress 7.2: printed on `wp_body_open`, the toolbar has a link past it and its target.
        "{script}{}\t\t<div id=\"wpadminbar\" class=\"nojq nojs\">\n\t\t\t\t\t\t\t<a class=\"screen-reader-shortcut\" href=\"#wp-toolbar-skip-target\">{}</a>\n\t\t\t\t\t\t<div class=\"quicklinks\" id=\"wp-toolbar\" role=\"navigation\" aria-label=\"{}\">\n\t\t\t\t<ul role='menu' id='wp-admin-bar-root-default' class=\"ab-top-menu\">{}</ul><ul role='menu' id='wp-admin-bar-top-secondary' class=\"ab-top-secondary ab-top-menu\">{account}{search}</ul>\t\t\t</div>\n\t\t\t\t\t\t\t<div id=\"wp-toolbar-skip-target\"></div>\n\t\t\t\t\t</div>\n\n\t\t",
        brand_style(),
        tr("Skip toolbar"),
        esc_attr(&tr("Toolbar")),
        top.concat()
    )
}
