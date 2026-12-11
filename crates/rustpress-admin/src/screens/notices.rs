//! `wp_get_admin_notice()` and the settings errors of `settings_errors()`.

use rustpress_core::formatting::esc_attr;

/// `wp_get_admin_notice( $message, $args )`. `classes` may start with `notice-<type>`.
///
/// Since 7.2 the opening tag comes from `WP_HTML_Tag_Processor`: `add_class()` adds each class
/// once, and `set_attribute( 'id' )` puts the new attribute right after the tag name. Without the
/// `wp_kses_post()` of `wp_admin_notice()`: see [`notice`].
pub fn get_notice(
    message: &str,
    kind: &str,
    dismissible: bool,
    id: &str,
    additional: &[&str],
    paragraph: bool,
) -> String {
    let kind_class = format!("notice-{kind}");
    let mut wanted: Vec<&str> = Vec::new();
    if !kind.is_empty() {
        wanted.push(&kind_class);
    }
    if dismissible {
        wanted.push("is-dismissible");
    }
    wanted.extend(additional.iter().copied());
    let mut classes: Vec<&str> = vec!["notice"];
    for class in wanted {
        if !class.is_empty() && !classes.contains(&class) {
            classes.push(class);
        }
    }
    let id = id.trim();
    let id = if id.is_empty() {
        String::new()
    } else {
        format!(" id=\"{}\"", esc_attr(id))
    };
    let message = if paragraph {
        format!("<p>{message}</p>")
    } else {
        message.to_owned()
    };
    format!("<div{id} class=\"{}\">{message}</div>\n", classes.join(" "))
}

/// `wp_admin_notice( $message, $args )`: [`get_notice`] through `wp_kses_post()`, which in 7.2 rewrites an attribute
/// it changes (`&#038;` becomes `&#38;`, the attributes of that tag come out sorted, so the `class` of the notice
/// comes before its `id` again).
pub fn notice(
    message: &str,
    kind: &str,
    dismissible: bool,
    id: &str,
    additional: &[&str],
    paragraph: bool,
) -> String {
    let html = get_notice(message, kind, dismissible, id, additional, paragraph);
    let html = html.strip_suffix('\n').unwrap_or(&html);
    format!("{}\n", rustpress_core::kses::kses_post(html))
}

/// A notice with extra classes (`notice-warning`) and a paragraph.
pub fn admin_notice(message: &str, additional: &[&str]) -> String {
    notice(message, "", false, "", additional, true)
}

/// One entry of `get_settings_errors()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError {
    pub setting: String,
    pub code: String,
    pub message: String,
    /// `error`, `success`, `warning` or `info`; `updated` is read as `success`.
    pub kind: String,
}

/// `settings_errors()`: the notices of a settings screen. Since 7.2 each is a `wp_admin_notice()`:
/// a type outside the four notice types becomes extra classes.
pub fn render_settings_errors(errors: &[SettingsError], tr_updated: bool) -> String {
    let _ = tr_updated;
    let mut out = String::new();
    for error in errors {
        let kind = error.kind.trim();
        let kind = if kind == "updated" { "success" } else { kind };
        let mut classes = vec!["settings-error"];
        let kind = if matches!(kind, "error" | "success" | "warning" | "info") {
            kind
        } else {
            classes.extend(kind.split(' '));
            ""
        };
        out.push_str(
            notice(
                &format!("<strong>{}</strong>", error.message),
                kind,
                true,
                &format!("setting-error-{}", error.code),
                &classes,
                true,
            )
            .trim_end_matches('\n'),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_errors_are_printed_like_wordpress() {
        let error = |kind: &str| SettingsError {
            setting: "general".into(),
            code: "settings_updated".into(),
            message: "Settings saved.".into(),
            kind: kind.into(),
        };
        assert_eq!(
            render_settings_errors(&[error("updated")], false),
            "<div class=\"notice notice-success is-dismissible settings-error\" id=\"setting-error-settings_updated\"><p><strong>Settings saved.</strong></p></div>"
        );
        // Types outside the four notice kinds stay as they are.
        assert!(
            render_settings_errors(&[error("custom")], false)
                .contains("class=\"notice is-dismissible settings-error custom\"")
        );
    }
}
