//! XML sitemaps (`wp-sitemap.xml` and the per-type sitemaps) and `robots.txt`, following
//! `wp-includes/sitemaps/` and `do_robots()`. Since WordPress 7.2 there are no XSL stylesheets.

use crate::Result;
use crate::datetime::SiteTimezone;
use crate::formatting::esc_url;
use crate::query::QueryResult;
use crate::settings::ShowOnFront;
use crate::site::Site;

/// What SimpleXML does to text it is given: `&`, `<` and `>` are escaped.
fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `wp_sitemaps_get_max_urls()`.
const MAX_URLS: u64 = 2000;

#[derive(Debug, PartialEq, Eq)]
pub enum SitemapOutput {
    /// An XML sitemap or index.
    Xml(String),
    /// Disabled, unknown or empty: WordPress answers with its 404 page.
    NotFound,
}

/// A sitemap of one provider (`posts`, `taxonomies`, `users`) and subtype.
struct Entry {
    provider: &'static str,
    subtype: Option<String>,
    pages: u64,
}

impl Site {
    /// `WP_Sitemaps::sitemaps_enabled()`.
    fn sitemaps_enabled(&self) -> bool {
        self.options
            .get("blog_public")
            .is_some_and(|v| v != "0" && !v.is_empty())
            && !self.plugins.disables_core_sitemaps()
    }

    /// `WP_Sitemaps_Provider::get_sitemap_url()`.
    fn sitemap_url(&self, provider: &str, subtype: Option<&str>, page: u64) -> String {
        if !self.uses_pretty_permalinks() {
            let mut url = self.home_url(&format!("/?sitemap={provider}"));
            if let Some(subtype) = subtype {
                url.push_str(&format!("&sitemap-subtype={subtype}"));
            }
            url.push_str(&format!("&paged={page}"));
            return url;
        }
        let mut name = format!("/wp-sitemap-{provider}");
        if let Some(subtype) = subtype {
            name.push_str(&format!("-{subtype}"));
        }
        self.home_url(&format!("{name}-{page}.xml"))
    }

    /// `get_sitemap_url()`: the index for `index`, else the provider's sitemap page.
    pub(crate) fn sitemap_url_for(&self, name: &str, subtype: Option<&str>, page: u64) -> String {
        if name == "index" {
            return if self.uses_pretty_permalinks() {
                self.home_url("/wp-sitemap.xml")
            } else {
                self.home_url("/?sitemap=index")
            };
        }
        self.sitemap_url(name, subtype, page.max(1))
    }

    /// The post types with a sitemap: public and viewable, without attachments.
    fn sitemap_post_types(&self) -> Vec<&str> {
        self.types
            .public_post_types()
            .into_iter()
            .filter(|t| *t != "attachment")
            .collect()
    }

    /// The taxonomies with a sitemap.
    fn sitemap_taxonomies(&self) -> Vec<String> {
        let mut all: Vec<String> = ["category", "post_tag", "post_format"]
            .iter()
            .map(|t| (*t).to_owned())
            .collect();
        all.extend(self.types.taxonomies.iter().map(|t| t.name.clone()));
        all
    }

    /// Authors count with posts of every public type but pages and attachments.
    fn sitemap_author_types(&self) -> Vec<&str> {
        self.types
            .public_post_types()
            .into_iter()
            .filter(|t| !matches!(*t, "attachment" | "page"))
            .collect()
    }

