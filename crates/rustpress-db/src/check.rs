//! What `rustpress check` reads about the content of a site.

use std::collections::HashMap;

use sqlx::AssertSqlSafe;

use crate::{Db, Result};

/// A post whose content `rustpress check` scans.
#[derive(Debug, Clone)]
pub struct ScannedPost {
    pub id: u64,
    pub post_type: String,
    pub content: String,
}

/// Post types whose content is never rendered as blocks or shortcodes.
const NOT_CONTENT: &[&str] = &[
    "revision",
    "attachment",
    "nav_menu_item",
    "oembed_cache",
    "customize_changeset",
    "custom_css",
    "wp_global_styles",
    "wp_font_family",
    "wp_font_face",
    "user_request",
];

impl Db {
    /// The content of every post a visitor can reach (published, scheduled or private), of every type that holds
    /// blocks or shortcodes (posts, pages, custom types, synced patterns, templates, navigation menus).
    pub async fn posts_to_scan(&self) -> Result<Vec<ScannedPost>> {
        let placeholders = vec!["?"; NOT_CONTENT.len()].join(", ");
        let sql = format!(
            "SELECT ID, post_type, post_content FROM {} WHERE post_status IN ('publish', 'future', 'private') AND post_type NOT IN ({placeholders}) ORDER BY ID",
            self.prefix.table("posts")
        );
        let mut query = sqlx::query_as::<_, (u64, String, String)>(AssertSqlSafe(sql));
        for post_type in NOT_CONTENT {
            query = query.bind(*post_type);
        }
        Ok(query
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|(id, post_type, content)| ScannedPost {
                id,
                post_type,
                content,
            })
            .collect())
    }

    /// How many oEmbed answers `WP_Embed` stored for each post (`_oembed_<md5>` meta, a cached failure included,
    /// without the `_oembed_time_<md5>` rows).
    pub async fn oembed_cache_counts(&self) -> Result<HashMap<u64, usize>> {
        let sql = format!(
            "SELECT post_id, COUNT(*) FROM {} WHERE meta_key LIKE ? AND meta_key NOT LIKE ? GROUP BY post_id",
            self.prefix.table("postmeta")
        );
        let rows: Vec<(u64, i64)> = sqlx::query_as(AssertSqlSafe(sql))
            .bind("\\_oembed\\_%")
            .bind("\\_oembed\\_time\\_%")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(|(id, count)| (id, usize::try_from(count).unwrap_or(0)))
            .collect())
    }

    /// Whether the database has the table `<prefix><name>` (`blogs` is there on a Multisite network).
    pub async fn has_table(&self, name: &str) -> Result<bool> {
        let table = format!("{}{name}", self.prefix.as_str());
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = ?",
        )
        .bind(table)
        .fetch_one(&self.pool)
        .await?;
        Ok(count > 0)
    }
}
