//! Values reach SQL as bound parameters (`?`), never formatted into the statement as quoted text.
//!
//! The statements are built with `format!` for what cannot be bound: table names (from the validated
//! [`rustpress_db::Prefix`]), column names chosen by the code, placeholder lists and integers. This test reads every
//! `format!` in the workspace whose text is SQL and fails on a quoted interpolation (`'{…}'`), which is how a string
//! would end up in the statement. The few that remain are listed below with the reason they are safe.

use std::path::{Path, PathBuf};

/// `(file, text of the literal)` of the quoted interpolations that stay, each with its reason.
const ALLOWED: &[(&str, &str, &str)] = &[
    (
        "crates/rustpress-admin/src/install/mod.rs",
        "SHOW TABLES LIKE '{}users'",
        "the validated table prefix; SHOW takes no placeholders",
    ),
    (
        "crates/rustpress-content/src/content/attachments.rs",
        "meta_key = '_thumbnail_id' AND meta_value = '{id}'",
        "a u64, quoted because meta_value is text (as in WordPress' query)",
    ),
];

/// Words that make a literal SQL.
const SQL: &[&str] = &[
    "SELECT ",
    "SHOW TABLES",
    "INSERT INTO",
    "UPDATE ",
    "DELETE FROM",
    " WHERE ",
    "meta_key = ",
    "option_name = ",
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The string literal that starts at `text` (after whitespace), unescaped enough to look at: `"…"` or `r#"…"#`.
fn literal(text: &str) -> Option<String> {
    let text = text.trim_start();
    if let Some(rest) = text.strip_prefix("r#\"") {
        return rest.find("\"#").map(|end| rest[..end].to_owned());
    }
    if let Some(rest) = text.strip_prefix("r\"") {
        return rest.find('"').map(|end| rest[..end].to_owned());
    }
    let rest = text.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                // A line continuation drops the newline and the indentation after it.
                Some('\n') => {
                    let rest: String = chars.clone().collect();
                    let skipped = rest.len() - rest.trim_start().len();
                    for _ in 0..rest[..skipped].chars().count() {
                        chars.next();
                    }
                }
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => return None,
            },
            c => out.push(c),
        }
    }
    None
}

/// `'{` followed by a placeholder (`{{` is an escaped brace, not one).
fn quoted_interpolation(sql: &str) -> bool {
    sql.match_indices("'{").any(|(at, _)| {
        sql[at + 2..]
            .chars()
            .next()
            .is_some_and(|c| c != '{' && c != '\'')
    })
}

#[test]
fn no_values_formatted_into_sql() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    assert!(files.len() > 100, "the workspace was not found");
    let mut found = Vec::new();
    let mut allowed_seen = vec![false; ALLOWED.len()];
    for path in files {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        // Only the code that runs; tests may build what they like.
        if !relative.contains("/src/") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for (at, _) in text.match_indices("format!(") {
            let Some(sql) = literal(&text[at + "format!(".len()..]) else {
                continue;
            };
            if !SQL.iter().any(|word| sql.contains(word)) || !quoted_interpolation(&sql) {
                continue;
            }
            // HTML and scripts with SQL-looking words.
            if sql.contains('<') || sql.contains("function") {
                continue;
            }
            if let Some(i) = ALLOWED
                .iter()
                .position(|(file, allowed, _)| *file == relative && sql.contains(allowed))
            {
                allowed_seen[i] = true;
                continue;
            }
            let line = text[..at].matches('\n').count() + 1;
            found.push(format!("{relative}:{line}: {sql}"));
        }
    }
    assert!(
        found.is_empty(),
        "values formatted into SQL; bind them with `?` instead (Writer::execute_bound, sqlx's bind):\n{}",
        found.join("\n")
    );
    for (i, seen) in allowed_seen.iter().enumerate() {
        assert!(
            seen,
            "{}: the allowed statement `{}` is gone; remove it from ALLOWED",
            ALLOWED[i].0, ALLOWED[i].1
        );
    }
}

#[test]
fn the_guard_sees_quoted_interpolations() {
    assert!(quoted_interpolation("WHERE post_name = '{}'"));
    assert!(quoted_interpolation("WHERE taxonomy = '{name}'"));
    assert!(!quoted_interpolation("WHERE post_name = ? AND x = '{{'"));
    assert!(!quoted_interpolation("WHERE ID = {id}"));
    assert_eq!(
        literal(
            r#""SELECT \"a\" \
            FROM t" , x"#
        )
        .as_deref(),
        Some(r#"SELECT \"a\" FROM t"#)
    );
}
