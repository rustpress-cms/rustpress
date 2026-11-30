//! RSS 2.0 and Atom feeds (`feed-rss2.php`, `feed-atom.php` and their comment
//! variants), including the conditional-GET headers `WP::send_headers()` adds.
//!
//! The templates are reproduced literally: PHP prints the text outside
//! `<?php ... ?>` unchanged except for one newline directly after `?>`, which
//! is why the whitespace below looks odd. `tests/golden_feeds.rs` compares the
//! result byte for byte with WordPress.

use rustpress_core::i18n::sprintf;
use std::sync::Arc;

use chrono::NaiveDateTime;
use rustpress_blocks::Env;
use rustpress_blocks::content::{
    comment_text, get_the_content, post_password_required, the_content, the_title_for,
};
use rustpress_core::formatting::{
    convert_chars, ent2ncr, esc_attr, esc_html, esc_url, html_entity_decode, strip_tags,
};

use rustpress_core::{Queried, QueryResult, Site};
use rustpress_db::{Comment, Post};

use crate::Result;
use crate::document::{document_title, wp_version};
use crate::theme::Theme;

pub struct Feed {
    pub content_type: String,
    pub body: String,
    /// `Last-Modified` (`D, d M Y H:i:s GMT`); absent for password protected posts.
    pub last_modified: Option<String>,
    /// The modification time conditional requests are compared with; set even when the response is not cacheable.
    modified_at: String,
    pub etag: String,
    /// Password protected posts and feeds that found nothing get `wp_get_nocache_headers()`.
    pub nocache: bool,
    /// The query is a 404 (`WP::handle_404()`): the feed is sent with that status.
    pub not_found: bool,
    /// Headers plugins add (`do_feed_*`).
    pub headers: Vec<(String, String)>,
}

