//! `wp-admin/users.php`: the list of users, deleting them and changing their roles.

use rustpress_core::OrLog;
use rustpress_core::formatting::{esc_attr, esc_html, esc_url};
use rustpress_core::i18n::sprintf;
use rustpress_core::urls::add_query_arg;
use rustpress_db::{User, UserListQuery};

use super::common::read_only;
use super::{AdminResponse, Ctx, die, redirect, render};
use crate::chrome::{Assets, Help, HelpTab, Screen};
use crate::content::Content;
use crate::list_table::{Column, Table, row_actions, view_link, views};

/// The roles of a user, in stored order, with their translated names.
pub async fn roles_of(ctx: &Ctx<'_>, user_id: u64) -> Vec<(String, String)> {
    let key = format!("{}capabilities", ctx.env.db.table_prefix());
    let names = super::general::role_names(ctx).await;
    let Some(raw) = ctx.env.db.user_meta(user_id, &key).await.ok().flatten() else {
        return Vec::new();
    };
    let Ok(rustpress_phpser::Value::Array(items)) = rustpress_phpser::unserialize(raw.as_bytes())
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|(_, v)| v.as_i64() == Some(1))
        .filter_map(|(k, _)| match k {
            rustpress_phpser::Key::Str(s) => Some(String::from_utf8_lossy(s).into_owned()),
            rustpress_phpser::Key::Int(_) => None,
        })
        .filter_map(|slug| {
            names
                .iter()
                .find(|(s, _)| *s == slug)
                .map(|(s, n)| (s.clone(), ctx.site().trx(n, "User role")))
        })
        .collect()
}