    async fn sitemap_entries(&self) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for post_type in self.sitemap_post_types() {
            let count = self
                .db
                .count_posts(&rustpress_db::PostQuery {
                    post_types: vec![post_type.to_owned()],
                    statuses: vec!["publish".into()],
                    ..Default::default()
                })
                .await?;
            let minimum =
                u64::from(post_type == "page" && self.settings.show_on_front == ShowOnFront::Posts);
            entries.push(Entry {
                provider: "posts",
                subtype: Some(post_type.to_owned()),
                pages: count.div_ceil(MAX_URLS).max(minimum),
            });
        }
        for taxonomy in self.sitemap_taxonomies() {
            let count = self
                .db
                .terms(&taxonomy)
                .await?
                .iter()
                .filter(|t| t.count > 0)
                .count() as u64;
            entries.push(Entry {
                provider: "taxonomies",
                subtype: Some(taxonomy),
                pages: count.div_ceil(MAX_URLS),
            });
        }
        let users = self
            .db
            .count_users_with_published_posts(&self.sitemap_author_types())
            .await?;
        entries.push(Entry {
            provider: "users",
            subtype: None,
            pages: users.div_ceil(MAX_URLS),
        });
        Ok(entries)
    }

    /// The output of a sitemap request (`WP_Sitemaps::render_sitemaps()`).
    pub async fn sitemap(&self, q: &QueryResult) -> Result<SitemapOutput> {
        let sitemap = q.vars.get("sitemap").unwrap_or("");
        if sitemap.is_empty() || !self.sitemaps_enabled() {
            return Ok(SitemapOutput::NotFound);
        }

        if sitemap == "index" {
            let mut body = String::new();
            for entry in self.sitemap_entries().await? {
                for page in 1..=entry.pages {
                    body.push_str(&format!(
                        "<sitemap><loc>{}</loc></sitemap>",
                        xml_text(&self.sitemap_url(entry.provider, entry.subtype.as_deref(), page))
                    ));
                }
            }
            let head = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
            let xml = if body.is_empty() {
                format!(
                    "{head}<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\"/>\n"
                )
            } else {
                format!(
                    "{head}<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">{body}</sitemapindex>\n"
                )
            };
            return Ok(SitemapOutput::Xml(xml));
        }

        let page = q.vars.u64("paged").filter(|p| *p > 0).unwrap_or(1);
        let subtype = q.vars.get("sitemap-subtype").unwrap_or("");
        let urls = match (sitemap, subtype) {
            ("posts", t) if self.sitemap_post_types().contains(&t) => {
                self.post_sitemap_urls(t, page).await?
            }
            ("taxonomies", t) if self.sitemap_taxonomies().iter().any(|x| x == t) => {
                self.taxonomy_sitemap_urls(t, page).await?
            }
            // 7.2: a subtype the provider does not have is a 404; users have none.
            ("users", "") => self.user_sitemap_urls(page).await?,
            _ => Vec::new(),
        };
        if urls.is_empty() {
            return Ok(SitemapOutput::NotFound);
        }
        let mut body = String::new();
        for (loc, lastmod) in urls {
            body.push_str(&format!("<url><loc>{}</loc>", xml_text(&loc)));
            if let Some(lastmod) = lastmod {
                body.push_str(&format!("<lastmod>{}</lastmod>", xml_text(&lastmod)));
            }
            body.push_str("</url>");
        }
        let head = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
        Ok(SitemapOutput::Xml(format!(
            "{head}<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">{body}</urlset>\n"
        )))
    }

    /// `wp_date( DATE_W3C, strtotime( $gmt ) )`.
    fn w3c(&self, gmt: &str) -> Option<String> {
        SiteTimezone::gmt_timestamp(gmt).map(|ts| self.date("Y-m-d\\TH:i:sP", ts))
    }

    async fn post_sitemap_urls(
        &self,
        post_type: &str,
        page: u64,
    ) -> Result<Vec<(String, Option<String>)>> {
        let mut urls = Vec::new();
        if post_type == "page" && page == 1 && self.settings.show_on_front == ShowOnFront::Posts {
            let latest = self
                .db
                .posts(&rustpress_db::PostQuery {
                    post_types: vec!["post".into()],
                    statuses: vec!["publish".into()],
                    limit: Some(self.settings.posts_per_page),
                    ..Default::default()
                })
                .await?;
            let lastmod = latest
                .iter()
                .map(|p| p.post_modified_gmt.clone())
                .max()
                .and_then(|m| self.w3c(&m));
            urls.push((self.home_url("/"), lastmod));
        }
        let posts = self
            .db
            .posts(&rustpress_db::PostQuery {
                post_types: vec![post_type.into()],
                statuses: vec!["publish".into()],
                order_by: rustpress_db::OrderBy::Id,
                order: rustpress_db::Order::Asc,
                limit: Some(MAX_URLS),
                offset: (page - 1).saturating_mul(MAX_URLS),
                ..Default::default()
            })
            .await?;
        for post in posts {
            urls.push((
                self.permalink(&post).await?,
                self.w3c(&post.post_modified_gmt),
            ));
        }
        Ok(urls)
    }

    async fn taxonomy_sitemap_urls(
        &self,
        taxonomy: &str,
        page: u64,
    ) -> Result<Vec<(String, Option<String>)>> {
        let mut terms: Vec<_> = self
            .db
            .terms(taxonomy)
            .await?
            .into_iter()
            .filter(|t| t.count > 0)
            .collect();
        terms.sort_by_key(|t| t.term_id);
        let mut urls = Vec::new();
        for term in terms
            .iter()
            .skip(((page - 1).saturating_mul(MAX_URLS)) as usize)
            .take(MAX_URLS as usize)
        {
            urls.push((self.term_link(term).await?, None));
        }
        Ok(urls)
    }

    async fn user_sitemap_urls(&self, page: u64) -> Result<Vec<(String, Option<String>)>> {
        let users = self
            .db
            .users_with_published_posts(
                &self.sitemap_author_types(),
                MAX_URLS,
                (page - 1).saturating_mul(MAX_URLS),
            )
            .await?;
        Ok(users.iter().map(|u| (self.author_url(u), None)).collect())
    }

    /// `do_robots()`.
    pub fn robots_txt(&self) -> String {
        let admin_path = {
            let siteurl = self
                .settings
                .siteurl
                .split_once("://")
                .map_or(self.settings.siteurl.as_str(), |(_, rest)| rest);
            let path = siteurl.find('/').map_or("", |i| &siteurl[i..]);
            format!("{}/wp-admin/", path.trim_end_matches('/'))
        };
        let mut output =
            format!("User-agent: *\nDisallow: {admin_path}\nAllow: {admin_path}admin-ajax.php\n");
        if self.sitemaps_enabled() {
            output.push_str(&format!(
                "\nSitemap: {}\n",
                esc_url(&self.sitemap_url_for("index", None, 1))
            ));
        }
        self.plugins.robots_txt(self, output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Options;

    fn site(blog_public: &str) -> Site {
        let options = Options::from_pairs([
            ("blog_public", blog_public),
            ("siteurl", "http://example.com/blog"),
            ("home", "http://example.com/blog"),
            ("permalink_structure", "/%postname%/"),
        ]);
        Site::from_parts(
            rustpress_db::Db::connect_lazy("mysql://nobody@127.0.0.1:1/none", "wp_")
                .expect("lazy pool"),
            options,
        )
    }

    #[tokio::test]
    async fn robots_txt_lists_the_sitemap_only_for_public_sites() {
        let public = site("1").robots_txt();
        assert_eq!(
            public,
            "User-agent: *\nDisallow: /blog/wp-admin/\nAllow: /blog/wp-admin/admin-ajax.php\n\nSitemap: http://example.com/blog/wp-sitemap.xml\n"
        );
        assert!(!site("0").robots_txt().contains("Sitemap"));
    }

    #[tokio::test]
    async fn sitemap_urls_follow_the_permalink_setting() {
        let pretty = site("1");
        assert_eq!(
            pretty.sitemap_url("posts", Some("post"), 2),
            "http://example.com/blog/wp-sitemap-posts-post-2.xml"
        );
        assert_eq!(
            pretty.sitemap_url("users", None, 1),
            "http://example.com/blog/wp-sitemap-users-1.xml"
        );
    }
}