impl Feed {
    /// The conditional-GET decision of `WP::send_headers()`.
    pub fn not_modified(
        &self,
        if_none_match: Option<&str>,
        if_modified_since: Option<&str>,
    ) -> bool {
        let timestamp = |s: &str| {
            chrono::DateTime::parse_from_rfc2822(s.trim())
                .map(|d| d.timestamp())
                .unwrap_or(0)
        };
        let ours = timestamp(&self.modified_at);
        let client = if_modified_since.map_or(0, timestamp);
        let etag_matches = if_none_match.is_some_and(|e| e == self.etag);
        if if_modified_since.is_some_and(|s| !s.trim().is_empty())
            && if_none_match.is_some_and(|e| !e.is_empty())
        {
            client >= ours && etag_matches
        } else {
            client >= ours || etag_matches
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Rss2,
    Atom,
    /// `feed=rss`: RSS 0.92, posts only.
    Rss092,
    /// `feed=rdf`: RSS 1.0, posts only.
    Rdf,
}

fn parse_gmt(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok()
}

/// `mysql2date( 'D, d M Y H:i:s +0000', $gmt, false )` (also used for `r`).
fn rfc2822(gmt: &str) -> String {
    parse_gmt(gmt)
        .map(|d| d.format("%a, %d %b %Y %H:%M:%S +0000").to_string())
        .unwrap_or_default()
}

/// `Y-m-d\TH:i:s\Z`.
fn atom_date(gmt: &str) -> String {
    parse_gmt(gmt)
        .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

/// `get_bloginfo_rss()` + `bloginfo_rss` filters.
fn bloginfo_rss(value: &str) -> String {
    ent2ncr(&convert_chars(&strip_tags(value)))
}

/// `get_comments_number() || comments_open()`.
fn has_comment_section(site: &Site, q: &QueryResult, post: &Post) -> bool {
    site.comments_number(post, q.viewer.as_ref()) != 0
        || site.comments_open(post, q.viewer.as_ref())
}

/// `get_feed_link( $feed )` and `get_feed_link( 'comments_' . $feed )`.
fn main_feed_link(site: &Site, feed: &str, comments: bool) -> String {
    if site.uses_pretty_permalinks() {
        let suffix = if feed == "rss2" {
            String::new()
        } else {
            format!("/{feed}")
        };
        site.user_trailingslashit(&site.home_url(&format!(
            "{}{}feed{suffix}",
            site.root(),
            if comments { "comments/" } else { "" }
        )))
    } else {
        site.home_url(&format!(
            "?feed={}{feed}",
            if comments { "comments-" } else { "" }
        ))
    }
}

async fn comment_feed_link(site: &Site, post: &Post, feed: Kind) -> Result<String> {
    Ok(site
        .post_comments_feed_link(post, if feed == Kind::Atom { "atom" } else { "rss2" })
        .await?)
}

struct Ctx<'a> {
    site: &'a Site,
    env: Env<'a>,
    kind: Kind,
    version: String,
    wp_root: std::path::PathBuf,
    /// `get_bloginfo_rss( 'url' )`.
    url: String,
}

impl Ctx<'_> {
    fn lang(&self) -> String {
        self.site.language_tag()
    }

    fn title_rss(&self, post: &Post) -> String {
        esc_html(&strip_tags(&ent2ncr(&the_title_for(self.site, post))))
    }

    async fn author(&self, post: &Post) -> Result<Option<rustpress_db::User>> {
        Ok(self.site.db.user(post.post_author).await?)
    }

    /// `get_the_category_rss()` for RSS (`<category>` lines) or Atom (`<category scheme term />`).
    async fn categories(&self, post: &Post) -> Result<String> {
        let mut names: Vec<String> = Vec::new();
        for taxonomy in ["category", "post_tag"] {
            let mut terms = self.site.db.terms_for_post(post.id, Some(taxonomy)).await?;
            terms.sort_by_key(|t| (t.name.to_lowercase(), t.term_id));
            for term in terms {
                let name = match self.kind {
                    Kind::Atom => term.name,
                    _ => convert_chars(&term.name),
                };
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        let mut list = String::new();
        for name in names {
            match self.kind {
                Kind::Atom => list.push_str(&format!(
                    "<category scheme=\"{}\" term=\"{}\" />",
                    esc_attr(&self.url),
                    esc_attr(&name)
                )),
                Kind::Rdf => list.push_str(&format!(
                    "\t\t<dc:subject><![CDATA[{}]]></dc:subject>\n",
                    html_entity_decode(&name)
                )),
                _ => list.push_str(&format!(
                    "\t\t<category><![CDATA[{}]]></category>\n",
                    html_entity_decode(&name)
                )),
            }
        }
        Ok(list)
    }

    /// `get_the_excerpt()` and the `the_excerpt_rss` filters.
    async fn excerpt(&self, post: &Arc<Post>) -> Result<String> {
        let text = rustpress_blocks::excerpt::get_the_excerpt(&self.env, post).await?;
        Ok(self
            .site
            .plugins
            .feed_item(self.site, post, true, convert_chars(&ent2ncr(&text)))
            .await?)
    }
    /// `get_the_content_feed()`.
    async fn content(&self, post: &Arc<Post>) -> Result<String> {
        let raw = get_the_content(&self.env, post, 1, true).await?;
        let content = the_content(&self.env, post, &raw)
            .await?
            .replace("]]>", "]]&gt;");
        // `the_content_feed`: `wp_staticize_emoji()` and `_oembed_filter_feed_content()`.
        let formatting =
            rustpress_core::files::read(&self.wp_root.join("wp-includes").join("formatting.php"))
                .unwrap_or_default();
        let content = rustpress_core::text::staticize_emoji(&content, &formatting);
        let content = rustpress_blocks::embed::filter_feed_content(&content);
        Ok(self
            .site
            .plugins
            .feed_item(self.site, post, false, content)
            .await?)
    }

    fn enclosures(&self, meta: &[rustpress_db::PostMeta], post: &Post) -> String {
        let mut out = String::new();
        if post_password_required(post) {
            return out;
        }
        for m in meta
            .iter()
            .filter(|m| m.meta_key.as_deref() == Some("enclosure"))
        {
            let value = m.meta_value.clone().unwrap_or_default();
            let lines: Vec<&str> = value.split('\n').collect();
            if lines.len() < 3 {
                continue;
            }
            let kind = lines[2].trim().split([' ', '\t']).next().unwrap_or("");
            let length: u64 = lines[1].trim().parse().unwrap_or(0);
            match self.kind {
                Kind::Rss2 | Kind::Rss092 | Kind::Rdf => out.push_str(&format!(
                    "<enclosure url=\"{}\" length=\"{length}\" type=\"{}\" />\n",
                    esc_url(lines[0].trim()),
                    esc_attr(kind)
                )),
                Kind::Atom => out.push_str(&format!(
                    "<link href=\"{}\" rel=\"enclosure\" length=\"{length}\" type=\"{}\" />\n",
                    esc_url(lines[0].trim()),
                    esc_attr(kind)
                )),
            }
        }
        out
    }

    fn generator(&self) -> String {
        match self.kind {
            Kind::Rss2 | Kind::Rss092 | Kind::Rdf => format!(
                "<generator>https://wordpress.org/?v={}</generator>",
                self.version
            ),
            Kind::Atom => format!(
                "<generator uri=\"https://wordpress.org/\" version=\"{}\">WordPress</generator>",
                esc_attr(&self.version)
            ),
        }
    }
}

fn comment_author(site: &Site, c: &Comment) -> String {
    if c.comment_author.is_empty() {
        site.tr("Anonymous")
    } else {
        c.comment_author.clone()
    }
}

/// `get_feed_build_date()`.
async fn build_date(
    site: &Site,
    q: &QueryResult,
    comments: &[Comment],
    comment_feed: bool,
) -> Result<String> {
    // A site-wide comment feed compares the posts its comments belong to.
    let mut times: Vec<String> = Vec::new();
    if comment_feed && !q.flags.is_singular() {
        let mut seen: Vec<u64> = Vec::new();
        for comment in comments {
            if !seen.contains(&comment.comment_post_id) {
                seen.push(comment.comment_post_id);
                if let Some(post) = site.db.post(comment.comment_post_id).await? {
                    times.push(post.post_modified_gmt);
                }
            }
        }
    } else {
        times.extend(q.posts.iter().map(|p| p.post_modified_gmt.clone()));
    }
    if !q.posts.is_empty() || (comment_feed && !comments.is_empty()) {
        if comment_feed {
            times.extend(comments.iter().map(|c| c.comment_date_gmt.clone()));
        }
        if let Some(max) = times.into_iter().max() {
            return Ok(max);
        }
    }
    Ok(site
        .db
        .last_post_modified_gmt(&site.types.public_post_types())
        .await?
        .unwrap_or_default())
}

/// Renders the feed for a request, or `None` for feed types that are not supported.
pub async fn render_feed(
    theme: &Theme,
    site: &Site,
    q: &QueryResult,
    registry: &rustpress_blocks::Registry,
    request_uri: &str,
) -> Result<Option<Feed>> {
    let feed_var = q.vars.get("feed").unwrap_or("feed");
    let kind = match feed_var.trim_start_matches("comments-") {
        "feed" | "rss2" => Kind::Rss2,
        "rss" => Kind::Rss092,
        "rdf" => Kind::Rdf,
        "atom" => Kind::Atom,
        _ => return Ok(None),
    };
    let singular = q.flags.is_singular();
    let comment_feed = q.is_comment_feed();

    let self_url = format!(
        "{}{}",
        site.settings
            .home
            .trim_end_matches('/')
            .split("://")
            .next()
            .map_or(String::new(), |s| format!("{s}://"))
            + site
                .settings
                .home
                .trim_end_matches('/')
                .split("://")
                .nth(1)
                .unwrap_or("")
                .split('/')
                .next()
                .unwrap_or(""),
        request_uri
    );
    let self_url = esc_url(&self_url);
    // Plugins change `get_bloginfo_rss( 'url' )` and add headers on `do_feed_*`.
    let changes = if site.plugins.is_empty() {
        rustpress_core::native::FeedChanges::default()
    } else {
        let services = crate::head::Services::new(theme, site, q, registry);
        let kind_name = match kind {
            Kind::Rss2 => "rss2",
            Kind::Rss092 => "rss",
            Kind::Rdf => "rdf",
            Kind::Atom => "atom",
        };
        site.plugins
            .feed(&rustpress_core::native::FeedContext {
                site,
                query: q,
                services: &services,
                kind: kind_name,
                comments: comment_feed,
            })
            .await?
    };
    let home = bloginfo_rss(
        changes
            .url
            .as_deref()
            .unwrap_or(site.settings.home.trim_end_matches('/')),
    );
    let ctx = Ctx {
        site,
        env: Env::new(site, q, theme, registry),
        kind,
        version: wp_version(&theme.wp_root),
        wp_root: theme.wp_root.clone(),
        url: home.clone(),
    };
    // The feed templates run their `while ( have_posts() )` loop on the main query.
    ctx.env.with_state(|s| s.media.in_main_loop = true);
    let description = bloginfo_rss(&site.settings.blogdescription);
    let lang = ctx.lang();
    // `wp_title_rss()` is `wp_get_document_title()`: plugins filter it with `pre_get_document_title`.
    let plugin_title = if site.plugins.is_empty() {
        None
    } else {
        crate::head::plugin_head(theme, site, q, registry, false, None)
            .await?
            .head
            .title
            .filter(|t| !t.is_empty())
    };
    let title = match plugin_title {
        Some(title) => esc_html(&title),
        None => document_title(site, q).await?,
    };

    let comments: Vec<Comment> = if comment_feed {
        let post_id = if singular {
            q.posts.first().map(|p| p.id)
        } else {
            None
        };
        // A term that does not exist: `get_posts()` has no posts, so the comments of none.
        let unknown_term = !singular
            && q.feed_comments.is_none()
            && (q.flags.is_category || q.flags.is_tag || q.flags.is_tax);
        if (singular && post_id.is_none()) || unknown_term {
            Vec::new()
        } else if let Some(comments) = &q.feed_comments {
            comments.clone()
        } else {
            site.db
                .feed_comments(post_id, site.settings.posts_per_rss)
                .await?
        }
    } else {
        Vec::new()
    };
    let built = build_date(site, q, &comments, comment_feed).await?;
    // The posts of a comment feed that is not about one post are those of the latest comments.
    let posts_of_comments;
    let q = if comment_feed
        && !singular
        && q.feed_comments.is_none()
        && matches!(kind, Kind::Rdf | Kind::Rss092)
    {
        let ids: Vec<u64> = comments.iter().map(|c| c.comment_post_id).collect();
        let posts = if ids.is_empty() {
            Vec::new()
        } else {
            site.db
                .posts(&rustpress_db::PostQuery {
                    ids,
                    statuses: vec!["publish".into()],
                    post_types: site
                        .types
                        .public_post_types()
                        .into_iter()
                        .map(str::to_owned)
                        .collect(),
                    limit: Some(site.settings.posts_per_rss),
                    ..Default::default()
                })
                .await?
        };
        posts_of_comments = QueryResult { posts, ..q.clone() };
        &posts_of_comments
    } else {
        q
    };

    let body = match (kind, comment_feed) {
        (Kind::Rss092, _) => {
            rss092_posts(&ctx, q, &home, &description, &lang, &title, &built).await?
        }
        (Kind::Rdf, _) => rdf_posts(&ctx, q, &home, &description, &title, &built).await?,
        (Kind::Rss2, false) => {
            rss2_posts(
                &ctx,
                q,
                &self_url,
                &home,
                &description,
                &lang,
                &title,
                &built,
            )
            .await?
        }
        (Kind::Atom, false) => {
            atom_posts(
                &ctx,
                q,
                &self_url,
                &home,
                &description,
                &lang,
                &title,
                &built,
            )
            .await?
        }
        (Kind::Rss2, true) => {
            rss2_comments(
                &ctx,
                q,
                &comments,
                &self_url,
                &home,
                &description,
                &title,
                &built,
            )
            .await?
        }
        (Kind::Atom, true) => {
            atom_comments(
                &ctx,
                q,
                &comments,
                &self_url,
                &home,
                &description,
                &lang,
                &title,
                &built,
            )
            .await?
        }
    };

    let (content_type, last_modified, etag, protected) =
        send_headers(site, q, kind, comment_feed).await?;
    let not_found = q.flags.is_404;
    Ok(Some(Feed {
        content_type: content_type.to_owned(),
        body,
        modified_at: last_modified.clone(),
        last_modified: (!protected).then_some(last_modified),
        etag,
        nocache: protected || not_found,
        not_found,
        headers: changes.headers,
    }))
}

/// The headers `WP::send_headers()` sets for a feed: content type, last modified, ETag and whether the
/// feed must not be cached.
async fn send_headers(
    site: &Site,
    q: &QueryResult,
    kind: Kind,
    comment_feed: bool,
) -> Result<(&'static str, String, String, bool)> {
    let with_comments = comment_feed
        || (q
            .vars
            .get("withoutcomments")
            .is_none_or(|v| v.is_empty() || v == "0")
            && [
                "p",
                "name",
                "page_id",
                "pagename",
                "attachment",
                "attachment_id",
            ]
            .iter()
            .any(|k| q.vars.get(k).is_some_and(|v| !v.is_empty() && v != "0")));
    let post_modified = site
        .db
        .last_post_modified_gmt(&site.types.public_post_types())
        .await?
        .unwrap_or_default();
    let newest = if with_comments {
        let comment_modified = site
            .db
            .last_comment_modified_gmt()
            .await?
            .unwrap_or_default();
        if post_modified > comment_modified {
            post_modified
        } else {
            comment_modified
        }
    } else {
        post_modified
    };
    let last_modified = format!(
        "{} GMT",
        parse_gmt(&newest)
            .map(|d| d.format("%a, %d %b %Y %H:%M:%S").to_string())
            .unwrap_or_else(|| chrono::Utc::now()
                .format("%a, %d %b %Y %H:%M:%S")
                .to_string())
    );
    let etag = format!("\"{:x}\"", md5::compute(last_modified.as_bytes()));
    let content_type = match kind {
        Kind::Rss2 | Kind::Rss092 => "application/rss+xml; charset=UTF-8",
        Kind::Atom => "application/atom+xml; charset=UTF-8",
        Kind::Rdf => "application/rdf+xml; charset=UTF-8",
    };
    let nocache =
        q.flags.is_singular() && q.posts.first().is_some_and(|p| !p.post_password.is_empty());
    Ok((content_type, last_modified, etag, nocache))
}

/// The feed headers of a request whose feed is not rendered because it is redirected (`?p=1&feed=rss2`).
pub async fn redirect_headers(site: &Site, q: &QueryResult) -> Result<Option<Feed>> {
    let feed_var = q.vars.get("feed").unwrap_or("feed");
    let kind = match feed_var.trim_start_matches("comments-") {
        "feed" | "rss2" => Kind::Rss2,
        "rss" => Kind::Rss092,
        "rdf" => Kind::Rdf,
        "atom" => Kind::Atom,
        _ => return Ok(None),
    };
    let comment_feed = q.is_comment_feed();
    let (content_type, last_modified, etag, nocache) =
        send_headers(site, q, kind, comment_feed).await?;
    Ok(Some(Feed {
        content_type: content_type.to_owned(),
        body: String::new(),
        modified_at: last_modified.clone(),
        last_modified: (!nocache).then_some(last_modified),
        etag,
        nocache,
        not_found: false,
        headers: Vec::new(),
    }))
}

/// `feed-rss.php`.
async fn rss092_posts(
    c: &Ctx<'_>,
    q: &QueryResult,
    home: &str,
    description: &str,
    lang: &str,
    title: &str,
    built: &str,
) -> Result<String> {
    let mut out = String::new();
    out.push_str(&format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><rss version=\"0.92\">\n<channel>\n\t<title>{title}</title>\n\t<link>{home}</link>\n\t<description>{description}</description>\n\t<lastBuildDate>{}</lastBuildDate>\n\t<docs>http://backend.userland.com/rss092</docs>\n\t<language>{lang}</language>\n\t<!-- generator=\"WordPress/{}\" -->\n\n", rfc2822(built), c.version));
    for post in &q.posts {
        let post = Arc::new(post.clone());
        let permalink = c.site.permalink(&post).await?;
        let excerpt = c.excerpt(&post).await?;
        out.push_str(&format!("\t<item>\n\t\t<title>{}</title>\n\t\t<description><![CDATA[{excerpt}]]></description>\n\t\t<link>{}</link>\n\t\t\t</item>\n", c.title_rss(&post), esc_url(&permalink)));
    }
    out.push_str("</channel>\n</rss>\n");
    Ok(out)
}

/// `feed-rdf.php`.
async fn rdf_posts(
    c: &Ctx<'_>,
    q: &QueryResult,
    home: &str,
    description: &str,
    title: &str,
    built: &str,
) -> Result<String> {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?><rdf:RDF\n\txmlns=\"http://purl.org/rss/1.0/\"\n\txmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\txmlns:admin=\"http://webns.net/mvcb/\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\t>\n");
    out.push_str(&format!("<channel rdf:about=\"{home}\">\n\t<title>{title}</title>\n\t<link>{home}</link>\n\t<description>{description}</description>\n\t<dc:date>{}\t</dc:date>\n\t<sy:updatePeriod>\n\thourly\t</sy:updatePeriod>\n\t<sy:updateFrequency>\n\t1\t</sy:updateFrequency>\n\t<sy:updateBase>2000-01-01T12:00+00:00</sy:updateBase>\n\t<admin:generatorAgent rdf:resource=\"https://wordpress.org/?v={}\" />\n\t<items>\n\t\t<rdf:Seq>\n\t\t", atom_date(built), c.version));
    for post in &q.posts {
        out.push_str(&format!(
            "\t\t\t<rdf:li rdf:resource=\"{}\"/>\n\t\t",
            esc_url(&c.site.permalink(post).await?)
        ));
    }
    out.push_str("\t\t</rdf:Seq>\n\t</items>\n</channel>\n");
    for post in &q.posts {
        let post = Arc::new(post.clone());
        let permalink = esc_url(&c.site.permalink(&post).await?);
        let author = c
            .author(&post)
            .await?
            .map(|u| u.display_name)
            .unwrap_or_default();
        let excerpt = c.excerpt(&post).await?;
        let content = c.content(&post).await?;
        out.push_str(&format!(
            "<item rdf:about=\"{permalink}\">\n\t<title>{}</title>\n\t<link>{permalink}</link>\n\n\t<dc:creator><![CDATA[{author}]]></dc:creator>\n\t<dc:date>{}</dc:date>\n\t{}\n\t\t\t<description><![CDATA[{excerpt}]]></description>\n\t\t<content:encoded><![CDATA[{content}]]></content:encoded>\n\t\n\t</item>\n",
            c.title_rss(&post),
            atom_date(&post.post_date_gmt),
            c.categories(&post).await?
        ));
    }
    out.push_str("</rdf:RDF>\n");
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
async fn rss2_posts(
    c: &Ctx<'_>,
    q: &QueryResult,
    self_url: &str,
    home: &str,
    description: &str,
    lang: &str,
    title: &str,
    built: &str,
) -> Result<String> {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?><rss version=\"2.0\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\txmlns:wfw=\"http://wellformedweb.org/CommentAPI/\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:atom=\"http://www.w3.org/2005/Atom\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\txmlns:slash=\"http://purl.org/rss/1.0/modules/slash/\"\n\t>\n\n<channel>\n");
    out.push_str(&format!("\t<title>{title}</title>\n\t<atom:link href=\"{self_url}\" rel=\"self\" type=\"application/rss+xml\" />\n\t<link>{home}</link>\n\t<description>{description}</description>\n\t<lastBuildDate>{}</lastBuildDate>\n\t<language>{lang}</language>\n\t<sy:updatePeriod>\n\thourly\t</sy:updatePeriod>\n\t<sy:updateFrequency>\n\t1\t</sy:updateFrequency>\n\t", rfc2822(built)));
    out.push_str(&c.generator());
    out.push('\n');
    // `rss2_site_icon()`.
    let icon = crate::embed::site_icon_url(&c.env, 32, "").await?;
    if !icon.is_empty() {
        out.push_str(&format!("\n<image>\n\t<url>{}</url>\n\t<title>{title}</title>\n\t<link>{home}</link>\n\t<width>32</width>\n\t<height>32</height>\n</image> \n", convert_chars(&icon)));
    }
    for post in &q.posts {
        let post = Arc::new(post.clone());
        let permalink = c.site.permalink(&post).await?;
        let comments_section = has_comment_section(c.site, c.env.query, &post);
        let comments_number = c.site.comments_number(&post, c.env.query.viewer.as_ref());
        let meta = c.site.db.post_meta(post.id).await?;
        out.push_str(&format!(
            "\t<item>\n\t\t<title>{}</title>\n\t\t<link>{}</link>\n\t\t",
            c.title_rss(&post),
            esc_url(&permalink)
        ));
        if comments_section {
            let hash = if comments_number != 0 {
                "#comments"
            } else {
                "#respond"
            };
            out.push_str(&format!(
                "\t\t\t<comments>{}</comments>\n\t\t",
                esc_url(&format!("{permalink}{hash}"))
            ));
        }
        let author = c
            .author(&post)
            .await?
            .map(|u| u.display_name)
            .unwrap_or_default();
        out.push_str(&format!(
            "\n\t\t<dc:creator><![CDATA[{author}]]></dc:creator>\n\t\t<pubDate>{}</pubDate>\n\t\t",
            rfc2822(&post.post_date_gmt)
        ));
        out.push_str(&c.categories(&post).await?);
        out.push_str(&format!(
            "\t\t<guid isPermaLink=\"false\">{}</guid>\n\n\t\t",
            esc_url(&post.guid)
        ));
        let excerpt = c.excerpt(&post).await?;
        out.push_str(&format!(
            "\t\t\t<description><![CDATA[{excerpt}]]></description>\n\t\t\t\t\t\t"
        ));
        let content = c.content(&post).await?;
        if content.is_empty() {
            out.push_str(&format!(
                "\t\t\t\t<content:encoded><![CDATA[{excerpt}]]></content:encoded>\n\t\t\t"
            ));
        } else {
            out.push_str(&format!(
                "\t\t\t\t<content:encoded><![CDATA[{content}]]></content:encoded>\n\t\t\t"
            ));
        }
        out.push_str("\t\t\n\t\t");
        if comments_section {
            out.push_str(&format!(
                "\t\t\t<wfw:commentRss>{}</wfw:commentRss>\n\t\t\t<slash:comments>{}</slash:comments>\n\t\t",
                esc_url(&comment_feed_link(c.site, &post, Kind::Rss2).await?),
                comments_number
            ));
        }
        out.push_str("\n\t\t");
        out.push_str(&c.enclosures(&meta, &post));
        out.push_str("\n\t\t\t</item>\n\t");
    }
    out.push_str("</channel>\n</rss>\n");
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
async fn atom_posts(
    c: &Ctx<'_>,
    q: &QueryResult,
    self_url: &str,
    home: &str,
    description: &str,
    lang: &str,
    title: &str,
    built: &str,
) -> Result<String> {
    let atom_id = bloginfo_rss(&main_feed_link(c.site, "atom", false));
    let mut out = String::new();
    out.push_str(&format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><feed\n\txmlns=\"http://www.w3.org/2005/Atom\"\n\txmlns:thr=\"http://purl.org/syndication/thread/1.0\"\n\txml:lang=\"{lang}\"\n\t>\n\t<title type=\"text\">{title}</title>\n\t<subtitle type=\"text\">{description}</subtitle>\n\n\t<updated>{}</updated>\n\n\t<link rel=\"alternate\" type=\"text/html\" href=\"{home}\" />\n\t<id>{atom_id}</id>\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"{self_url}\" />\n\n\t", atom_date(built)));
    out.push_str(&c.generator());
    out.push('\n');
    // `atom_site_icon()`.
    let icon = crate::embed::site_icon_url(&c.env, 32, "").await?;
    if !icon.is_empty() {
        out.push_str(&format!("<icon>{}</icon>\n", convert_chars(&icon)));
    }
    for post in &q.posts {
        let post = Arc::new(post.clone());
        let permalink = c.site.permalink(&post).await?;
        let meta = c.site.db.post_meta(post.id).await?;
        let user = c.author(&post).await?;
        let name = user
            .as_ref()
            .map(|u| u.display_name.clone())
            .unwrap_or_default();
        out.push_str(&format!(
            "\t<entry>\n\t\t<author>\n\t\t\t<name>{name}</name>\n\t\t\t"
        ));
        if let Some(url) = user
            .as_ref()
            .map(|u| u.user_url.clone())
            .filter(|u| !u.is_empty())
        {
            out.push_str(&format!("\t\t\t\t<uri>{url}</uri>\n\t\t\t\t"));
        }
        out.push_str("\t\t</author>\n\n");
        out.push_str(&format!(
            "\t\t<title type=\"html\"><![CDATA[{}]]></title>\n\t\t<link rel=\"alternate\" type=\"text/html\" href=\"{}\" />\n\n\t\t<id>{}</id>\n\t\t<updated>{}</updated>\n\t\t<published>{}</published>\n\t\t",
            c.title_rss(&post),
            esc_url(&permalink),
            esc_url(&post.guid),
            atom_date(&post.post_modified_gmt),
            atom_date(&post.post_date_gmt)
        ));
        out.push_str(&c.categories(&post).await?);
        let excerpt = c.excerpt(&post).await?;
        out.push_str(&format!(
            "\n\t\t<summary type=\"html\"><![CDATA[{excerpt}]]></summary>\n\n\t\t"
        ));
        let content = c.content(&post).await?;
        out.push_str(&format!("\t\t\t<content type=\"html\" xml:base=\"{}\"><![CDATA[{content}]]></content>\n\t\t\n\t\t", esc_url(&permalink)));
        out.push_str(&c.enclosures(&meta, &post));
        if has_comment_section(c.site, c.env.query, &post) {
            let count = c.site.comments_number(&post, c.env.query.viewer.as_ref());
            out.push_str(&format!(
                "\t\t\t<link rel=\"replies\" type=\"text/html\" href=\"{0}#comments\" thr:count=\"{count}\" />\n\t\t\t<link rel=\"replies\" type=\"application/atom+xml\" href=\"{1}\" thr:count=\"{count}\" />\n\t\t\t<thr:total>{count}</thr:total>\n\t\t",
                esc_url(&permalink),
                esc_url(&comment_feed_link(c.site, &post, Kind::Atom).await?)
            ));
        }
        out.push_str("\t</entry>\n\t");
    }
    out.push_str("</feed>\n");
    Ok(out)
}

/// The password form shown in place of protected comments.
async fn protected_form(c: &Ctx<'_>, post: &Post) -> Result<String> {
    Ok(rustpress_blocks::content::password_form(&c.env, post).await?)
}

/// The title of the comment feeds of a search: the site title and `get_search_query()`.
fn search_heading(c: &Ctx<'_>, q: &QueryResult) -> String {
    let name = bloginfo_rss(&c.site.settings.blogname);
    sprintf(
        &ent2ncr(&c.site.tr("Comments for %1$s searching on %2$s")),
        &[&name, &esc_attr(q.vars.get("s").unwrap_or_default())],
    )
}

#[allow(clippy::too_many_arguments)]
async fn rss2_comments(
    c: &Ctx<'_>,
    q: &QueryResult,
    comments: &[Comment],
    self_url: &str,
    home: &str,
    description: &str,
    title: &str,
    built: &str,
) -> Result<String> {
    let singular = q.flags.is_singular();
    let post = if singular {
        q.posts.first().cloned()
    } else {
        None
    };
    // A singular feed whose post was not found has an empty title and link.
    let heading = match &post {
        Some(p) => sprintf(&ent2ncr(&c.site.tr("Comments on: %s")), &[&c.title_rss(p)]),
        None if singular => sprintf(&ent2ncr(&c.site.tr("Comments on: %s")), &[""]),
        None if q.flags.is_search => search_heading(c, q),
        None => sprintf(&ent2ncr(&c.site.tr("Comments for %s")), &[title]),
    };
    let link = match &post {
        Some(p) if q.flags.is_single => esc_url(&c.site.permalink(p).await?),
        // `is_single()` without a post prints an empty `the_permalink_rss()`; a page that was not found the home URL.
        None if q.flags.is_single => String::new(),
        _ => home.to_owned(),
    };
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?><rss version=\"2.0\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:atom=\"http://www.w3.org/2005/Atom\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\t\n\t>\n<channel>\n");
    out.push_str(&format!("\t<title>\n\t{heading}\t</title>\n\t<atom:link href=\"{self_url}\" rel=\"self\" type=\"application/rss+xml\" />\n\t<link>{link}</link>\n\t<description>{description}</description>\n\t<lastBuildDate>{}</lastBuildDate>\n\t<sy:updatePeriod>\n\thourly\t</sy:updatePeriod>\n\t<sy:updateFrequency>\n\t1\t</sy:updateFrequency>\n\t", rfc2822(built)));
    out.push_str(&c.generator());
    out.push('\n');
    for comment in comments {
        let Some(comment_post) = c.site.db.post(comment.comment_post_id).await? else {
            continue;
        };
        let _permalink = ();
        let comment_link =
            esc_url(&rustpress_blocks::comment_pages::comment_link(&c.env, comment, None).await?);
        let author = ent2ncr(&comment_author(c.site, comment));
        let item_title = if singular {
            ent2ncr(&sprintf(&c.site.tr("By: %s"), &[&author]))
        } else {
            ent2ncr(&sprintf(
                &c.site.tr("Comment on %1$s by %2$s"),
                &[&c.title_rss(&comment_post), &author],
            ))
        };
        out.push_str(&format!(
            "\t<item>\n\t\t<title>\n\t\t{item_title}\t\t</title>\n\t\t<link>{comment_link}</link>\n\n\t\t<dc:creator><![CDATA[{author}]]></dc:creator>\n\t\t<pubDate>{}</pubDate>\n\t\t<guid isPermaLink=\"false\">{}</guid>\n\n\t\t",
            rfc2822(&comment.comment_date_gmt),
            esc_url(&format!("{}#comment-{}", comment_post.guid, comment.comment_id))
        ));
        if post_password_required(&comment_post) {
            out.push_str(&format!(
                "\t\t\t<description>{}</description>\n\t\t\t<content:encoded><![CDATA[{}]]></content:encoded>\n\t\t",
                ent2ncr(&c.site.tr("Protected Comments: Please enter your password to view comments.")),
                protected_form(c, &comment_post).await?
            ));
        } else {
            out.push_str(&format!(
                "\t\t\t<description><![CDATA[{}]]></description>\n\t\t\t<content:encoded><![CDATA[{}]]></content:encoded>\n\t\t",
                esc_html(&ent2ncr(&feed_comment_text(c, comment).await?)),
                comment_text(c.site, &feed_comment_text(c, comment).await?)
            ));
        }
        out.push_str("\n\t\t\t</item>\n\t");
    }
    out.push_str("</channel>\n</rss>\n");
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
async fn atom_comments(
    c: &Ctx<'_>,
    q: &QueryResult,
    comments: &[Comment],
    _self_url: &str,
    home: &str,
    description: &str,
    lang: &str,
    title: &str,
    built: &str,
) -> Result<String> {
    let singular = q.flags.is_singular();
    let post = if singular {
        q.posts.first().cloned()
    } else {
        None
    };
    let heading = match &post {
        Some(p) => sprintf(&ent2ncr(&c.site.tr("Comments on %s")), &[&c.title_rss(p)]),
        None if singular => sprintf(&ent2ncr(&c.site.tr("Comments on %s")), &[""]),
        None if q.flags.is_search => search_heading(c, q),
        None => sprintf(&ent2ncr(&c.site.tr("Comments for %s")), &[title]),
    };
    let mut out = String::new();
    out.push_str(&format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?><feed\n\txmlns=\"http://www.w3.org/2005/Atom\"\n\txml:lang=\"{lang}\"\n\txmlns:thr=\"http://purl.org/syndication/thread/1.0\"\n\t>\n\t<title type=\"text\">\n\t{heading}\t</title>\n\t<subtitle type=\"text\">{description}</subtitle>\n\n\t<updated>{}</updated>\n\n",
        atom_date(built)
    ));
    match &post {
        Some(p) => {
            let permalink = c.site.permalink(p).await?;
            let hash = if c.site.comments_number(p, c.env.query.viewer.as_ref()) != 0 {
                "#comments"
            } else {
                "#respond"
            };
            let feed_link = esc_url(&comment_feed_link(c.site, p, Kind::Atom).await?);
            out.push_str(&format!(
                "\t<link rel=\"alternate\" type=\"text/html\" href=\"{}\" />\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"{feed_link}\" />\n\t<id>{feed_link}</id>\n",
                esc_url(&format!("{permalink}{hash}"))
            ));
        }
        // No post: `get_permalink()` is empty and so is its comment feed.
        None if singular => out.push_str(
            "	<link rel=\"alternate\" type=\"text/html\" href=\"#respond\" />
	<link rel=\"self\" type=\"application/atom+xml\" href=\"\" />
	<id></id>
",
        ),
        None if q.flags.is_search => {
            let words = q.vars.get("s").unwrap_or_default();
            let feed_link = crate::head::search_comments_feed_link(c.site, words, "atom");
            out.push_str(&format!(
                "\t<link rel=\"alternate\" type=\"text/html\" href=\"{}?s={}\" />\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"{feed_link}\" />\n\t<id>{feed_link}</id>\n",
                c.site.settings.home.trim_end_matches('/'),
                esc_attr(words)
            ));
        }
        None => {
            let atom_url = bloginfo_rss(&main_feed_link(c.site, "atom", true));
            out.push_str(&format!("\t<link rel=\"alternate\" type=\"text/html\" href=\"{home}\" />\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"{atom_url}\" />\n\t<id>{atom_url}</id>\n"));
        }
    }
    out.push_str(&format!("{}\n", c.generator()));
    for comment in comments {
        let Some(comment_post) = c.site.db.post(comment.comment_post_id).await? else {
            continue;
        };
        let permalink = c.site.permalink(&comment_post).await?;
        let comment_link =
            esc_url(&rustpress_blocks::comment_pages::comment_link(&c.env, comment, None).await?);
        let author = ent2ncr(&comment_author(c.site, comment));
        let item_title = if singular {
            ent2ncr(&sprintf(&c.site.tr("By: %s"), &[&author]))
        } else {
            ent2ncr(&sprintf(
                &c.site.tr("Comment on %1$s by %2$s"),
                &[&c.title_rss(&comment_post), &author],
            ))
        };
        out.push_str(&format!("\t<entry>\n\t\t<title>\n\t\t{item_title}\t\t</title>\n\t\t<link rel=\"alternate\" href=\"{comment_link}\" type=\"text/html\" />\n\n\t\t<author>\n\t\t\t<name>{author}</name>\n\t\t\t"));
        // `get_comment_author_url()`: printed as stored (it was sanitized when it was saved), `http://` alone is empty.
        if !comment.comment_author_url.is_empty() && comment.comment_author_url != "http://" {
            out.push_str(&format!("<uri>{}</uri>", comment.comment_author_url));
        }
        out.push_str(&format!(
            "\n\t\t</author>\n\n\t\t<id>{}</id>\n\t\t<updated>{}</updated>\n\t\t<published>{}</published>\n\n\t\t",
            esc_url(&format!("{}#comment-{}", comment_post.guid, comment.comment_id)),
            atom_date(&comment.comment_date_gmt),
            atom_date(&comment.comment_date_gmt)
        ));
        if post_password_required(&comment_post) {
            out.push_str(&format!("\t\t\t<content type=\"html\" xml:base=\"{comment_link}\"><![CDATA[{}]]></content>\n\t\t", protected_form(c, &comment_post).await?));
        } else {
            out.push_str(&format!("\t\t\t<content type=\"html\" xml:base=\"{comment_link}\"><![CDATA[{}]]></content>\n\t\t", comment_text(c.site, &feed_comment_text(c, comment).await?)));
        }
        out.push_str("\n\t\t");
        if comment.comment_parent == 0 {
            out.push_str(&format!(
                "\t\t\t<thr:in-reply-to ref=\"{}\" href=\"{}\" type=\"text/html\" />\n\t\t\t",
                esc_url(&comment_post.guid),
                esc_url(&permalink)
            ));
        } else if let Some(parent) = c.site.db.comment(comment.comment_parent).await? {
            out.push_str(&format!(
                "\t\t\t<thr:in-reply-to ref=\"{}\" href=\"{}\" type=\"text/html\" />\n\t\t\t",
                esc_url(&format!(
                    "{}#comment-{}",
                    comment_post.guid, parent.comment_id
                )),
                esc_url(
                    &rustpress_blocks::comment_pages::comment_link(&c.env, &parent, None).await?
                )
            ));
        }
        out.push_str("\t</entry>\n\t");
    }
    out.push_str("</feed>\n");
    Ok(out)
}

/// Whether the request is for the queried object of a feed (kept for symmetry with `Queried`).
#[allow(dead_code)]
fn queried_post(q: &QueryResult) -> Option<&Post> {
    match &q.queried {
        Queried::Post(p) => Some(p),
        _ => None,
    }
}

/// `get_comment_text()` in a comment feed: a reply starts with a link to its parent.
async fn feed_comment_text(c: &Ctx<'_>, comment: &rustpress_db::Comment) -> Result<String> {
    let mut text = comment.comment_content.clone();
    if comment.comment_parent != 0
        && let Some(parent) = c.site.db.comment(comment.comment_parent).await?
    {
        let link =
            esc_url(&rustpress_blocks::comment_pages::comment_link(&c.env, &parent, None).await?);
        let name = comment_author(c.site, &parent);
        text = format!(
            "{}\n\n{text}",
            sprintf(
                &ent2ncr(&c.site.tr("In reply to %s.")),
                &[&format!("<a href=\"{link}\">{name}</a>")]
            )
        );
    }
    Ok(text)
}