fn avatar(ctx: &Ctx<'_>, email: &str, size: u64) -> String {
    let url = |s: u64| {
        esc_url(&rustpress_blocks::content::avatar_url(
            &ctx.site().options,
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

/// `get_edit_user_link( $user_id )`.
pub fn edit_link(ctx: &Ctx<'_>, user_id: u64) -> String {
    if user_id == ctx.user.id {
        ctx.admin_url("profile.php")
    } else {
        ctx.admin_url(&format!("user-edit.php?user_id={user_id}"))
    }
}

/// The notices of `users.php?update=...` (one, or two when some of the users were deleted anyway).
fn update_message(ctx: &Ctx<'_>, code: &str) -> Option<Vec<(String, bool)>> {
    let tr = |s: &str| ctx.tr(s);
    let delete_count = ctx
        .request
        .get("delete_count")
        .and_then(|c| c.trim().parse::<i64>().ok())
        .unwrap_or(0);
    let others = |first: (String, bool)| {
        let mut all = vec![first];
        if delete_count > 0 {
            all.push((tr("Other users have been deleted."), false));
        }
        Some(all)
    };
    let one = |message: String, error: bool| Some(vec![(message, error)]);
    match code {
        "del" | "del_many" => {
            let message = if delete_count == 1 {
                tr("User deleted.")
            } else {
                sprintf(
                    &ctx.site()
                        .trn("%s user deleted.", "%s users deleted.", delete_count),
                    &[&ctx.site().number_i18n(delete_count.unsigned_abs())],
                )
            };
            return one(message, false);
        }
        "err_admin_del" => return others((tr("You cannot delete the current user."), true)),
        "err_missing_reassign" => {
            return others((
                tr(
                    "Users could not be deleted because no user was selected for content reassignment.",
                ),
                true,
            ));
        }
        "err_admin_role" => {
            let mut all = vec![(
                tr(
                    "You cannot change your own role to one that does not allow managing other users. Your role was not changed.",
                ),
                true,
            )];
            if delete_count > 0 {
                all.push((tr("Other user roles have been changed."), false));
            }
            return Some(all);
        }
        _ => {}
    }
    Some(vec![match code {
        "add" => (tr("New user created."), false),
        "promote" => (tr("Changed roles."), false),
        "remove" => (tr("User removed from this site."), false),
        "resetpassword" => {
            let reset = ctx
                .request
                .get("reset_count")
                .and_then(|c| c.parse::<i64>().ok())
                .unwrap_or(0);
            let message = if reset == 1 {
                tr("Password reset link sent.")
            } else {
                sprintf(
                    &ctx.site().trn(
                        "Password reset links sent to %s user.",
                        "Password reset links sent to %s users.",
                        reset,
                    ),
                    &[&ctx.site().number_i18n(reset.unsigned_abs())],
                )
            };
            (message, false)
        }
        _ => return None,
    }])
}

/// `users.php`.
pub async fn page(ctx: &Ctx<'_>) -> AdminResponse {
    let request = ctx.request;
    let tr = |s: &str| ctx.tr(s);
    let site = ctx.site();
    if !ctx.can("list_users") {
        return super::common::forbidden_heading(ctx, "Sorry, you are not allowed to list users.");
    }
    let action = {
        let a = request.request("action").unwrap_or_default();
        if a.is_empty() || a == "-1" {
            request.request("action2").unwrap_or_default().to_owned()
        } else {
            a.to_owned()
        }
    };
    if !action.is_empty()
        && let Some(response) = handle_action(ctx, &action).await
    {
        return response;
    }
    let db = ctx.env.db;
    let current_url = format!(
        "{}{}",
        super::request_origin(ctx.env, ctx.request),
        request.request_uri
    );
    let role = request.get("role").unwrap_or_default().to_owned();
    let search = request
        .get("s")
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let orderby = request
        .get("orderby")
        .filter(|o| ["login", "email", "registered", "name"].contains(o))
        .unwrap_or("login")
        .to_owned();
    let desc = request
        .get("order")
        .is_some_and(|o| o.eq_ignore_ascii_case("desc"));
    let per_page = super::common::items_per_page(ctx, "users_per_page", 20).await;
    let paged = request
        .get("paged")
        .and_then(|p| p.parse::<u64>().ok())
        .filter(|p| *p > 0)
        .unwrap_or(1);
    let query = UserListQuery {
        search: (!search.is_empty()).then(|| search.clone()),
        role: (!role.is_empty() && role != "none").then(|| role.clone()),
        no_role: role == "none",
        orderby: orderby.clone(),
        desc,
        limit: per_page,
        offset: (paged - 1).saturating_mul(per_page),
    };
    let (mut users, mut total) = db.list_users(&query).await.unwrap_or_default();
    if query.no_role && total == 0 {
        // `wp_get_users_with_no_role()` is empty, and WP_User_Query takes an empty `include` for no filter.
        let all = UserListQuery {
            no_role: false,
            ..query.clone()
        };
        (users, total) = db.list_users(&all).await.unwrap_or_default();
    }
    if let Some(response) = super::common::past_last_page(ctx, paged, total, per_page) {
        return response;
    }
    let ids: Vec<u64> = users.iter().map(|u| u.id).collect();
    let type_refs: Vec<&str> = vec!["post"];
    let counts = db
        .published_post_counts(&ids, &type_refs)
        .await
        .unwrap_or_default();

    // The role links.
    let all_roles = super::general::role_names(ctx).await;
    let capability_rows = db.user_capability_rows().await.unwrap_or_default();
    let mut role_count: Vec<(String, u64)> = Vec::new();
    let mut none_count = 0u64;
    for (_, caps) in &capability_rows {
        let roles: Vec<String> = match caps
            .as_deref()
            .and_then(|raw| rustpress_phpser::unserialize(raw.as_bytes()).ok())
        {
            Some(rustpress_phpser::Value::Array(items)) => items
                .iter()
                .filter(|(_, v)| v.as_i64() == Some(1))
                .filter_map(|(k, _)| match k {
                    rustpress_phpser::Key::Str(s) => Some(String::from_utf8_lossy(s).into_owned()),
                    rustpress_phpser::Key::Int(_) => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        if roles.is_empty() {
            none_count += 1;
        }
        for r in roles {
            match role_count.iter_mut().find(|(n, _)| *n == r) {
                Some((_, n)) => *n += 1,
                None => role_count.push((r, 1)),
            }
        }
    }
    let total_users = capability_rows.len() as u64;
    let mut links: Vec<(String, String)> = Vec::new();
    let label = |text: &str, n: u64| {
        format!(
            "{text} <span class=\"count\">({})</span>",
            site.number_i18n(n)
        )
    };
    let all_label = sprintf(
        &site.trnx(
            "All <span class=\"count\">(%s)</span>",
            "All <span class=\"count\">(%s)</span>",
            total_users as i64,
            "users",
        ),
        &[&site.number_i18n(total_users)],
    );
    links.push((
        "all".into(),
        view_link("users.php", &all_label, role.is_empty()),
    ));
    for (slug, name) in all_roles.iter() {
        let n = role_count
            .iter()
            .find(|(r, _)| r == slug)
            .map_or(0, |(_, n)| *n);
        if n == 0 {
            continue;
        }
        links.push((
            slug.clone(),
            view_link(
                &add_query_arg("users.php", "role", slug),
                &label(&site.trx(name, "User role"), n),
                role == *slug,
            ),
        ));
    }
    if none_count > 0 {
        links.push((
            "none".into(),
            view_link(
                &add_query_arg("users.php", "role", "none"),
                &label(&tr("No role"), none_count),
                role == "none",
            ),
        ));
    }

    // The rows.
    let mut rows = String::new();
    for user in &users {
        rows.push_str(
            &row(
                ctx,
                user,
                counts
                    .iter()
                    .find(|(id, _)| *id == user.id)
                    .map_or(0, |(_, n)| *n),
                &role_count,
            )
            .await,
        );
    }
    let mut columns = vec![
        Column::new("cb", ""),
        Column::new("username", &tr("Username")).sortable(
            "login",
            false,
            Some(&tr("Username")),
            Some("asc"),
        ),
        Column::new("name", &tr("Name")),
        Column::new("email", &tr("Email")).sortable("email", false, Some(&tr("E-mail")), None),
        Column::new("role", &tr("Role")),
        Column::new("posts", &tr("Posts")),
    ];
    let screen_options = super::common::list_screen_options(
        ctx,
        "users",
        &mut columns,
        ("users_per_page", per_page),
        None,
    )
    .await;
    let mut bulk = Vec::new();
    if ctx.can("delete_users") {
        bulk.push(("delete".to_owned(), tr("Delete")));
    } else if ctx.can("remove_users") {
        bulk.push(("remove".to_owned(), tr("Remove")));
    }
    bulk.push(("resetpassword".to_owned(), tr("Send password reset")));
    let table = Table {
        site,
        plural: "users".into(),
        singular: "user".into(),
        columns,
        primary: "username".into(),
        current_url,
        orderby: request.get("orderby").unwrap_or_default().to_owned(),
        order: if desc { "desc".into() } else { "asc".into() },
        total_items: total,
        per_page,
        current_page: paged,
        bulk_actions: bulk,
        has_items: !users.is_empty(),
        view_mode: super::common::list_mode(ctx).await,
        float_pages: false,
    };
    let role_options = |suffix: &str| -> String {
        let options: Vec<String> = all_roles
            .iter()
            .rev()
            .map(|(slug, name)| {
                format!(
                    "\t<option value='{}'>{}</option>",
                    esc_attr(slug),
                    site.trx(name, "User role")
                )
            })
            .collect();
        format!(
            "\t<div class=\"alignleft actions\">\n\t\t\t\t<label class=\"screen-reader-text\" for=\"new_role{suffix}\">\n\t\t\t{change}\t\t</label>\n\t\t<select name=\"new_role{suffix}\" id=\"new_role{suffix}\">\n\t\t\t<option value=\"\">{change}</option>\n\t\t\t\n{options}\t\t\t<option value=\"none\">{none}</option>\n\t\t</select>\n\t\t\t<input type=\"submit\" name=\"changeit{suffix}\" id=\"changeit{suffix}\" class=\"button\" value=\"{btn}\"  />\t\t</div>\n\t\t",
            options = options.join("\n"),
            change = tr("Change role to&hellip;"),
            none = tr("&mdash; No role for this site &mdash;"),
            btn = tr("Change")
        )
    };
    let extra_top = if ctx.can("promote_users") {
        role_options("")
    } else {
        String::new()
    };
    let extra_bottom = if ctx.can("promote_users") {
        role_options("2")
    } else {
        String::new()
    };
    // `print_table_description()`: the initial view is sorted by user name; only the sortable columns have a text.
    let requested = request.get("orderby").unwrap_or_default();
    let order_text = if request.get("order") == Some("desc") {
        tr("Descending.")
    } else {
        tr("Ascending.")
    };
    let caption = match requested {
        "" | "login" => format!("{} {order_text}", tr("Table ordered by Username.")),
        "email" => format!("{} {order_text}", tr("Table ordered by E-mail.")),
        _ => String::new(),
    };
    let nonce_field = ctx.nonce_field("bulk-users");
    let table_html = table.display(
        &nonce_field,
        &extra_top,
        &extra_bottom,
        &caption,
        &rows,
        &tr("Users list"),
    );

    let title = tr("Users");
    // The messages of the last action come before the page (`wp_get_admin_notice()`).
    let mut h = String::from("\t\t");
    if let Some(code) = request.get("update")
        && let Some(messages) = update_message(ctx, code)
    {
        for (message, error) in messages {
            h.push_str(
                super::notices::get_notice(
                    &message,
                    "",
                    true,
                    "message",
                    &[if error { "error" } else { "updated" }],
                    true,
                )
                .trim_end_matches('\n'),
            );
        }
    }
    h.push_str("\n\t\t<div class=\"wrap\">\n\t\t<h1 class=\"wp-heading-inline\">\n\t\t\t");
    h.push_str(&format!("{}\t\t</h1>\n\n", esc_html(&title)));
    if ctx.can("create_users") {
        h.push_str(&format!(
            "\t\t<a href=\"{}\" class=\"page-title-action\">{}</a>\n",
            esc_url(&ctx.admin_url("user-new.php")),
            tr("Add User")
        ));
    }
    if !search.is_empty() {
        h.push_str(&format!(
            "<span class=\"subtitle\">{}</span>\n",
            sprintf(
                &tr("Search results for: %s"),
                &[&format!("<strong>{}</strong>", esc_html(&search))]
            )
        ));
    }
    h.push_str("\t\t<hr class=\"wp-header-end\">\n\n");
    h.push_str(&format!(
        "\t\t{}\n",
        views(&tr("Filter users list"), &links)
    ));
    // `search_box()` carries the sort order of the list along.
    let mut sort_inputs = String::new();
    if let Some(by) = request.request("orderby").filter(|v| !v.is_empty()) {
        sort_inputs.push_str(&format!(
            "<input type=\"hidden\" name=\"orderby\" value=\"{}\" />",
            esc_attr(by)
        ));
    }
    if let Some(order) = request.request("order").filter(|v| !v.is_empty()) {
        sort_inputs.push_str(&format!(
            "<input type=\"hidden\" name=\"order\" value=\"{}\" />",
            esc_attr(order)
        ));
    }
    h.push_str(&format!(
        "\t\t<form method=\"get\">\n\n\t\t{}<p class=\"search-box\">\n\t<label class=\"screen-reader-text\" for=\"user-search-input\">{}</label>\n\t<input type=\"search\" id=\"user-search-input\" name=\"s\" value=\"{}\" />\n\t\t<input type=\"submit\" id=\"search-submit\" class=\"button button-compact\" value=\"{}\"  /></p>\n\t\t\n{}\t\t{}\n\t\t</form>\n\n\t\t<div class=\"clear\"></div>\n\t\t</div><!-- .wrap -->\n\t\t",
        sort_inputs,
        format!("{}:", tr("Search Users")),
        esc_attr(&search),
        esc_attr(&tr("Search Users")),
        if role.is_empty() { "\t\t\n".to_owned() } else { format!("\t\t\t\t\t<input type=\"hidden\" name=\"role\" value=\"{}\" />\n", esc_attr(&role)) },
        table_html
    ));
    let screen = Screen {
        file: "users.php".into(),
        parent_file: "users.php".into(),
        submenu_file: Some("users.php".into()),
        title,
        help: Some(help(ctx)),
        options: Some(screen_options),
        ..Default::default()
    };
    render(ctx, &screen, &h, &Assets::default()).await
}

fn help(ctx: &Ctx<'_>) -> Help {
    let tr = |s: &str| ctx.tr(s);
    Help {
        tabs: vec![
            HelpTab {
                id: "overview".into(),
                title: tr("Overview"),
                content: format!(
                    "<p>{}</p><p>{}</p>",
                    tr(
                        "This screen lists all the existing users for your site. Each user has one of five defined roles as set by the site admin: Site Administrator, Editor, Author, Contributor, or Subscriber. Users with roles other than Administrator will see fewer options in the dashboard navigation when they are logged in, based on their role."
                    ),
                    tr(
                        "To add a new user for your site, click the Add User button at the top of the screen or Add User in the Users menu section."
                    )
                ),
            },
            HelpTab {
                id: "screen-content".into(),
                title: tr("Screen Content"),
                content: format!(
                    "<p>{}</p><ul><li>{}</li><li>{}</li><li>{}</li></ul>",
                    tr("You can customize the display of this screen in a number of ways:"),
                    tr(
                        "You can hide/display columns based on your needs and decide how many users to list per screen using the Screen Options tab."
                    ),
                    tr(
                        "You can filter the list of users by User Role using the text links above the users list to show All, Administrator, Editor, Author, Contributor, or Subscriber. The default view is to show all users. Unused User Roles are not listed."
                    ),
                    tr(
                        "You can view all posts made by a user by clicking on the number under the Posts column."
                    )
                ),
            },
            HelpTab {
                id: "action-links".into(),
                title: tr("Available Actions"),
                content: format!(
                    "<p>{}</p><ul><li>{}</li><li>{}</li><li>{}</li>{}</ul>",
                    tr(
                        "Hovering over a row in the users list will display action links that allow you to manage users. You can perform the following actions:"
                    ),
                    tr(
                        "<strong>Edit</strong> takes you to the editable profile screen for that user. You can also reach that screen by clicking on the username."
                    ),
                    tr(
                        "<strong>Delete</strong> brings you to the Delete Users screen for confirmation, where you can permanently remove a user from your site and delete their content. You can also delete multiple users at once by using bulk actions."
                    ),
                    tr(
                        "<strong>View</strong> takes you to a public author archive which lists all the posts published by the user."
                    ),
                    if ctx.can("edit_users") {
                        format!(
                            "<li>{}</li>",
                            tr(
                                "<strong>Send password reset</strong> sends the user an email with a link to set a new password."
                            )
                        )
                    } else {
                        String::new()
                    }
                ),
            },
        ],
        sidebar: format!(
            "<p><strong>{}</strong></p><p>{}</p><p>{}</p><p>{}</p>",
            tr("For more information:"),
            tr(
                "<a href=\"https://wordpress.org/documentation/article/users-screen/\">Documentation on Managing Users</a>"
            ),
            tr(
                "<a href=\"https://wordpress.org/documentation/article/roles-and-capabilities/\">Descriptions of Roles and Capabilities</a>"
            ),
            tr("<a href=\"https://wordpress.org/support/forums/\">Support forums</a>")
        ),
    }
}

async fn row(ctx: &Ctx<'_>, user: &User, posts: u64, _role_count: &[(String, u64)]) -> String {
    let site = ctx.site();
    let tr = |s: &str| ctx.tr(s);
    let db = ctx.env.db;
    let roles = roles_of(ctx, user.id).await;
    let role_class = roles.first().map(|(s, _)| s.clone()).unwrap_or_default();
    let can_edit = ctx.can("edit_users") || user.id == ctx.user.id;
    let referer = rustpress_core::canonical::rawurlencode(&ctx.request.request_uri);
    let edit_url = if user.id == ctx.user.id {
        format!("{}?wp_http_referer={referer}", ctx.admin_url("profile.php"))
    } else {
        format!(
            "{}?user_id={}&wp_http_referer={referer}",
            ctx.admin_url("user-edit.php"),
            user.id
        )
    };
    let nonce = ctx.create_nonce("bulk-users");
    let first = db
        .user_meta(user.id, "first_name")
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let last = db
        .user_meta(user.id, "last_name")
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let full_name = format!("{first} {last}").trim().to_owned();
    let mut actions: Vec<(String, String)> = Vec::new();
    if can_edit {
        actions.push((
            "edit".into(),
            format!("<a href=\"{}\">{}</a>", esc_url(&edit_url), tr("Edit")),
        ));
        if user.id != ctx.user.id && ctx.can("delete_users") {
            actions.push(("delete".into(), format!("<a class='submitdelete' href='users.php?action=delete&amp;user={}&amp;_wpnonce={nonce}'>{}</a>", user.id, tr("Delete"))));
        } else if user.id != ctx.user.id && ctx.can("remove_users") {
            actions.push(("remove".into(), format!("<a class='submitdelete' href='users.php?action=remove&amp;user={}&amp;_wpnonce={nonce}'>{}</a>", user.id, tr("Remove"))));
        }
    }
    if posts > 0 || true {
        let author_url = site.home_url(&format!("author/{}/", user.user_nicename));
        let author_url = if site.settings.permalink_structure.is_empty() {
            site.home_url(&format!("?author={}", user.id))
        } else {
            author_url
        };
        actions.push((
            "view".into(),
            format!(
                "<a href=\"{}\" aria-label=\"{}\">{}</a>",
                esc_url(&author_url),
                esc_attr(&sprintf(&tr("View posts by %s"), &[&user.display_name])),
                tr("View")
            ),
        ));
    }
    if user.id != ctx.user.id && can_edit {
        actions.push(("resetpassword".into(), format!("<a class='resetpassword' href='users.php?action=resetpassword&amp;users={}&amp;_wpnonce={nonce}'>{}</a>", user.id, tr("Send password reset"))));
    }
    let name_cell = if full_name.is_empty() {
        format!(
            "<span aria-hidden=\"true\">&#8212;</span><span class=\"screen-reader-text\">{}</span>",
            ctx.site().trx("Unknown", "name")
        )
    } else {
        esc_html(&full_name)
    };
    let posts_cell = if posts > 0 {
        format!(
            "<a href=\"edit.php?author={}\" class=\"edit\"><span aria-hidden=\"true\">{posts}</span><span class=\"screen-reader-text\">{}</span></a>",
            user.id,
            sprintf(
                &site.trn(
                    "%s post by this author",
                    "%s posts by this author",
                    posts as i64
                ),
                &[&site.number_i18n(posts)]
            )
        )
    } else {
        "0".to_owned()
    };
    let role_names: Vec<String> = roles.iter().map(|(_, n)| n.clone()).collect();
    let can_pick = can_edit;
    let checkbox_cell = if can_pick {
        format!(
            "<input type=\"checkbox\" name=\"users[]\" id=\"user_{id}\" class=\"{}\" value=\"{id}\" /><label for=\"user_{id}\"><span class=\"screen-reader-text\">{}</span></label>",
            esc_attr(&role_class),
            sprintf(&tr("Select %s"), &[&esc_html(&user.user_login)]),
            id = user.id
        )
    } else {
        String::new()
    };
    format!(
        "\n\t<tr id='user-{id}'><td class='check-column'>{checkbox_cell}</td><th class='username column-username has-row-actions column-primary' data-colname=\"{ucol}\" scope=\"row\" aria-label=\"{login_attr}\">{avatar} <strong>{title}</strong><br />{actions}</th><td class='name column-name' data-colname=\"{ncol}\">{name_cell}</td><td class='email column-email' data-colname=\"{ecol}\"><a href='mailto:{email}'>{email}</a></td><td class='role column-role' data-colname=\"{rcol}\">{roles}</td><td class='posts column-posts num' data-colname=\"{pcol}\">{posts_cell}</td></tr>",
        id = user.id,
        ucol = tr("Username"),
        login_attr = esc_attr(&user.user_login),
        avatar = avatar(ctx, &user.user_email, 32),
        title = if can_edit {
            format!(
                "<a href=\"{}\">{}</a>",
                esc_url(&edit_url),
                esc_html(&user.user_login)
            )
        } else {
            esc_html(&user.user_login)
        },
        actions = row_actions(site, &actions),
        ncol = tr("Name"),
        ecol = tr("Email"),
        email = esc_html(&user.user_email),
        rcol = tr("Role"),
        roles = role_names.join(", "),
        pcol = tr("Posts"),
    )
}

/// The actions of the list: delete, remove, change role, reset password. `None` shows the list.
async fn handle_action(ctx: &Ctx<'_>, action: &str) -> Option<AdminResponse> {
    let request = ctx.request;
    let tr = |s: &str| ctx.tr(s);
    let users: Vec<u64> = {
        let mut ids: Vec<u64> = request
            .form
            .iter()
            .chain(request.query.iter())
            .filter(|(k, _)| k == "users[]")
            .filter_map(|(_, v)| v.parse().ok())
            .collect();
        if let Some(single) = request.request("user").and_then(|v| v.parse::<u64>().ok()) {
            ids.push(single);
        }
        if let Some(many) = request.request("users").and_then(|v| v.parse::<u64>().ok()) {
            ids.push(many);
        }
        ids
    };
    let site = ctx.site();
    let expired = || {
        super::die(
            ctx.env,
            403,
            &tr("An error occurred."),
            &tr("The link you followed has expired."),
        )
    };
    let self_redirect = |code: &str, extra: &str| {
        redirect(&ctx.admin_url(&format!("users.php?update={code}{extra}")))
    };
    match action {
        "delete" => {
            if !ctx.verify_nonce("bulk-users") {
                return Some(expired());
            }
            if users.is_empty() {
                return Some(redirect("users.php"));
            }
            if !ctx.can("delete_users") {
                return Some(die(
                    ctx.env,
                    403,
                    "WordPress &rsaquo; Error",
                    &format!(
                        "<p>{}</p>",
                        tr("Sorry, you are not allowed to delete users.")
                    ),
                ));
            }
            return Some(delete_confirmation(ctx, &users).await);
        }
        "dodelete" => {
            if !ctx.verify_nonce("delete-users") {
                return Some(expired());
            }
            if users.is_empty() {
                return Some(redirect("users.php"));
            }
            let any_option = request
                .form
                .iter()
                .chain(request.query.iter())
                .any(|(k, v)| {
                    k.starts_with("delete_option[") || (k == "delete_option" && !v.is_empty())
                });
            if !any_option {
                // `wp_nonce_url()` of the confirmation screen again, with the error.
                // `add_query_arg()` writes the list again with its indexes.
                let list: Vec<String> = users
                    .iter()
                    .enumerate()
                    .map(|(i, id)| format!("users%5B{i}%5D={id}"))
                    .collect();
                let url = ctx.admin_url(&format!(
                    "users.php?action=delete&{}&error=true&_wpnonce={}",
                    list.join("&"),
                    ctx.create_nonce("bulk-users")
                ));
                return Some(redirect(&url));
            }
            if !ctx.can("delete_users") {
                return Some(die(
                    ctx.env,
                    403,
                    "WordPress &rsaquo; Error",
                    &format!(
                        "<p>{}</p>",
                        tr("Sorry, you are not allowed to delete users.")
                    ),
                ));
            }
            let Some(writer) = ctx.env.writer else {
                return Some(read_only(ctx));
            };
            let content = Content {
                site,
                db: ctx.env.db,
                writer,
                user: &ctx.user,
                now: ctx.env.now,
            };
            let mut update = "del";
            let mut deleted = 0;
            for id in &users {
                if *id == ctx.user.id {
                    update = "err_admin_del";
                    continue;
                }
                let option = request.request(&format!("delete_option[{id}]"));
                let reassign = request
                    .request(&format!("reassign_user[{id}]"))
                    .filter(|v| !v.is_empty() && *v != "0");
                match option {
                    Some("reassign") if reassign.is_none() => {
                        update = "err_missing_reassign";
                        continue;
                    }
                    Some("delete") => content.delete_user(*id, None).await.or_log(),
                    Some("reassign") => {
                        let to = reassign.and_then(|v| v.trim().parse::<u64>().ok());
                        content.delete_user(*id, to).await.or_log();
                    }
                    _ => {}
                }
                deleted += 1;
            }
            // `$redirect` is the relative `users.php` here, and `wp_redirect()` sends it as it is.
            return Some(redirect(&format!(
                "users.php?delete_count={deleted}&update={update}"
            )));
        }
        // `remove` and `doremove` are for a network only.
        "remove" | "doremove" if !users.is_empty() => {
            return Some(die(
                ctx.env,
                400,
                "WordPress &rsaquo; Error",
                &format!("<p>{}</p>", tr("You cannot remove users.")),
            ));
        }
        _ if request.get("changeit").is_some()
            || request.post_field("changeit").is_some()
            || request.post_field("changeit2").is_some() =>
        {
            if !ctx.can("promote_users") {
                return Some(die(
                    ctx.env,
                    403,
                    "WordPress &rsaquo; Error",
                    &format!(
                        "<p>{}</p>",
                        tr("Sorry, you are not allowed to edit this user.")
                    ),
                ));
            }
            if !ctx.verify_nonce("bulk-users") {
                return Some(expired());
            }
            let new_role = {
                let a = request.post_field("new_role").unwrap_or_default();
                if a.is_empty() {
                    request.post_field("new_role2").unwrap_or_default()
                } else {
                    a
                }
            };
            if users.is_empty() || new_role.is_empty() {
                return Some(redirect(&ctx.admin_url("users.php")));
            }
            // `get_editable_roles()` and the mock `none`: a role that does not exist is refused.
            if new_role != "none" && !ctx.env.roles.contains(new_role) {
                return Some(die(
                    ctx.env,
                    403,
                    "WordPress &rsaquo; Error",
                    &format!(
                        "<p>{}</p>",
                        tr("Sorry, you are not allowed to give users that role.")
                    ),
                ));
            }
            let Some(writer) = ctx.env.writer else {
                return Some(read_only(ctx));
            };
            let content = Content {
                site,
                db: ctx.env.db,
                writer,
                user: &ctx.user,
                now: ctx.env.now,
            };
            let target = if new_role == "none" { "" } else { new_role };
            let mut update = "promote";
            for id in &users {
                // The own role stays: it may not become empty, and one without `promote_users` is an error.
                if *id == ctx.user.id {
                    if target.is_empty() {
                        return Some(die(
                            ctx.env,
                            403,
                            "WordPress &rsaquo; Error",
                            &format!("<p>{}</p>", tr("Sorry, you cannot remove your own role.")),
                        ));
                    }
                    if !ctx
                        .env
                        .roles
                        .capabilities(target)
                        .is_some_and(|caps| caps.get("promote_users").copied().unwrap_or(false))
                    {
                        update = "err_admin_role";
                    }
                    continue;
                }
                content.set_user_role(*id, target).await.or_log();
            }
            return Some(self_redirect(update, ""));
        }
        "resetpassword" if !users.is_empty() => {
            if !ctx.verify_nonce("bulk-users") {
                return Some(expired());
            }
            // `retrieve_password()` for each of the others; the current user is skipped.
            let mut reset_count = 0u64;
            for id in users.iter().filter(|id| **id != ctx.user.id) {
                let Some(user) = ctx.env.db.user(*id).await.ok().flatten() else {
                    continue;
                };
                if ctx
                    .env
                    .mail_ctx()
                    .retrieve_password(&user.user_login, None)
                    .await
                    .is_ok()
                {
                    reset_count += 1;
                }
            }
            return Some(redirect(&ctx.admin_url(&format!(
                "users.php?reset_count={reset_count}&update=resetpassword"
            ))));
        }
        _ => {}
    }
    None
}

/// The "Delete Users" confirmation screen (`case 'delete'` of `users.php`): one choice per user who owns content,
/// the current user listed but not deleted.
async fn delete_confirmation(ctx: &Ctx<'_>, all_user_ids: &[u64]) -> AdminResponse {
    let tr = |s: &str| ctx.tr(s);
    let db = ctx.env.db;
    // The users that are deleted: all but the current one (`exclude` of the dropdowns).
    let user_ids: Vec<u64> = all_user_ids
        .iter()
        .copied()
        .filter(|id| *id != ctx.user.id)
        .collect();
    let mut h = format!(
        "<form method=\"post\" name=\"updateusers\" id=\"updateusers\" class=\"delete-and-reassign-users-form\">\n\t\t{}\t\t\n\t\t<div class=\"wrap\">\n\t\t<h1>{}</h1>\n\n\t\t",
        ctx.nonce_field("delete-users"),
        tr("Delete Users")
    );
    if ctx.request.request("error").is_some() {
        h.push_str(&super::notices::notice(
            &format!(
                "<strong>{}</strong> {}",
                tr("Error:"),
                tr("Please select an option.")
            ),
            "",
            false,
            "",
            &["error"],
            true,
        ));
    }
    h.push_str(&format!(
        "\n\t\t\t\t\t<p>{}</p>\n\t\t\n\t\t<ul>\n\t\t",
        if all_user_ids.len() == 1 {
            tr("You have specified this user for deletion:")
        } else {
            tr("You have specified these users for deletion:")
        }
    ));
    let everyone: Vec<User> = db.all_users().await.unwrap_or_default();
    let mut go_delete = 0;
    for id in all_user_ids {
        let login = everyone
            .iter()
            .find(|u| u.id == *id)
            .map(|u| esc_html(&u.user_login))
            .unwrap_or_default();
        if *id == ctx.user.id {
            h.push_str("<li>");
            h.push_str(&sprintf(
                &tr("ID #%1$s: %2$s <strong>The current user will not be deleted.</strong>"),
                &[&id.to_string(), &login],
            ));
            h.push_str("</li>\n");
            continue;
        }
        h.push_str(&format!(
            "<li><input type=\"hidden\" name=\"users[]\" value=\"{id}\" />"
        ));
        let strong = format!("<strong>{login}</strong>");
        if !db.user_has_content(*id).await.unwrap_or(false) {
            h.push_str(&format!(
                "\t\t\t\t\t<input type=\"hidden\" name=\"delete_option[{id}]\" value=\"delete\" required />\n\t\t\t\t\t<p>\n\t\t\t\t\t{}\t\t\t\t\t</p>\n\t\t\t\t\t",
                sprintf(
                    &tr("%1$s (ID #%2$s): This user does not have any content."),
                    &[&strong, &id.to_string()]
                )
            ));
        } else {
            // `wp_dropdown_users()` with `show_option_none`, `option_none_value` '' and `display_name_with_login`.
            let mut select = format!(
                "<select name='reassign_user[{id}]' id='reassign_user_{id}' class=''>\n\t<option value=''>{}</option>\n",
                tr("Select a user")
            );
            for user in everyone.iter().filter(|u| !user_ids.contains(&u.id)) {
                select.push_str(&format!(
                    "\t<option value='{}'>{}</option>\n",
                    user.id,
                    esc_html(&sprintf(
                        &ctx.site().trx("%1$s (%2$s)", "user dropdown"),
                        &[&user.display_name, &user.user_login]
                    ))
                ));
            }
            select.push_str("</select>");
            h.push_str(&format!(
                "\t\t\t\t\t<fieldset>\n\t\t\t\t\t<legend>\n\t\t\t\t\t{legend}\t\t\t\t\t</legend>\n\n\t\t\t\t\t<ul>\n\t\t\t\t\t\t<li>\n\t\t\t\t\t\t\t<input type=\"radio\" id=\"delete_option_{id}\" name=\"delete_option[{id}]\" value=\"delete\" required />\n\t\t\t\t\t\t\t<label for=\"delete_option_{id}\">{delete}</label>\n\t\t\t\t\t\t</li>\n\t\t\t\t\t\t<li>\n\t\t\t\t\t\t\t<input type=\"radio\" id=\"reassign_option_{id}\" name=\"delete_option[{id}]\" value=\"reassign\" required />\n\t\t\t\t\t\t\t<label for=\"reassign_option_{id}\">{reassign}</label>\n\n\t\t\t\t\t\t\t<label for=\"reassign_user_{id}\" class=\"screen-reader-text\">{select_label}</label>\n\t\t\t\t\t\t\t{select}\t\t\t\t\t\t</li>\n\t\t\t\t\t</ul>\n\t\t\t\t\t</fieldset>\n\t\t\t\t\t",
                legend = sprintf(
                    &tr("%1$s (ID #%2$s): What should be done with the content owned by this user?"),
                    &[&strong, &id.to_string()]
                ),
                delete = tr("Delete all content."),
                reassign = tr("Attribute all content to another user."),
                select_label = tr("Select a user to attribute the content to."),
            ));
        }
        h.push_str("</li>\n");
        go_delete += 1;
    }
    h.push_str("\t\t</ul>\n\n\t\t");
    if go_delete > 0 {
        h.push_str(&format!(
            "\t\t\t<input type=\"hidden\" name=\"action\" value=\"dodelete\" />\n\t\t\t<p class=\"submit\"><input type=\"submit\" name=\"submit\" id=\"submit\" class=\"button button-primary\" value=\"{}\"  /></p>\n\t\t",
            esc_attr(&tr("Confirm Deletion"))
        ));
    } else {
        h.push_str(&format!(
            "\n\t\t\t<p>{}</p>\n\n\t\t",
            tr("There are no valid users selected for deletion.")
        ));
    }
    h.push_str("\t\t</div><!-- .wrap -->\n\t\t</form><!-- #updateusers -->\n\t\t\n");
    let screen = Screen {
        file: "users.php".into(),
        parent_file: "users.php".into(),
        submenu_file: Some("users.php".into()),
        title: tr("Delete Users"),
        ..Default::default()
    };
    render(ctx, &screen, &h, &Assets::default()).await
}
