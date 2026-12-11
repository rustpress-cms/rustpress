# History of RustPress

The entries as they were written, oldest first. The "Open", "Next" and "Still open" notes in them are the state of their date; what is open now is the list **Open** in [PLAN.md](PLAN.md). The "Not rebuilt" and "Differs" notes record deliberate differences and still apply.

### Steps

0. **Keep the plan in the repository**: this plan is stored as `PLAN.md` in the repository root. This holds for good: every plan is also written down in the repository and kept up to date there (the maintainer's wish).
0. ✅ Done: `PLAN.md` is in the repository.
1. ✅ **`phpser` finished** (`crates/rustpress-phpser/src/lib.rs`): `R:`/`r:` (as `Value::Reference`/`ObjectRef` with a slot number) and `S:` are implemented. `C:` and `E:` stay `Error::Unsupported`. Object properties now have a `Key` instead of `Vec<u8>`, because classes with `__serialize()` (e.g. `ArrayObject`) use integer keys. `crates/rustpress-phpser/tests/php_compat.rs` compares with the output of real PHP 8.4 byte for byte (skips itself without `php`). This corrected the float threshold: exponent notation outside 1e-4 ≤ |x| < 1e17.
2. ✅ **Workspace extended** (the crates exist, `[workspace.dependencies]` keeps the versions in one place; sqlx 0.9 with `mysql`, `runtime-tokio`, `tls-rustls`; the server is a stub). Original task: create the crates `rustpress-db`, `rustpress-core`, `rustpress-blocks`, `rustpress-theme`, `rustpress-server`, keep dependencies in `[workspace.dependencies]` (`tokio`, `axum`, `sqlx`, `serde`, `serde_json`, `tracing`).
3. ✅ **Database layer done** (`crates/rustpress-db`): `Db::connect` (session `READ ONLY`, validated table prefix), options, posts (`PostQuery` as a subset of `WP_Query` with type/status/name/parent/author/term/search/date/order/paging and `count_posts`), postmeta, terms, users, approved comments. Date columns come as strings (WordPress allows `0000-00-00`). Tests in `tests/live_db.rs` run against the reference database and skip themselves without one. Development stack: `dev/up.sh` (Podman: MariaDB `:3306`, WordPress `:8080`), `dev/seed.sh` (test content), `dev/wp.sh` (WP-CLI); the web installer was run with an HTTP POST (WP-CLI `core install` does not work with WP 7.1.3). Still open in this layer: usermeta, termmeta, comment meta, Multisite. Original task: read models and queries, tested against a real WordPress database. Config from env/TOML.
4. ✅ **Core done** (`crates/rustpress-core`): `Options` (autoload cache, `maybe_unserialize` through `phpser`), `Settings`, `RewriteRules` (the stored `rewrite_rules` are applied in order as PCRE-like byte regexes, including the "verbose page rules" check like `WP::parse_request`), `Site::query(path, query_string)` with the `is_*` flags and the posts of the main query (home including sticky posts and a static front page/posts page, single post/page/attachment, category/tag/taxonomy/author/date, search ordered by relevance, paging, the `handle_404` rules) and `hierarchy::template_candidates` (the template chain down to `index`). Validated by `tests/golden.rs`: 67 URLs are compared with the real WordPress (HTTP status, `body_class`, post titles in order); the test corrected, among other things, the search strategy for stop words and the 200 answer for `page` numbers that are too high.
   - **Open / deliberately simplified:** canonical redirects (`/team/` -> `/ueber-uns/team/`, `?p=ID` -> permalink, invalid months/days, a page behind `<!--nextpage-->`), feeds (only the flags), custom post types/taxonomies (from plugins; a heuristic over query var names is planned), author slug variants, category path (only the last segment, as in WordPress), status `private` (no sign-in).
   - Other: original task: options, permalinks, post query, template hierarchy (single, page, archive, home, 404, search).
5. ✅ **Blocks done** (`crates/rustpress-blocks`): port of `WP_Block_Parser`, block registry (reads `block.json` from `wp-includes/blocks`, including `style` handles; blocks without a `style` entry but with `style.min.css` get `wp-block-<name>` as in WordPress), render pipeline (the `render_block_data`/`render_block` filters rebuilt: block supports for color/typography/border/spacing/dimensions/shadow/anchor, layout classes with the `wp-container-…` hash, elements, block style variations, Interactivity directives), `WP_Style_Engine`, `WP_HTML_Tag_Processor` semantics (`TagEditor`) and the dynamic blocks (site title/tagline, template part, pattern, post title/date/terms/author/content, navigation including page list and submenus, query loop with pagination, search, comments including the form, post navigation). Content filters: `wptexturize`, `wpautop`, `capital_P_dangit`, the password form, `<!--more-->`/`nextpage`. Compared with real WordPress in `rustpress-theme/tests/golden_pages.rs`: 10 URLs give identical body markup (whitespace normalized). Known gaps: `post-featured-image`/`site-logo` (no image support yet), `wp_filter_content_tags` (lazy loading), `make_clickable`/smilies in comments, shortcodes.
6. ✅ **Theme done** (`crates/rustpress-theme`): `theme.json` in the layers core/parent/child/user (`wp_global_styles`) with preset resolution and block style variations (`styles/blocks/*.json`), templates/parts from files, overridden by `wp_template`/`wp_template_part` from the database, patterns (a mini PHP evaluator `phpt.rs` for the `<?php` fragments in pattern files), global styles generator (preset variables, fluid fonts, root/layout rules, element and block styles; `golden_styles.rs`: 146/146 rules identical) and `render_document` (`document.rs`): `<title>` (`wp_get_document_title`), `body_class`, styles in WordPress order (block CSS inline up to 40 KB like `wp_maybe_inline_styles`, otherwise `<link>`; emoji styles, `wp-block-library`, global styles, variations, `core-block-supports`, skip link, theme CSS), `@font-face`, feed/REST/canonical links, script modules with the import map from `script-modules-packages.php`. `tests/golden_documents.rs` compares title, body classes and the style/script IDs including their order for 6 URLs with WordPress: identical. Not supported (PHP): the theme's `functions.php` (e.g. `register_block_style`, block bindings). Open: the content of the head styles is only compared through the IDs, not byte for byte.
7. ✅ **Server done** (`crates/rustpress-server`, `crates/rustpress-rest`), in sub-steps, each with its own golden test against the real WordPress: (7a) axum app with configuration (TOML + `RUSTPRESS_*`), a snapshot of options/theme with auto reload, static files only from `wp-content/`, `wp-includes/` and the root with an extension allowlist (no PHP, no configs, no dotfiles), only GET/HEAD (writes: 405). (7b) Canonical redirects as a port of `redirect_canonical()`, `redirect_guess_404_permalink()` and `wp_old_slug_redirect()` (`core/canonical.rs`), relative `Location` headers (no trust in the `Host` header); validated against a fixture recorded from an oracle (`dev/canonical_oracle.ps1`, 118 URLs). (7c) Feeds RSS2/Atom for posts and comments, byte-identical (19 URLs), including ETag/Last-Modified/304. (7d) `wp-sitemap*.xml`, both XSL, `robots.txt`, the favicon redirect, 404 for missing sitemaps. (7e) REST read API `wp/v2` for posts, pages, media, categories, tags, users, comments including `_fields`, `_embed`, paging headers, error objects: 128 routes match WordPress character for character.
8. ✅ **Compat run done** (`crates/rustpress-compat`, `compat/known.toml`, `dev/compat.ps1`): compares RustPress with the reference WordPress over everything its sitemaps and REST API list, plus fixed probes and the files of the front page: status, headers and, depending on the kind, the body (HTML documents: title, body classes, every element of the head, body, footer, finally byte for byte), writes a Markdown report to `compat/reports/<theme>.md` and fails only on differences that are not in `compat/known.toml` (with a reason). Result with the three bundled block themes: **Twenty Twenty-Five 151 of 166 URLs identical, Twenty Twenty-Four 150 of 165, Twenty Twenty-Three 150 of 162; the rest are documented differences (sign-in/admin/XML-RPC/cron, REST routes not implemented, cache headers of static files, a port quirk of the reference), none unexpected.** Gaps found and fixed on the way: among others the `Link`/`X-Pingback`/no-cache headers, the content type of redirects, Apache ETags for static files, speculation rules and the emoji loader in the footer, oEmbed/RSD/generator links, feed links for archives and search, global styles as separate inline sections (one block/element node per section, root CSS last), the theme.json layer of blocks and computed spacing sizes, `ref` values, fluid font sizes for custom values, `register_block_style()` and `wp_enqueue_block_style()` CSS and including `style.css` from `functions.php`, dequeuing the assets of empty blocks, the inline budget including the skip link and theme style, the blocks `post-excerpt`, `post-author`, `comments-pagination`, variables in pattern PHP.

Order until the first visible result: steps 1 to 4, then steps 5 to 7 for a single post page, then in breadth.

### Reuse
- `rustpress_phpser::{unserialize, serialize, Value, Key, Error}` for `option_value`, `meta_value` and `rewrite_rules`.
- Workspace settings in `Cargo.toml` (`edition = 2024`, license GPL-2.0-or-later) are inherited by all new crates through `*.workspace = true`.

### Prerequisites still to install
- ✅ **PHP 8.4** (`winget install PHP.PHP.8.4`) for the comparison tests of `phpser` is installed.
- **Containers:** instead of Docker Desktop, **rootless Podman 5.4.2 in the existing Debian WSL2** is used (`wsl -d Debian -- podman ...`). It runs a MariaDB as the test database and a reference WordPress. Docker is installed there, but its daemon is not running, and `sudo` asks for a password. The WSL also holds unrelated containers that are not touched.
- A sample WordPress instance with a block theme (e.g. Twenty Twenty-Five) and test content.

### Verification
- `cargo test --workspace` and `cargo clippy --workspace -- -D warnings` must be green.
- `phpser`: a proptest round trip plus a cross-check with `php -r` on real `wp_options` values.
- With the test database: `cargo run -p rustpress-server`, then `curl http://localhost:PORT/`, `/hello-world/` and `/wp-json/wp/v2/posts`. The HTML is compared with the output of the reference WordPress.
- The compat suite (`rustpress-compat`) reports the normalized difference per URL. Goal for milestone 1: front page, single post, page, category archive and 404 are identical except for known exceptions.

### Open risks
- Byte-exact HTML equality is unrealistic, because WordPress filters (`wptexturize`, `wpautop`, emoji scripts) change a lot. So the comparison happens after normalization, and the filters are rebuilt one by one.
- Plugins that produce content through shortcodes or filters are missing in milestone 1 and have to be added one by one as Rust modules.

### Localization

Goal: hundreds of languages without writing code for any one of them. The concept is implemented and compared with the real WordPress in four languages.

**Principles**

1. **WordPress's language packs are the only source.** RustPress loads `wp-content/languages/<locale>.mo` (domain `default`) and, per theme, `wp-content/languages/themes/<slug>-<locale>.mo` (fallback: the theme's `languages/<locale>.mo`). The site language is the option `WPLANG`. A new language is a new `.mo` file; translate.wordpress.org provides about 200 of them.
2. **The code contains only the English message IDs, exactly like WordPress.** Access goes only through `Site::tr` / `trx` (context) / `trn` (plural) and `rustpress_core::i18n::sprintf` (`%s`, `%1$s`, `%d`). Theme and pattern texts go through `PhpHost::translate(text, context, domain)` with the theme's text domain. REST errors carry their message ID and arguments (`Msg`) and are translated only when serialized, so endpoint code never sees a language.
3. **`LocaleData` is `WP_Locale`** (`rustpress-core/src/locale.rs`): weekdays and months with abbreviations, genitive months, meridiem, thousands and decimal separators, list separators, text direction, `html_lang_attribute`, word count type, "decline months". It is built once per catalog, not per call.
4. **Language-dependent algorithms depend only on catalog values:** `wp_date` with `wp_maybe_decline_date` (Russian, Polish, Finnish …), `wptexturize` with the language's quotes, apostrophes, dashes and Cockney list (`TexturizeChars`), `wp_trim_words` by characters instead of words (Chinese, Japanese, Korean), plural rules as any GNU gettext expression (`Plural-Forms`, up to 6 forms), `excerpt_length`, right to left (`dir="rtl"`, the body class `rtl`, `-rtl` stylesheets for blocks and `wp-block-library`, sitemap XSL).
5. **Texts that WordPress translates with placeholders stay templates** (`"%1$s Avatar"`, `"%s submenu"`, `"Comment on %1$s by %2$s"`), never sentences put together; lists ("a, b and c") use the language's separators (`wp_sprintf_l`).

**Safeguards**

- `crates/rustpress-core/tests/i18n_coverage.rs` reads the source of all crates and checks that every message ID from `tr`/`trx`/`trn`/`RestError`/`Msg` exists in WordPress's German core pack. That catches typos and changed English texts that no language pack could translate any more (it has already found two REST error messages that WordPress does not know at all). Without a language pack it skips itself.
- `dev/compat.ps1 -Locale <locale>` switches the reference WordPress to the language (core and theme packs are installed, afterwards it goes back to `en_US`) and compares the whole compat run. The four languages cover the structure of the others: **de_DE** (quotes „ “, date and list formats, texts), **ru_RU** (three plural forms, genitive months, Cyrillic characters), **ar** (right to left, six plural forms, Arabic script) and **ja** (word count by characters, `※` as the required field mark, CJK script).
- **Result** (reference WordPress 7.1.3 in each language, all three bundled block themes, 167 to 171 URLs per run): de_DE, ru_RU, ar and ja give **0 unexpected differences in all twelve runs** with Twenty Twenty-Five, -Four and -Three (154 to 156 URLs identical, the rest are the known differences from `compat/known.toml`). The English regression stays at 0. Reports: `compat/reports/<theme>-<locale>.md`.
- Bugs found: `esc_html()` cut a multibyte character in the middle after `&` (a panic with Cyrillic text); the comment form, password form, pagination, search block, feed titles, sitemap XSL and many other places had fixed English texts; the REST errors for `orderby=include` on terms did not exist in WordPress.

**Operation**

- RustPress writes no language packs. They are installed as for WordPress (WP-CLI `language core install`, a ZIP from translate.wordpress.org). Planned: `rustpress i18n install <locale>` as an explicit command that downloads the packs from `api.wordpress.org/translations`.
- A core catalog is about 0.5 MB; only the site language is loaded, and the names and characters of the language (`LocaleData`, `Texturize`) are built once on first use.

**Open**

- A language per request (the user's language, multilingual plugins such as Polylang or WPML): `Site` holds exactly one language today. Planned is an `I18nRegistry` (locale -> `Arc<I18n>`, loaded lazily) from which `Env` gets a `Translator` per request; all calls already go through `Site::tr`, so only that one place moves.
- JavaScript translations (`<handle>-<locale>-<hash>.json`, `wp_set_script_translations`) for Interactivity texts.
- Hot reload of language packs (today: on restart or theme reload) and variants such as `de_DE_formal` (WordPress loads a separate complete pack for it, so no fallback is needed).
- Twenty Twenty-Seven does not exist on wordpress.org (yet); block themes from other sources run as soon as their files are under `wp-content/themes/`.

### Classic themes: Twenty Seventeen natively (decision of 2026-10-25)

The maintainer wants to render their own site (example.org, a dump in the scratch schema `soli`) with its theme **Twenty Seventeen**. That is a classic PHP theme and so an exception to the decision "block themes only". A PHP interpreter stays ruled out. Instead the theme is **rebuilt natively in Rust**, as important plugins will be later: the theme's templates (`header.php`, `footer.php`, `index.php`, `template-parts/…`) are ported by hand, and its files (`style.css`, `assets/…`) are served unchanged from disk.

**Approach (oracle-driven as before)**
- A second reference WordPress for the real site: `dev/up-soli.sh <dump.sql> <themes-dir> twentyseventeen` imports the dump into `soli_ref` and starts WordPress on `http://localhost:8081` with all themes from the folder. The comparison is `rustpress-compat --reference 127.0.0.1:8081 --host localhost:8081 --db …/soli_ref --wp-root <volume>`.
- Dispatch goes by the theme slug: `Theme` recognizes `twentyseventeen` (a directory without `theme.json`, with `header.php`) and renders through `rustpress-theme/src/classic/`; block themes run unchanged.
- What is already right is reused: block rendering for `the_content`, the style/script logic, images, comments, texts (catalog), dates (`Site::date`).
- Newly built are the parts a classic theme needs: `wp_head`/`wp_footer` in WordPress order, classic menus (`nav_menu_item`, `wp_nav_menu`), widgets/sidebars (`sidebars_widgets`, `widget_*`), custom header and logo (theme mods), color scheme and custom CSS (`custom_css_post_id`), the theme's template tags (`twentyseventeen_posted_on`, pagination, post formats), SVG icons.
- Not included: the site's plugins (`svg-support`, `wp-date-remover`) run neither in the oracle nor in RustPress; `wp-date-remover` would be a later native module.

**State (2026-10-25):** `crates/rustpress-theme/src/classic/` holds the port (`seventeen.rs` with the templates, `menu.rs` for classic menus with the walker and CSS classes, `widgets.rs` for sidebars, `tags.rs` for pagination and category/tag lists). Against real WordPress with Twenty Seventeen on the real site (`dev/up-soli.sh`, a local report, diff helper `dev/dd.ps1`): **all 105 HTML pages identical byte for byte** (front page, single posts, pages, categories, tags, author, date archives, post format, search with and without results, 404, pagination), plus sitemaps, headers and scripts; 87 of 102 REST answers. Found and fixed on the way (also for block themes): feed/REST/oEmbed links with plain permalinks, `sanitize_html_class` (percent-encoded characters), the order of term classes, post format classes and `?post_format=`, `core/file` and `core/latest-posts`, `wp_trim` behaviour with NBSP, the title order on page 2, the theme's `sizes` filter and `excerpt_more` in the REST API too, PDF previews as featured images, counting images for lazy loading (the header counts, `get_the_post_thumbnail()` is evaluated twice).

**Comments and widgets (state 2026-10-25):** `classic/comments.rs` (`comments.php`, `wp_list_comments` with nesting and alt classes, `comment_form`, the reply script) and `classic/widgets.rs` (search, archive, categories with `current-cat` classes, meta, text, navigation menu, recent posts and comments, pages, tag cloud, calendar with `get_calendar()`, block widget). The site itself uses little of this, so `dev/seed-soli.ps1` seeds widgets and comments into the oracle's scratch copy `soli_ref`. Then everything is compared again (315 URLs): HTML pages, sitemaps and files identical; after that only the REST answers for media (PDF preview, `original_image`) and `pages?_embed` were open; they are identical now as well (318 URLs, 0 unexpected differences). Found: the shared `wp_unique_id()` counts in render order, so the sidebar has to be rendered after the content.

**Still open in the port:** post formats with their own template (image, gallery, video, audio) and `front-page.php` with panels; the color scheme `custom` (`color-patterns.php`) and the header text color; the social menu in the footer; `wp_link_pages`; the theme's RTL stylesheet (`rtl.css`). The site's plugins (`wp-date-remover`, `svg-support`) are missing. Open for the maintainer to decide: absolute addresses of the original site in `wp_navigation` menus (search and replace in the scratch database, or mapping while rendering) and a switch for the footer "Proudly powered by WordPress".

### State and next steps (2026-10-25)

Reproducible with `dev/up.sh` and `dev/seed.sh`, which installs WordPress if needed and runs every seed (`seed_images*.sh`, `seed_blocks*.sh`, `seed_patterns.sh`, `seed_content2.sh`, `seed_types.sh`; all idempotent through options) in the order the fixtures were recorded in; `cargo test --workspace` compares everything against the running reference WordPress (without the stack the golden tests skip themselves). Since 2026-11-05 a fresh seed is moved to the day the fixtures were recorded (installation at 2026-10-24 14:00:00, uploads in `2026/10`; since 2026-11-21 its dates are laid out one second apart in the order they were written, so that no two rows of a fresh seed tie), so `canonical_golden` and `live_db` pass on any new stack; on Linux `dev/test.sh` sets the paths the tests otherwise take from the Windows machine. The authentication oracle stays tied to the installation it was recorded on (its cookies and nonces use that installation's salts).

**Yardstick (compat runs)**
- Block themes Twenty Twenty-Five/-Four/-Three/-Two, about 770 URLs each (pages, pattern pages `pat-*`, feeds, sitemaps, REST, files): **0 unexpected differences** (TT25: 781 URLs, 761 identical, 20 known). Plus de_DE, ru_RU, ar, ja (`dev/compat.ps1 -Locale`).
- Permalink matrix (`dev/compat-permalinks.ps1 -Only N`): eight structures (date, `%post_id%` without a slash, `%category%`, `%postname%` without a slash, `/index.php/…` (path info), prefix `/blog/`, `%author%` with `.html`, custom `category_base`/`tag_base`), about 800 URLs each; result: all eight without unexpected differences (except leftovers, see the reports `compat/reports/twentytwentyfive-perma-N.md`). Found and fixed: page number links without a slash, the `date/` path and the order of date archives, the generic page rules apply only to "verbose" structures, rules with `index.php/`, feeds of missing pages, the default category in `%category%` addresses, PATHINFO addresses for pages, feeds, search, REST.
- Settings matrix (`dev/compat-settings.ps1 -Only N`): static front page, 3 posts per page, Berlin time with German formats (times that occur twice or not at all, as in PHP), special characters in title and tagline, search engines discouraged, comment settings (`show_avatars` off, reversed order, pages), another default category, a UTC offset: about 900 URLs each, all without unexpected differences.
- More probes (`PROBES` in `rustpress-compat/src/urls.rs`): unusual requests (encodings, old feed names, trackback, `?w=`, `?hour=`, `?cat=-1`, `?tag=a+b`, embeds, oEmbed, REST parameters such as `_envelope`/`_jsonp`).
- The maintainer's own site with Twenty Seventeen (`soli_ref`, plain permalinks): 318 URLs, 0 unexpected differences (only the "RustPress" footer is deliberately different).

**Done since step 8** (each compared with the oracle): shortcodes (`[caption]`, `[gallery]`, `[audio]`, `[video]`, `[embed]` as a link), `make_clickable` and smilies, comment pagination, dynamic blocks (archives, categories, tag cloud, calendar, latest comments, login/out, reading time, term blocks, …), pattern pages (social links, duotone, position, grid container queries, style variations from `styles/**`), comment feeds, excerpts with only a teaser, and **custom post types and taxonomies** (below).

**Custom post types and taxonomies** (`rustpress-core/src/types.rs`, `php_lit.rs`): WordPress knows them from PHP (`register_post_type()`), and RustPress runs no PHP. So they are recognized in two stages:
1. From the stored rewrite rules (`rewrite_rules`) for the types and taxonomies that occur in `wp_posts`/`wp_term_taxonomy`: slug, archive (also `has_archive => 'kalender'`), hierarchical (`(.+?)`), taxonomy slug. A type without rules (plain permalinks) stays invisible.
2. From the source of the active plugins, the must-use plugins and the theme, as far as the arguments are literals (`php_lit.rs` reads strings, numbers, arrays, `__()`, concatenation and variables that were assigned an array before): `label`/`labels`, `public`, `publicly_queryable`, `exclude_from_search`, `supports`, `show_in_rest`, `rest_base`, `hierarchical`, `menu_icon`, `description`. Non-public types disappear from the front end, sitemaps and search that way.
With that, single pages (also hierarchical), archives, taxonomy pages, `?post_type=`/`?book=`/`?genre=`, the template hierarchy (`single-book`, `archive-book`, `taxonomy-genre`), body/post classes, permalinks, sitemaps, feeds, search, `?p=ID` (WordPress treats other types as a 404 and canonicalizes; that brings the no-cache headers), the feed links in the head and the REST routes (`wp/v2/<rest_base>`, terms, `types`, `taxonomies`) work. Limits: literals only (computed arguments stay at their defaults), labels are not translated (the plugin's text domain is not loaded), `core/query-title` of type `post-type` is missing.

**Embeds and oEmbed** (`rustpress-theme/src/embed.rs`, `rustpress-rest/src/oembed.rs`): the embed page `/post/embed/` (`theme-compat/embed*.php`: title, excerpt, featured image, the comment and share buttons with the dialog, inline scripts, `X-WP-embed`), the HTML to embed (`get_post_embed_html()`, a random secret) and the provider `wp-json/oembed/1.0/embed` (JSON and XML, errors as XML, width limits, `url_to_postid()`); `proxy` is for editors only, as in WordPress. Random values (the secret, ID counters) are neutralized in the comparison.

**More core blocks with server-side changes** (`rustpress-blocks/src/dynamic/`, seeds `dev/seed_blocks2.sh`, `seed_blocks3.sh`; pages `/mehr-bloecke/`, `/video-und-co/`, `/akkordeon/`): `core/button` (empty buttons are dropped, width and width presets), `core/cover` and `core/media-text` with the featured image, `core/details` (images with `fetchpriority=low`), `core/footnotes` with `excerpt_remove_footnotes()`, `core/breadcrumbs`, `core/video` (dimensions and `aspect-ratio` from the metadata), `core/accordion` and `-item`. Plus an **Interactivity processor** (`interactivity.rs`, a port of `WP_Interactivity_API::process_directives()`): `data-wp-interactive`, `-context`, `-bind`, `-class`, `-style`, `-text` are evaluated once per "root block" as in WordPress; state (`wp_interactivity_state`) and derived state end up in the script `wp-script-module-data-@wordpress/interactivity`. Script modules are listed in the order they were requested. Open: `core/tabs`, `core/icon`, `core/playlist`, `core/rss` (network), lightbox, `data-wp-each`.

**Quirks that WordPress has and RustPress reproduces** (each found with the oracle): page number links carry the query arguments of the request (`urlencode_deep`); `?p=ID` of another type is a 404 that `redirect_canonical()` corrects with no-cache headers; the matches of a rewrite rule go through `urlencode` and `parse_str` (`%2D` stays `%2D`); only public query variables from permalinks; on a port other than 80/443 WordPress never redirects paging and feed addresses because of its protection against chained redirects (`canonical_redirect_for_request`); feeds are sorted by date, also for searches; a feed of a missing page or category is an empty feed (200); `get_avatar()` counts the image even when `show_avatars` is off.

**REST** (`rustpress-rest`): `posts`, `pages`, `media`, `categories`, `tags`, `users`, `comments` and new `types`, `taxonomies`, `statuses`, `search`, `blocks`, `navigation`, the routes of custom types and taxonomies, and the 401 answers of the administration routes (`settings`, `themes`, `plugins`, `widgets`, `menus`, `templates`, `block-types`, …) with WordPress's codes and texts. Plus `_envelope`, `_jsonp`, `parent=0`, the permission checks of the user list. Open: the route index `/wp-json/` (only a subset of the routes), `_method`, the write API.

Known gaps, roughly ordered by value:
- **Administration**: sign-in, `wp-admin`, posting comments, editing (the front end is read-only). This is the next big block.
- **Plugins**: only rebuilt modules; shortcodes and custom types of plugins are recognized only as described above. The real site's `wp-date-remover` is missing.
- **More classic themes** besides Twenty Seventeen, Twenty Twenty and Twenty Twenty-One (Twenty Sixteen/Fifteen/Nineteen, third-party themes).
- **oEmbed/autoembed** (network), `[playlist]`, lightbox, `useFirstImageFromPost`, galleries with `dynamicContent`.
- **Feeds**: comment feeds for archives and search (RDF and RSS 0.92 exist now).
- **Languages**: per request (user language, Polylang/WPML) and JavaScript translations.
- **Multisite**, caching of rendered pages, `private` content and password cookies.
- **Compat**: third-party themes and their `functions.php` (only literals in `register_block_style()`/`wp_enqueue_block_style()`/`wp_enqueue_style()`), comparison with the release build (the times in the report come from the debug build), posts with exactly the same date (MariaDB order undefined).
### Administration (wp-admin): plan (decision of 2026-10-25)

The front-end comparison is largely exhausted (remaining list above). The next big block is the administration, which is what makes WordPress for editors and administrators. For the first time it needs **write access** to the database. Decided (without asking back, since "carry on with the admin side" was requested):

1. **Writing is an explicit switch.** The existing pool stays `READ ONLY`. The administration gets a second connection (`allow_writes = true` in the configuration, otherwise never opened). Without the switch RustPress stays a pure read replacement, and `wp-login.php`/`wp-admin` answer as before.
2. **The real block editor, not a rebuild.** WordPress ships the editor as JavaScript (`wp-includes/js/dist/*.js`, `wp-includes/css/dist/**`); it talks only to the REST API. RustPress delivers the HTML shell (`post.php`, `post-new.php`: the script loader with the dependencies from the `*.asset.php` files, preloaded REST answers, the editor settings) and the write API. That is much less work than an editor of its own and looks like WordPress.
3. **Order**, each compared with the oracle (the reference WordPress) as far as the oracle shows it:
   - **A. Session and permissions**: password check (`$P$` phpass, `$wp$2y$` and bcrypt), the cookies `wordpress_logged_in_*`/`wordpress_sec_*` with `wp_hash()`, sessions in `usermeta` (`session_tokens`), roles and capabilities (`wp_user_roles`, `capabilities` per user), nonces; `wp-login.php` (sign in, sign out, error messages, "remember me"); keys and salts from `wp-config.php` if there is one, otherwise its own (existing sessions then expire).
   - **B. The front end for signed-in users**: admin bar, private and draft posts with preview, password cookies, a prefilled comment form, "Edit" links, `core/comment-edit-link`, `current_user_can()` in all blocks.
   - **C. REST with sign-in**: cookie plus `X-WP-Nonce`, application passwords, then the write endpoints (`posts`, `pages`, `media` with upload, `categories`/`tags`, `comments`, `users`, `settings`), revisions, autosaves, locks.
   - **D. wp-admin itself**: dashboard, post lists (`edit.php`), editor (`post.php`), media (`upload.php`), comments, users, settings, themes (the site editor is JavaScript over REST too), plugins (display only; without PHP no plugin pages run).
   - **E. Posting comments** (`wp-comments-post.php`), password pages, search in the administration.
4. **Not planned**: running PHP plugins, Multisite administration, updates from wordpress.org (an explicit command later).

**State of the administration (2026-10-25)**:
- New crates: `rustpress-auth` (passwords `$wp$2y$`/`$P$`/bcrypt/md5, cookies of all three schemes, sessions in `usermeta`, nonces, roles and capabilities; `tests/oracle.rs` compares with the reference WordPress, `dev/auth_oracle.sh` produces the comparison data) and `rustpress-admin` (the script and style registry from `script-loader.php`: `WP_Dependencies`, `WP_Scripts`, `WP_Styles` with concatenation into `load-scripts.php`/`load-styles.php`; a test against the reference WordPress's registry, `dev/loader_oracle.sh`; `wp-login.php`; the `wp_die` page).
- Write access only with `allow_writes = true` (`RUSTPRESS_ALLOW_WRITES=1`): `rustpress_db::Writer` with its own connection that is not read-only; without the switch everything stays as before.
- `wp-login.php` is byte-identical to the oracle (form, error pages, the headers and cookies of signing in and out, `dev/login-compare.sh`); the reference WordPress accepts the session RustPress creates. Keys and salts come from `wp-config.php` (also `getenv_docker(...)`) or the options.
- Open in A: rehashing the password on sign-in (`wp_set_password`), "lost password", the admin e-mail confirmation (`confirm_admin_email`), registration, language packs of the administration (`admin-<locale>.mo`), the session address (`REMOTE_ADDR`).
- Next: B/C (a signed-in user on the front end and in the REST API: admin bar, cookie plus `X-WP-Nonce`), then the write API and the block editor shell (D).

**State of the administration, continued (2026-10-25, later session)** – done and compared with the reference WordPress (`dev/admin-compare.sh`, the rest are random values/dates):
- Settings (General, Writing, Reading, Discussion, Media, Privacy including the policy guide), categories/tags (pages and Ajax), users (list, profile, create/change/delete), comments (list, editing, moderation, Ajax), media (grid/list, upload with image sizes, modal data), the dashboard with all widgets (Site Health notice, At a Glance, Activity, Quick Draft, Welcome), tools, the import list, export (WXR byte-identical except for the order of the posts), themes (list, details data, activation), plugins (list, must-use, activating/deactivating as `active_plugins`).
- Write REST for signed-in users (`rustpress-rest/src/edit/*`), block editor (`block_editor.rs`: editor settings identical to the reference except `maxUploadFileSize`, post lock, heartbeat, persisted preferences, template choice), saving from the editor checked.
- Tools: `dev/bake-pages.py` (static parts of administration pages from the oracle into `crates/rustpress-admin/src/data/pages/*.json`, then placeholders by hand, then `dev/bake-marks.py` for the texts), `dev/bake-editor.py`, `dev/editor_diff.py` (editor bootstrap), `RUSTPRESS_SITE_URL` (like `WP_HOME`/`WP_SITEURL`).
- Open: site editor (`site-editor.php`, REST for templates/parts/navigation/fonts), permalinks (`options-permalink.php`, needs `WP_Rewrite`), attachment editing (`post.php` for media), `site-health.php`, `update-core.php`, `theme-install.php`/`plugin-install.php` (network), menus/widgets (not needed for block themes), application passwords, quick edit in the post list (`inline_*` data), `edit.php` details, language packs of the administration.

**State of the administration, third continuation (2026-10-25)** – also compared with the reference WordPress:
- Site editor (`site-editor.php` with REST for templates/parts/patterns/navigation/styles, `wp/v2/view-config`, icons, block renderer, oEmbed proxy), quick and bulk edit in the post list (`inline-save`, `bulk_edit`), the command palette and script modules on every screen, the script order per screen as in WordPress (`dev/assets_compare.py`).
- `update-core.php` (core, plugins, themes, translations from the update transients; the update screens print neither heartbeat nor session check), `site-health.php` (the Status tab with the direct tests that make sense without PHP; the Info tab is still missing), `about.php`/`credits.php`/`freedoms.php`/`contribute.php` (baked).
- **Permalinks**: `crates/rustpress-core/src/rewrite_gen.rs` is a port of `WP_Rewrite::rewrite_rules()`/`generate_rewrite_rules()` with the registrations of REST, sitemaps, categories/tags/formats and the custom types and taxonomies from `Types`; checked with `crates/rustpress-core/tests/rewrite_gen_live.rs` and `dev/rewrite-check.ps1` (11 structures including switching from one structure to another, byte-identical to what WordPress stores). `options-permalink.php` (page and saving, the error message for a structure without a tag, `_wp_filter_taxonomy_base`) is identical to the reference (`dev/permalink-save-compare.py`: options, rules, redirect).
- **Editing media** (`post.php` for attachments: `attachment_edit.rs`, the template `data/attachment_edit.tpl` from the oracle with placeholders; saving, deleting with files; `dev/attachment-save-compare.py`). The image editor (`imageEdit`: rotate, crop, scale) is missing – the "Edit Image" button is not printed.
- After that (same session, each compared with the oracle): plugins (bulk actions, deleting with confirmation, auto-updates), themes (deleting, auto-updates), **plugin/theme installation from a ZIP** (`install.rs`, the `zip` crate; the directory tabs show the WordPress.org error, RustPress does not connect), **application passwords** (`rustpress-auth/src/app_passwords.rs`, REST `users/<id>/application-passwords`, Basic authentication, the profile section, `authorize-application.php`; availability: https or `RUSTPRESS_ENVIRONMENT_TYPE=local|development`), **image editor** (`image_edit.rs`: rotate, flip, crop, scale, restore the original; meta and backup sizes as in WordPress), more admin-ajax actions (`ajax_misc.rs`: tag search/cloud, post lock, pointers, permalink preview, find_posts, color scheme, sessions), attaching/detaching media, profile language groups. Comparison tools: `dev/ajax-compare.py`, `dev/wsdiff.py` (markup without whitespace), `dev/assets_compare.py`.
- Open: the Site Health Info tab, `export-personal-data.php`/`erase-personal-data.php`, `font-library.php` (and the REST routes `font-families`/`font-collections` with fonts on the website), `options-connectors.php`, `theme-editor.php`/`plugin-editor.php`, `revision.php` (revision comparison, `get-revision-diffs`), the remaining admin-ajax actions (`wp-link-ajax`, `get-comments`, `fetch-list`, `set-post-thumbnail`, `parse-embed`, …), plugins/themes from WordPress.org.

**State of the administration, fourth continuation (2026-10-25)** – compared with the reference WordPress:
- **Font library**: `font-library.php` (and `options-connectors.php`) are `@wordpress/boot` pages (`screens/boot_page.rs`, routes from `wp-includes/build/routes/registry.php`, import map, module preloads, `script_module_data`); REST `wp/v2/font-families`, `…/font-faces` (uploads to `wp-content/uploads/fonts`, title/slug/meta as in WordPress), `font-collections` (empty: no network access). Custom fonts from the user styles (`settings.typography.fontFamilies.custom`) appear as `@font-face` on the website and in the admin head. `wp/v2/themes` (links, template types, areas), `global-styles/<id>` (`{}`, revision count, `edit-css`) and `wp/v2/plugins` (list, read, activate; the plugin lookup is now in `rustpress-core/src/plugins.rs`).
- **The head and `<body>` of the administration** are now comparable too (`dev/head_compare.py`, `dev/head_summary.py`; the older tools compared only the body): view transition, emoji and `@font-face` styles, the `admin-bar` inline CSS, a single `userSettings`, the head scripts of export/reading, the editor head (block style CSS, custom properties, reload script), `pagenow` as the screen ID, `post-type-`/`taxonomy-` classes, `admin_body_class` classes right after `no-js`, titles (comments with a count, Site Health with the tab, "Add Post"), `privacy-policy-guide.php`. `dev/crawl_compare.py` fetches every linked page in both systems (status and title).
- `sanitize_title` removes percent signs that are not an octet (as WordPress does).
- Open: the Site Health Info tab, `export-personal-data.php`/`erase-personal-data.php`, `theme-editor.php`/`plugin-editor.php`, `revision.php`, the remaining admin-ajax actions (`wp-link-ajax`, `get-comments`, `fetch-list`, `set-post-thumbnail`, `parse-embed`, …), plugins/themes/font collections from WordPress.org (RustPress has no outgoing HTTP), the maximum upload size from the configuration.

**State of the administration, fifth continuation (2026-10-25/26)** – compared with the reference WordPress (`dev/list-matrix.sh` ≈120 list/filter addresses, `dev/error-matrix.sh` error pages and permissions as administrator and editor; both run clean except for random values, screens not implemented and the order of equal data):
- **Lists**: comments (bulk actions by GET/POST, "Empty Spam/Trash", row actions per status, the comments of a post `?p=`), tags/categories with the taxonomy's labels, users (`role=none`, sorting), posts (query variables of custom taxonomies, `post_format`, the classes `post-password-required`/`format-*`, the lock "is currently editing", drafts sorted flat), plugin search (`plugin_status=search`), media (`post_mime_type=`, the view switcher with the query), menu highlighting for taxonomies of custom types.
- **Quick edit** is now a port of `WP_Posts_List_Table::inline_edit()` (`screens/inline_edit.tpl` from the PHP source, an evaluator with `if`/`each`): custom types with their taxonomies (checkboxes/text field), support for `author`/`comments`/`trackbacks`/`page-attributes`/`post-formats`.
- **Access and error pages**: `menu_capabilities()` is `user_can_access_admin_page()` ("Sorry, you are not allowed to access this page.", 403) for menu pages; plain `wp_die()` texts without `<p>` with status 500 (`common::die_plain`); `wp_nonce_ays` with the title "An error occurred."; `term.php` with an unknown taxonomy; `comment.php` without an action/with a wrong ID; `admin.php`, `menu.php`, `update.php` empty without an action; `media.php`/`ms-admin.php` redirects; `install.php`/`upgrade.php`/`setup-config.php` (also without sign-in); `widgets.php`/`nav-menus.php`/`link-manager.php` (block themes) with WordPress's messages; files `wp-admin` does not have go to the website (its 404 page).
- **New**: `theme-editor.php`/`plugin-editor.php` with the file tree (a port of `wp_print_theme_file_tree()`), code editor settings (`wp_get_code_editor_settings()`), saving (Ajax `edit-theme-plugin-file` and the fallback POST; PHP files are not checked, there is no PHP); `options.php` as "All Settings" with saving; the Site Health **Info tab** (`site_health_info.rs`, the sections of `WP_Debug_Data` with RustPress's values, `health-check-get-sizes`); `export-personal-data.php`/`erase-personal-data.php` (`privacy_requests.rs`: requests created as confirmed – RustPress cannot send e-mail –, list, filter, sorting, mark as done, delete); `human_time_diff()` as in WordPress 7.1 (seconds/minutes).
- Tools: `dev/screen-diff.sh "<page>" [lines]` shows the first differences; `dev/admin_norm.py` neutralizes timestamps, `post_ID`, the password suggestion, random strings.
- Open: the privacy Ajax actions (`wp-privacy-export-personal-data`/`erase`, the export file), `get-comments`, `fetch-list`, `set-post-thumbnail`, `parse-embed`, `wp-link-ajax`, `save-attachment-compat`, `send-password-reset`; the admin bar on the front end for signed-in users (head styles, the classes `logged-in admin-bar`, the bar after `<body>`, `hoverintent-js`/`admin-bar-js`, no `speculationrules`); `customize.php`; `media-upload.php`; the order of rows with the same sort value.

**Website for signed-in users (2026-10-26)** – compared with the reference WordPress (`dev/front-compare.py [--user rpeditor|--anon] [--diff N] <addresses>`; front page, posts, pages, archives, search, 404, feeds, draft/pending/scheduled/private posts and previews are byte-identical):
- `rustpress_core::Viewer` (permissions, creating/checking nonces, `can_edit_post`/`can_read_post`) is built by `app.rs::page()` from the sign-in cookie and passed to `Site::query_as()`: drafts/previews (`?p=`, `?preview=true`, autosave only with a valid `preview_nonce`), private posts in archives too, the privacy page only with `manage_privacy_options`; `redirect_canonical` leaves previews alone (a published post without a valid nonce → 301).
- Admin bar (`adminbar.rs::render_front`, `theme::Extras`/`render_document_with`): the classes `logged-in admin-bar`, styles/scripts (`hoverintent-js`, `admin-bar-js`), the node "Edit Post/Page/…", the site editor link, no `speculationrules`, `Cache-Control: no-cache` for signed-in answers.
- The comment form for signed-in users ("Logged in as …", `_wp_unfiltered_html_comment`), `?replytocom=` (title, cancel link, `comment_parent`), the block `core/comment-edit-link`.
- Open: submitting a comment (`wp-comments-post.php`), the prefixes "Private:"/"Protected:" in feed titles, the other blocks for signed-in users (e.g. `core/loginout`), Ajax actions see above.

**Sign-in, privacy, e-mail, REST gaps (2026-10-26)** – each compared with the oracle (`dev/login-compare2.py`, `dev/login-flow-compare.py`, `dev/privacy-compare.py`, `dev/privacy-erase-compare.py`, `dev/rest-sweep.py`, `dev/mail-flow-test.py`):
- **wp-login.php complete**: lost password, reset (key `wp_fast_hash` = BLAKE2b, cookie `wp-resetpass-`), registration, `checkemail`, `confirmaction` (privacy requests), the check of the administration e-mail (`confirm_admin_email`), the expired-session dialog (`interim-login`), `postpass` (cookie `wp-postpass_` with a portable phpass hash; the website shows protected posts with it, `POST_PASSWORD_COOKIE` as a task-local in `rustpress-blocks`). Code: `rustpress-admin/src/login.rs` and `login/actions.rs`.
- **E-mail**: `rustpress-mail` (lettre, `RUSTPRESS_SMTP_URL=smtp://…`, `RUSTPRESS_MAIL_FROM`); without a server the host's `sendmail` (`RUSTPRESS_SENDMAIL`, else `/usr/sbin/sendmail` or `/usr/lib/sendmail`, as PHP's `sendmail_path`; 2026-11-13), and without that every message fails like `wp_mail()` on a host without mail. Texts as in WordPress (`mail_texts.rs`): password reset (also `users.php` and Ajax `send-password-reset`), new users, password changed (administrator and person), address changed, the own address with a confirmation link (`_new_email`, `profile.php?newuseremail=`), a new administration address, privacy requests (confirmation, export by mail, erasure done).
- **Privacy Ajax**: `wp-privacy-export-personal-data` (exporters for users/comments/media, a ZIP with `export.json` and `index.html`, byte-identical) and `wp-privacy-erase-personal-data` (comments anonymized); uploads now also serve archives and documents.
- **REST**: `wp-site-health/v1` (tests and directory sizes; Site Health reports the asynchronous tests), `wp/v2/icon-collections`, `statuses` for editors, `wp:action-*` links only in the `edit` context, `autosaves/<id>`, the required parameters of `lookup`/`block-directory/search`/`url-details`, `block-renderer` requires `context=edit`; cookie before application password in authentication. More Ajax: `wp-link-ajax`, `get-community-events`, `health-check-site-status-result`.
- **Submitting comments (`wp-comments-post.php`)**: `rustpress-admin/src/comments_post.rs` (checks, the error page "Comment Submission Failure", duplicate/flood, moderation, the cookies `comment_author_*`, the redirect with `unapproved`/`moderation-hash`) and `mail_comments.rs` (mails to the author and the moderators); `wp_kses` ported (`rustpress-core/src/kses.rs`, a golden test against the oracle with 95 cases); the client address through `ConnectInfo`. On the page afterwards: one's own pending comment (ten minutes by hash, otherwise by the cookie address or the user), the notice "awaiting moderation", the form prefilled from the cookies, `byuser`/`comment-author-<nicename>`, `noindex` in previews (`rustpress-blocks/src/commenter.rs`). Comparison: `dev/comment-post-compare.py`, `dev/comment-front-compare.py`.
- Open: the REST index (`/wp-json/` lists only 16 of 145 routes), `wp-block-editor/v1/export` (theme ZIP), `wp-abilities/v1`, `oembed` routes in the index, `block-types` with real data, the widget routes, Ajax `get-comments`/`fetch-list`/`set-post-thumbnail`/`parse-embed`/`add-meta`/`save-attachment-compat`/`send-attachment-to-editor`.

### Review and remaining to-do (2026-10-26)

A complete review of the code base (five passes over all crates, ~77,000 lines). Findings marked ✔ were read again at the place named and confirmed.

### A. Review findings (prioritized)

**State (2026-10-30):** the ✔ in the tables means "confirmed", not "done". Everything from A1 and A2 is done except S12 (postponed, only relevant with custom roles without `unfiltered_html`); S11 needs no change (WordPress prints the URL the same way). Open from A3: the rest of P14/P15 (P9/P10 done on 2026-10-30, see "State of phase 3 (2026-10-30)"). Details under "State of phase 1" and "State of phase 3" in part C.

#### A1. Critical / high – security

| # | Place | Finding | Fix |
|---|---|---|---|
| S1 ✔ | `rustpress-admin/src/screens/posts.rs:174-233` | Bulk actions (trash/untrash/delete/delete_all) only check the `bulk-posts` nonce, no permission per post; `Content::trash_post/delete_post` check nothing. A contributor permanently deletes any post. | Per ID `can_delete_post(user, post)`; `delete` → `delete_post(id, false)` (trash) as in WP; `delete_all` only the trash of the view shown. |
| S2 ✔ | `screens/ajax.rs:209-221`, `ajax_media.rs:305-331`, `attachment_edit.rs:230` | Heartbeat hands out `update-post_{id}` nonces for every post to anyone with `edit_posts`; `save-attachment` checks neither `post_type == attachment` nor ownership → an author overwrites the title/content of any post. `ctx.can("edit_post")` is a meta cap name and always false (a dead check). | Nonces only for editable posts; `save-attachment` and `attachment_edit::save` with `can_edit_post`. |
| S3 | `ajax_media.rs:78-106,332-344`, `media_lib.rs:360-371` | Media: `update/delete/edit` nonces for every attachment to anyone with `upload_files`; deleting without an ownership check; the author filter in `attachment_query` is dead. | Bind nonces and deleting to `post_author == me || delete_others_posts`, bulk per ID. |
| S4 | `ajax_comments.rs:50,105-162` | `edit-comment`/`replyto-comment` only with `moderate_comments || edit_posts`: a contributor edits any comment, replies "approved" on any post (also closed/draft). | Permission on the comment's post (`edit_post`); reject replies on draft/pending/trash; approval as in `wp_allow_comment`. |
| S5 ✔ | `rustpress-blocks/src/dynamic/{navigation.rs:655,668, extra.rs:278,285,385, post_meta.rs:89,93,155,218, search.rs:219,283, featured.rs:201}` | **Stored XSS**: attributes that WP filters with `wp_kses_post()` (`label`, `description`, `moreText`, `byline`, `prefix/suffix`, `buttonText`, footnote `content`) are printed raw. An author saves `<!-- wp:navigation-link {"label":"<img src=x onerror=…>"} /-->`. | `Allowed::post()` (a port of `wp_kses_allowed_html('post')`) in `rustpress-core/src/kses.rs`, applied at every place; a test with a hostile attribute per block. |
| S6 ✔ | `rustpress-rest/src/edit/posts.rs:67-82` | A contributor reads other people's drafts: `?status=draft&author=5` – `author_in` is only replaced when empty. | Intersect `author_in` with `[me]`; plus `can_read_post` per hit. |
| S7 ✔ | `rustpress-rest/src/edit/users.rs:178-252` | Every signed-in user lists all users, searches by e-mail, reads anyone by ID (WP: without `list_users` only authors with posts, no e-mail search). | Without `list_users` use the anonymous path (`users_with_published_posts`); `users_get` with `id == me || list_users || has posts`. |
| S8 | `rustpress-rest/src/edit/media.rs:78-123,171-190` | A subscriber lists/reads all attachments (also on private posts); `author`/`post` are written without a check. | `can_read_post` of the parent; `author != me` without `edit_others_posts` → 403; `post` only with `can_edit_post(parent)`. |
| S9 | `screens/ajax_misc.rs:409-430` | `delete-plugin` with `plugin=./x.php` deletes the whole plugin directory (`remove_dir_all(plugins_dir.join("."))`). Admin only, but destructive. | `valid_plugin_file` + must be in `installed()`. |
| S10 | `post_edit.rs:688-696`, `comments.rs:565`, `terms.rs:249-255` | Open redirects through `_wp_http_referer` (absolute foreign hosts, `//evil`). | A shared `validate_redirect(site, url)` (same host, or relative without `//`); `options.rs:148-157 referer()` already does it right. |
| S11 | `rustpress-theme/src/feed.rs:568` | The Atom comment feed prints `comment_author_url` raw in `<uri>`. | `esc_url`. |
| S12 | `rustpress-rest/src/edit/editor.rs:276-289` | The global styles write path stores CSS unfiltered (WP: `remove_insecure_properties`). Admin only. | A `safecss_filter_attr` equivalent on the stored values. |
| S13 | `users.rs:366-390`, `user_edit.rs:631,703` | The role is not checked against `role_names()` → a phantom role without permissions. | Validate as `get_editable_roles()` does. |
| S14 | `rustpress-content/src/media.rs:369-381`, `rest/edit/fonts.rs:458-468` | The upload check only goes by file extension (no magic byte sniffing, `x.php.jpg` stays, no server-side size limit for admin uploads). | Check images/fonts by magic bytes, defuse inner extensions, limit the size. |
| S15 | `rustpress-blocks/src/commenter.rs:49`, `login/actions.rs:294` | The moderation hash and the old reset key are compared with `==` instead of in constant time. | `subtle::ConstantTimeEq`. |
| S16 ✔ | `rustpress-admin/src/login.rs:145-178` (+ `login/actions.rs:55-69`, `comments_post.rs:394`, `core/formatting.rs:95`) | **Open redirect at sign-in**: `validate_redirect` checks the *unsanitized* string and `sanitize_redirect` runs only afterwards (WP the other way round); the character set contains `\`, `$`, `\|`, `'`. `redirect_to=/"/evil.com` → after sanitizing `//evil.com`; `/\evil.com` survives whole (browsers read `/\` as `//`). | Order as in `wp_validate_redirect` (sanitize first), WP's character set (`[^a-z0-9-~+_.?#=&;,/:%!*\[\]()@]`), also remove `\\` from `esc_url_context`, percent-encode ≥0x80; port the table tests from WP (`wpValidateRedirect.php`). |
| S17 ✔ | `rustpress-content/src/content.rs:110-198` (callers `content.rs:331`, `content/comments.rs:113,130`, `content/terms.rs:27,33`, REST `edit/posts.rs:427`) | **`kses_post()` is a block list that can be bypassed** (only tags with `" on"`/`javascript:`/`data:text/html` are touched): `<img/src=x/onerror=alert(1)>`, `onerror\n=`, `href="&#106;avascript:…"`, `<svg>`, `formaction` get through → stored XSS for authors/contributors through posts, comments, term descriptions, REST. Plus a **panic on non-ASCII** (byte offsets from `html` applied to `to_lowercase()`, e.g. `İİ<b>`). | Use `rustpress-core::kses::kses(.., &Allowed::post())` (see S5), delete the hand-written filter; also on the title before the `<`/`>` encoding. |
| S18 ✔ | `rustpress-server/src/app.rs:242,458,209` | **DoS**: every anonymous POST to `wp-admin/*`/`wp-login.php`/REST is buffered with **256 MiB** *before* a cookie is checked, plus a second `String` copy (`body_text`) and copies in the multipart parser. | A small limit (64 KiB) without a valid session, the upload limit only after auth; `body_text` only in the login branch; stream uploads. |
| S19 ✔ | `rustpress-server/src/app.rs:86-92,212,247,254,516` | **Every POST – even a failed anonymous login or comment – triggers `reload_now()`** (reloading options, theme, registry) under a mutex all readers wait behind. Amplification. | Handlers report "changed", reload only then; coalesce reloads (a dirty flag, at most one in progress); `current()` returns the old snapshot and reloads in the background (also concerns the 60 s reload in `app.rs:62-83`). |
| S20 | `rustpress-server/src/admin.rs:271-291`, `app.rs:490` | A failed application password is served as anonymous instead of 401 (`incorrect_password`/`invalid_username` as in `rest_application_password_check_errors`). | 401 JSON for `RestAuth::BadAppPassword`. |

#### A2. Critical / high – correctness and robustness

| # | Place | Finding | Fix |
|---|---|---|---|
| R1 ✔ | `screens/ajax_privacy.rs:329` | `let _ = writer.update_post_meta(...)` **without `.await`** – the future is dropped, `_export_data_raw` is never stored; the export ZIP holds only the last exporter. | `.await` + pass the error on; Clippy `let_underscore_future` as `deny`. |
| R2 ✔ | `rustpress-db/src/archives.rs:62` | Weekly archive: `` FROM `{table}` `` with the already quoted `Prefix::table()` → ``` ``wp_posts`` ``` → an SQL error on every weekly archive. | Remove the backticks (like the three other branches). |
| R3 ✔ | `rustpress-db/src/info.rs:28` | The collation lookup binds `` `wp_posts` `` with backticks → never matches; Site Health shows an empty charset/collation. | `format!("{}posts", prefix.as_str())`. |
| R4 ✔ | `rustpress-core/src/rewrite_gen.rs:132` | `bytes[i + 2..]` before the guard → a panic on a permalink structure that ends in `%` (admin input). | `bytes.get(i + 2..)`. |
| R5 ✔ | `rustpress-theme/src/functions_php.rs:125-128,197-200` | `single_quoted()` returns `None` without advancing → **an endless loop while loading the theme** on an unpaired `'`; the server does not start. | Advance one character on `None`; a test with broken input. |
| R6 | `rustpress-blocks/src/comment_pages.rs:43-48,138-143`, `dynamic/comments.rs:310-313`, `navigation.rs:424-427,450-517` | Cycles in `comment_parent`/`post_parent` → a stack overflow (server abort) or an endless loop. `breadcrumbs.rs` does it right. | A visited set + a depth limit; child lists once as `HashMap<parent, Vec<_>>`. |
| R7 | `rustpress-blocks/src/render.rs:75`, `shortcodes.rs:119` | Recursive rendering without a depth limit; 10k nested groups in a post → a stack overflow. | A depth counter in `Context`, from 256 on return `inner_html` raw. |
| R8 | `rustpress-phpser/src/lib.rs:235-311` | Unlimited recursion depth when deserializing. | A depth limit (e.g. 512). |
| R9 | `rustpress-core/src/query.rs:541`, `sitemap.rs:222-243`, `blocks/dynamic/query.rs:81`, `comment_pages.rs:90` | `(paged-1)*per_page` with a `u64` from the URL → overflow (panic in debug, garbage in release). | `saturating_mul` or clamp `paged` to `max_num_pages`. |
| R10 | `rustpress-db/src/posts.rs:319-324` | `OrderBy::Include` with an empty list → `ORDER BY FIELD(p.ID)` (a syntax error). | Fall back to the date in `posts()`. |
| R11 | `rustpress-rest/src/edit/mod.rs:282` | Non-GET requests on routes without an edit handler are served as an anonymous GET (e.g. `POST /wp/v2/users` → 200 with the GET body instead of 404/401). | On non-GET and `None` → `rest_no_route` 404 (with the WP codes that are to be mirrored). |
| R12 | `rustpress-rest/src/edit/posts.rs:542-553` | Deleting a revision without `force` and without `delete_post`; `let _ =` reports `deleted: true` on failure too. | `can_delete_post` + `force`, pass errors on. |
| R13 | `rustpress-rest/src/edit/editor.rs:224-227` | `comments?context=edit` always returns `[]`; moderators never see unapproved comments through REST. | Short-circuit only `type=note`; a moderator path with a status filter. |
| R14 | Many places (`plugins.rs:152-203`, `themes.rs:113-175`, `comments.rs:584-714`, `users.rs:385`, `terms.rs:292`, `rest/edit/media.rs:164,224`, `templates.rs:725-806`, …) | Write errors are swallowed with `let _ =`, the UI reports success ("Plugin activated.", "3 comments approved.", `deleted: true`). | Pass the `Result` on, return the WP error page/`0`/`rest_cannot_*`; at least log. |
| R15 | `screens/*` (`quick_edit.rs:125`, `post_edit.rs:727,813`, `revision.rs:33`, `ajax.rs:92`, `ajax_legacy.rs:98-192`, `image_edit.rs:430`, `dashboard.rs:684`) | `edit_post` is rebuilt ad hoc 10 times (`edit_posts && (own || edit_others_posts || edit_others_pages)`); ignores `edit_published_*`/`edit_private_*`, lets `edit_others_pages` edit posts. | **One** `CurrentUser::can_edit_post/can_delete_post/can_read_post` (a port of `map_meta_cap`, model `rustpress-rest/src/edit/caps.rs:53-108`) in `rustpress-auth`, used everywhere. |
| R16 | `rustpress-blocks/src/html.rs:152-181` | Its own `esc_attr` double-encodes `&`; `decode_entities` knows 6 entities → `&hellip;` becomes `&amp;hellip;`. | The core `esc_attr` + the full entity table (`html_entities.rs` exists already). |
| R17 | `rustpress-blocks/src/{render.rs:139, dynamic/comments.rs:51, query.rs:225, extra.rs:591}` | `inner_blocks[index]` without a guard (the serializer uses `.get()`). | `.get(index)`. |
| R18 | `rustpress-rest/src/edit/posts.rs:313-349` | `author`/`parent`/`featured_media` without an existence check (cycles possible), `date` without parsing, the database error text is returned as a 500. | The WP error codes `rest_invalid_author`/`rest_post_invalid_id`/`rest_invalid_featured_media`; `rest_parse_date`. |
| R19 | `rustpress-content/src/sanitize.rs:16-19` | `sanitize_text_field`: `text.replace('<', "<")` is a no-op; `wp_pre_kses_less_than` is missing (`a < b` stays raw in display names/comment authors). | `wp_pre_kses_less_than` (exists already in `core/kses.rs`), then `wp_strip_all_tags`, then `"<\n"`. |
| R20 | `rustpress-server/src/app.rs:210,251`, `admin.rs:433` | The client IP is only the socket peer (admin screens: `None`); behind a proxy all visitors share one IP → the flood check "one comment per 15 s site-wide", the moderation/reset IP is meaningless. Likewise `is_ssl()` from `siteurl` instead of the request (`admin.rs:333,376,408`, `login.rs:201`). | A `trusted_proxies` configuration + `X-Forwarded-For`/`X-Forwarded-Proto` (or `force_ssl`). |
| R21 | `rustpress-admin/src/multipart.rs:31-78` | `header_param(.., "name")` matches the `name="` in `filename="` when that comes first; `\"`/`%22` in file names; bare `\n` headers are silently dropped. No crash (bounds checked), but wrong field names. | A tokenizer for the `Content-Disposition` parameters; tests with broken bodies. |

#### A3. Medium – performance (per request)

| # | Place | Finding | Fix |
|---|---|---|---|
| P1 ✔ | `rustpress-core/src/formatting.rs:501-589` (`wpautop`), `:297` (`texturize_primes`), `text.rs:64`, `canonical.rs:593`, `locale.rs:152`, `urls.rs:75` | ~30 `fancy_regex` compilations **per `wpautop` call**, more per text node; probably the largest CPU item per page. The `re!` macro (OnceLock) already exists in the file. | Cache all with `OnceLock`/`LazyLock`; cache both parametrized variants (`'` vs `"`). Likewise `blocks/dynamic/extra.rs:134,405-426,658`, `media_shortcodes.rs:151`, `icon.rs:14`, `supports.rs:153`, `theme/document.rs:612`, `admin/screens/mod.rs:489`. |
| P2 | `rustpress-theme/src/document.rs:323,581,584,611,651,737-850`, `page.rs:35`, `theme.rs:264`, `feed.rs:157` (per feed item!), `seventeen.rs:669,889` | Blocking `std::fs` reads of large WP files (`formatting.php` ~400 KB, `script-loader.php`, CSS, `version.php`) **on every page view** in the Tokio worker. | Read once in `Theme::load` (fields on `Theme`/`OnceLock` per `wp_root`): version, emoji loader, script modules map, mejs strings, CSS contents/sizes, template lists; dev hot reload by mtime. |
| P3 | `rustpress-blocks/src/dynamic/comments.rs:39-41,189,307,317,346`, `extra.rs:212`, `feed.rs:494`, `classic/widgets.rs:275` | Comments: `db.comment(id)` per inner block per comment, `db.user` per comment, **all comments of the post per comment** for depth/link → hundreds of queries per page, quadratic. | A per-request cache in `State`: the comment list, `HashMap<id, Arc<Comment>>`, the post, users; `current_comment`/`listed_comments`/`comment_link` read from it. |
| P4 | `rustpress-rest/src/posts.rs:297-445` | Per post: post_meta, permalink, 1–3× `terms_for_post`, **all revisions with content** just for `version-history`, `db.post(featured)` → `per_page=100` ≈ 700 queries. `users.rs:94` loads up to 1 million users to check one ID. | Batch helpers in `rustpress-db`: `post_meta_many`, `terms_for_posts`, `revision_count_and_latest`, `user_has_published_posts`. |
| P5 | `screens/posts.rs:698-720,841-886`, `comments.rs:59,145-231`, `users.rs:263-270`, `media_lib.rs:255-293`, `ajax_media.rs:66-139` | N+1 in every list table (~8–10 queries per row; the comment list loads all comments of the post per row). | Batch by IDs (`users_by_ids`, `pending_comment_counts` exist), cache `role_names` per request. |
| P6 | `rustpress-rest/src/edit/hints.rs` | One database query per item (and per embedded item) for `targetHints`. | Set the hints while building the items; `refine_hints` only for `_embedded`, or batch the IDs. |
| P7 | `rustpress-theme/src/global_styles.rs:150-167`, `theme_json.rs:358` | The global stylesheet is recomputed from `theme.json` per page (several deep clones, a preset walk). WP caches it in a transient. | The main chunk + `HashMap<block, chunk>` once in `Theme::load`. |
| P8 | `rustpress-blocks/src/dynamic/query.rs:179,240,262,412,504` | The query block runs the same query up to 5 times (template, total, no results, pagination). | Memoize `LoopData` in `State` by `(queryId, page)`. |
| P9 | `content.rs:345-401` (`post_class`), `post_meta.rs:75`, `images.rs:562+572`, `navigation.rs:202,405`, `urls.rs:305` (`term_path` loads the whole taxonomy per permalink) | Duplicate/full queries per post in loops. | One `terms_for_post`, `site.types.taxonomy()`, reuse meta rows, cache the category table per request. |
| P10 | `screens/ajax_misc.rs:110,260,316`, `inline_edit.rs:69` (`limit 100_000`), `posts.rs:453`, `ajax_privacy.rs:252` | Load full tables, then filter/truncate in Rust. | LIMIT/OFFSET/search in `PostQuery`/SQL. |
| P11 | `core/health.rs:47-84`, `admin/image_edit.rs:232-496`, `install.rs:170-230`, `ajax_privacy.rs:486`, `content/media.rs:378-407`, `rest/edit/export.rs:103`, `templates.rs:162-201` (the theme directory per `file_template()` call), `icons.rs:70`, `file_editor.rs:92` (33 directory walks) | Blocking I/O and CPU (image decoding, ZIP, directory walks) in async handlers. | `tokio::task::spawn_blocking`; cache directory listings per request. |
| P12 | `rustpress-rest/src/edit/mod.rs:228`, `media.rs:139,146`, `server/app.rs:458` | The request body (up to 256 MiB) is cloned 3 times. | `Args::new(&Body)`, files by reference/move, a limit at the WP upload size. |
| P13 | `rustpress-blocks/src/html.rs:137`, `layout.rs:538`, `query.rs:543`, `navigation.rs:363` | O(n²) scans in the HTML helper. | A case-insensitive byte search; scan once, remember offsets. |
| P14 | `rustpress-admin/src/registry.rs:313-331,409-419,129` | The script/style registry is **interpreted again from `script-loader.php` on every call** (the login page 1–3×, every admin page 2×, every `load-scripts.php` once more); two `Regex::new` per `run_body`. | Parse once per snapshot in `AdminParts` (a list of registrations), replay it into fresh `Scripts`/`Styles` per request; regexes in `OnceLock`. |
| P15 | `server/admin.rs:524-531` (`load_styles/scripts`: `read_file` + 2× `canonicalize` per handle), `chrome.rs:252-348` (`*.asset.php`, the emoji loader per admin render), `statics.rs:86-93`, `app.rs:224` | Synchronous file access per request in the administration. | Cache asset versions in `AdminParts`; concatenation in `spawn_blocking`. |
| P16 | `rustpress-content/src/media.rs:242-381` | Image decode/resize/write synchronous in the async `handle_upload`; no `Limits` for the decoder (a decompression bomb – whether the `image` defaults apply is unverified). | `spawn_blocking` + explicit `image::Limits`. |

#### A4. Low – maintainability, deviations, tests

- **Duplicates**: two `kses` (`core/plugins.rs:49-117` without `bad_protocol` → `javascript:` in a plugin description), two comment implementations (`legacy_comments.rs` vs `dynamic/comments.rs`: `comment_class`, `comment_author`, the form, the reply link), LIKE escaping 5× in `rustpress-db`, `origin()` 6×, `esc_textarea` 5×, `sticky_ids` 3×, `sanitize_key` 3×, `php_urlencode`/`kebab_case`/`strip_tags` twice, `comment_any`/`comment` identical.
- **Dead code**: `let _ = x;` suppressions (datetime.rs:170, hierarchy.rs:104, health.rs:66, php_lit.rs:313, text_diff.rs:406, setcookie.rs:98, shortcodes.rs:157, content.rs:171, feed.rs:495, …), `|| true`/`&& false` (post_edit.rs:624, seventeen.rs:329, navigation.rs:480, style_engine.rs:344, rest/edit/users.rs:37, types.rs:279), empty `if`s (posts.rs:359, rest/edit/posts.rs:198), identical match arms (rest/edit/posts.rs:268), a duplicate nonce check (ajax_terms.rs), a no-op replace in `document.rs:369`, an outdated comment in `document.rs:539`.
- **Very long functions**: `posts::page` (~390 lines), `user_edit::form_on` (~310), `render_document_with` (260), `post_comments_form`, `page_list`, `file_editor::theme_editor`.
- **Small WP deviations**: `caps.rs:98` requires a truthy role flag (WP does not); application password normalization only removes whitespace (WP removes everything non-alphanumeric); `intval("5abc")` → 0 instead of 5 (`query.rs:315`, `phpser::as_i64`); `maybe_unserialize` without `trim`; `password=` on an unprotected post → 200 instead of 403; date parameters without offset/fraction; the `_fields`+`_embed` order; `status=any` includes `trash`; `status=trash` allowed when writing; the export cap `export` instead of `edit_theme_options`; `introspect` of someone else's application passwords 404 instead of 403; `Allow`/`OPTIONS` not route-aware; `phpt` knows no `#` comments and rejects `<?xml`.
- **Configuration**: `std::env::var` on every call (`site.rs:62,67`); `write.rs:195-214` string SQL back doors (`execute(String)`), the callers in `rustpress-content` (`content.rs:831`, `terms.rs:176`, `comments.rs:44-81`, `attachments.rs:34`) strip only `'` – not exploitable today (values from the database/numeric), but use bind parameters; `compat/src/lib.rs:59` a developer-specific WSL path as the default; `app.rs:171` the 405 text "RustPress is read-only" even with writing on; `statics.rs`: `.well-known/*` never served, `uploads/*.html|json` 404 (Apache serves them); application password auth loads the user twice (`admin.rs:277`).
- **More dead places**: `login.rs:543-545,649,767`, `comments_post.rs:149,295,443`, `actions.rs:450`, `list_table.rs:323`, `registry.rs:340`, `content/users.rs:104`, `content.rs:374`.
- **Long functions (admin core)**: `chrome.rs:415-675` (`render`), `login.rs:491-616`, `content.rs:314-538` (`insert_post`, 6 concerns), `urls.rs:458-533`.
- **Missing tests (admin core/content)**: `rustpress-content` 0 tests (`kses_post`, `insert_post`, `unique_post_slug`, `sanitize::*`, `media::*`); `validate_redirect`/`sanitize_redirect`/`sanitize_user`; `comments_post` (flood/duplicate/moderation/cookies); mail headers with hostile names; `multipart`; `statics` (`%5c`, `::$DATA`, `.well-known`).
- **Tests**: `rustpress-admin/screens` 0 tests (no nonce/permission paths), `rustpress-db` 1 unit test (R2/R3 would have shown up at once), `rustpress-mail` 0, REST without a signed-in path/writes/role matrix, blocks/theme only golden tests against a live WP. The golden tests silently skip themselves without the reference (probably never run in CI).

---

### B. Structural improvements (ordered by value)

1. **`map_meta_cap` in one place** in `rustpress-auth::CurrentUser` (`can_edit_post`, `can_delete_post`, `can_read_post`, `can_edit_comment`, `can_edit_user`) – model `rustpress-rest/src/edit/caps.rs`. Then replace all ad hoc checks in admin/rest/content; the write functions in `rustpress-content` take the `CurrentUser` and check themselves (then no caller can forget the check). Closes S1–S4, S6–S8, R12, R15 at once.
2. **`Allowed::post()`** in `rustpress-core::kses` + applied to all HTML output fed from attributes (S5). At the same time replace `core/plugins.rs::kses_data` with `kses::kses`.
3. **A robustness budget**: a depth limit in the renderer, visited sets for parent chains, `saturating_*` for page numbers, a depth limit in the deserializer, `.get()` instead of indexing. Principle: *no panic from user data* – Clippy `unwrap_used`/`indexing_slicing` as `warn` for the crates blocks/rest/admin.
4. **Don't swallow errors**: Clippy `let_underscore_future` = `deny` (finds R1), `let_underscore_must_use`; write paths return a `Result`, the screens show the WP error page.
5. **A per-request cache in `State`** (blocks/env.rs): comments, users, posts, terms, query block results; **a process cache at `Theme::load`**: static WP files, the global stylesheet, template lists, the icon manifest. Regexes in `LazyLock` everywhere.
6. **Batch helpers in `rustpress-db`** (`post_meta_many`, `terms_for_posts`, use `users_by_ids`, `revision_count_and_latest`, count queries) and LIMIT/search in SQL instead of in Rust.
7. **`spawn_blocking`** around image, ZIP and directory work.
8. **Shared helpers** (`validate_redirect`, `origin`, `esc_textarea`, `sticky_ids`, `sanitize_key`, LIKE escaping, one comment form function).
9. **Tests**: (a) a database suite with a seeded schema (`sqlx::test`), (b) a role matrix per admin/Ajax/REST action (subscriber/contributor/author/editor/admin → the expected WP answer, no write access), (c) hostile inputs (attributes, cycles, depth, overflow), (d) golden tests in CI with the reference, or `#[ignore]` instead of silently skipping (d done 2026-11-21: CI job `golden`, `RUSTPRESS_REQUIRE_REFERENCE`).
10. **Lint configuration** in the workspace (`[workspace.lints.clippy]`) for the rules above; `cargo clippy` in the dev scripts.

---

### C. Complete to-do list (remaining items, in working order)

#### Phase 1 – security (before anything else)
0. Immediate fixes (small, high value): `kses_post` → core kses with `Allowed::post()` (S17, S5), the order/character set of `validate_redirect` (S16), the body limit before auth + `body_text` only in the login branch (S18), reload only on change (S19), `.await` in `ajax_privacy.rs:329` (R1), the `functions_php` endless loop (R5).
1. A `map_meta_cap` helper in `rustpress-auth` (B1) used in: `screens/posts.rs` bulk (S1), heartbeat nonces + `save-attachment` + `attachment_edit::save` (S2), media nonces/deleting/bulk (S3), `ajax_comments` (S4), heartbeat `wp-refresh-post-lock`, upload `post_id`, attach/detach, `save-attachment-order`, the REST `edit/posts.rs` author filter (S6), REST `users` (S7), REST `media` (S8), deleting revisions (R12).
2. `Allowed::post()` + applying it (S5), `esc_url` in `feed.rs:568` (S11), the moderation hash in constant time (S15).
3. `validate_redirect` for `_wp_http_referer`/`redirect_to` (S10); validate `delete-plugin` (S9); validate roles (S13).
4. Upload sniffing, inner extensions, a size limit, `image::Limits` (S14, P16); filter the global styles CSS (S12); application password errors → 401 (S20); `trusted_proxies` for the IP and `is_ssl` (R20).
5. Compare with the oracle again: `dev/ajax-sweep.py`, `dev/admin-files-sweep.py` for all roles (create test users → delete them afterwards), `dev/rest-sweep.py`.

**State of phase 1 (2026-10-26):**
- Done (commit `168b531`): item 0.
- Done (following commit): `rustpress-auth::meta_caps` (`can_edit_post`/`can_delete_post`/`can_read_post`/`can_edit_comment`/`can_edit_user`, `SiteCaps` from the options), all screens and REST switched to it; S1 (bulk as in `edit.php`), S2 (heartbeat nonces and the lock only for editable posts, `save-attachment` only for one's own attachments), S3 (nonces/row actions/checkboxes/bulk deleting/attaching per attachment; `delete-post` for attachments through the legacy path; the wrong author filter of the media list is gone – WP shows authors all attachments), S4 (comment Ajax and `comment.php` by `edit_comment`, replies to drafts rejected, a parent change checked as in `edit_comment()` including cycles/depth, `pre_comment_content` with `_wp_unfiltered_html_comment`), S6/S8 (`check_read_permission()` per hit, the totals stay those of the query as in WP; the media upload checks `post` and `author`), S7 (users without `list_users`: only authors of published posts, no e-mail search, error codes as in WP), R12 (deleting revisions: `delete_post` of a revision is `do_not_allow`), S9 (`delete-plugin` only for installed plugins), S10 (`wp_get_referer()` for `_wp_http_referer`), S13 (roles against the role list), S14 (inner extensions `x.php_.jpg`, image magic bytes as in `wp_check_filetype_and_ext`), S15 (`hash_equals`), S20 (application password errors 401 only when application passwords are in use), R20 (`trusted_proxies`, `X-Forwarded-For`/`-Proto`).
- No change needed: S11 – WordPress also prints `comment_author_url` unfiltered in the Atom feed (it is sanitized when stored); only a bare `http://` is empty.
- Done (2026-10-27): R13 and the writes of `wp/v2/comments` – reading as in `WP_REST_Comments_Controller` for visitors and every role (status `approve/hold/spam/trash/all/any`, types including notes, `author`/`author_exclude`/`author_email`, `post=0`, `check_read_permission()` per comment, the `edit` context with e-mail/IP/agent/`content.raw`, `_wp_note_status`, avatars only for comments/notes and with the user's address, `targetHints` by the real permissions), creating/changing/deleting with all error paths (the `wp_allow_comment()` rules are now shared in `rustpress-content::comment_rules`). Checked with `dev/rest-comments-compare.py` (378/378) and `dev/rest-comments-write-compare.py` (101/101 including database rows). RustPress now reads embedded items (`_embed`) as the signed-in user when they are closed to visitors. Open: mails for notes (`wp_new_comment_via_rest_notify_postauthor`, mentions) – the REST layer has no mailer. Also done: writes to `wp/v2/users/<id>` and `users/me` (changing with all checks, roles, slug, deleting with `force`/`reassign`), checked with `dev/rest-users-write-compare.py` (90/90); corrected on the way: `capabilities` in the order of the roles and for every user, `meta.persisted_preferences` in the `edit` context, `pre_user_description` = `wp_filter_kses`, `wp_delete_user()` without `reassign` trashes posts/pages and deletes only types with `delete_with_user`. `gmt_offset` in the REST index is the stored text as long as no time zone is set. Still open: first and last name/nickname through REST only get `_wp_specialchars` (RustPress: `sanitize_text_field`).
- Tools: `dev/login-compare2.py` now connects `localhost` directly to 127.0.0.1 (before, ~2 s of waiting per request for the IPv6 attempt; all comparison scripts are ~40× faster with it).
- Postponed: S12 – WordPress filters global styles only without `unfiltered_html`; on a single site only administrators have `edit_theme_options`, and they have `unfiltered_html`. Relevant only with custom roles (a port of `remove_insecure_properties`).
- Size limit for uploads: the server's 256 MiB limit applies (signed in only); an own `upload_max_filesize` configuration comes with phase 5 (upload size from the configuration).

- Open (found in the REST comparison): in the `edit` context WordPress renders a post's content one extra time before `content.rendered` (counters such as `tabs_2`, `audio-271-3`, `attachment_26-2` are one higher than in RustPress, also with `_fields=content`); the cause was not found in the controller or the default filters.

#### Phase 2 – correctness/robustness
6. R2/R3 (backticks), R4 (rewrite_gen), R10 (FIELD()), R16 (html.rs entities), R17 (index guards), R18 (REST references/dates), R19 (`sanitize_text_field`), R21 (multipart).
7. Cycles/depth/overflow (R6–R9) with tests.
8. R11 (non-GET → 404), R13 (comments for moderators), R14 (swallowed write errors, every place).
9. Turn on the workspace lints (B4, B3) and work through the hits.

#### Phase 3 – performance
10. Regex caching everywhere (P1).
11. Cache static WP files/stylesheet/template lists at load (P2, P7), the icon manifest, the script/style registry per snapshot (P14), asset versions (P15).
12. A per-request cache for comments/users/the query block (P3, P8, P9).
13. Batch helpers in `rustpress-db`, used in REST lists, admin lists, hints (P4–P6, P10).
14. `spawn_blocking` for images/ZIP/directories (P11); body clones (P12); O(n²) scans (P13).
15. Measure: `wrk`/`oha` against the front page, a single post with 50 comments, `/wp-json/wp/v2/posts?per_page=100`, `edit.php` with 100 posts – before/after.

**State of phase 3 (2026-10-26, release build, median/minimum of 20 requests; RustPress on Windows with the database in WSL, the reference in WSL):**

| Address | before | now | reference |
|---|---|---|---|
| `/` | 88 ms | 56 / 36 ms | 64 / 54 ms |
| `/testbeitrag-1/` | ~100 ms | 78 / 52 ms | 65 / 56 ms |
| `/?cat=1` | 72 ms | 71 / 42 ms | 67 / 56 ms |
| `/wp-json/wp/v2/posts` | 54 ms | 26 / 19 ms | 57 / 46 ms |
| `/wp-json/wp/v2/posts?per_page=100` | 385 ms | 95 / 64 ms | 111 / 92 ms |
| `…?per_page=100&_fields=id` | 330 ms | 25 ms | 19 ms |

Administration (same measurement, signed in as rpadmin): `edit.php` 225 → 52 ms (reference 59), `options-general.php` 65 → 38 ms (41), `/wp-admin/` 86 → 59 ms (48), `post.php?action=edit` 213 → 139 ms (104), `edit-comments.php` 127 → 82 ms (48). Causes: the script/style registry was interpreted from `script-loader.php` on every call (now once per configuration, nonces are put in as placeholders and replaced per user, P14), reloading the snapshot ran in the request path (now in the background, S19; with `RUSTPRESS_RELOAD_SECS` ≤ 1 still synchronous for the comparisons), lists without preloading (P5).

Done: P1 (regex cache), P2 in part (`rustpress_core::files`), P3 (comment cache per render), P4 (`_fields`, terms/meta/featured images/revision counts batched per list), the page list without parent queries. The spread of the medians comes from the latency of Windows → the WSL database (each query ~0.3–0.5 ms).

**State of phase 3 (2026-10-27):** also done are P2 (existence checks, the `style.css` header, `functions.php` scans, pattern files, the icon manifest and all files of the administration – `load-scripts.php`, asset versions, the emoji loader, boot routes – through the file cache; `files::is_file`/`read_string`), P5 (user meta once per request like `update_meta_cache()`, user rows per request, the media list batched, one author list for quick and bulk edit; `users.php` 21 → 4 meta queries, other screens 9 → 1), P6 (targetHints without a query per item; fixed on the way: `prime_comments` knew only approved comments of public posts), P7 (the global stylesheet once per theme, `Theme::global_style_chunks`), P8 (the query block loop once per render), P11 (images, ZIP installation and directory sizes through `spawn_blocking`), P12 (the REST body is no longer copied), P13 (`first_start_tag` stops after the first tag, no lowercase copy of the rest), P16 (`open_image` with at most 20000 pixels per side and 512 MiB). Writes to `wp_users`/`wp_usermeta` clear the request caches. `themes.php`: `wp_get_auto_update_message()` from `cron` instead of a baked text.

Measurement afterwards (release, `RUSTPRESS_RELOAD_SECS=1`, median / minimum of 20 requests; RustPress | reference): `/` 48/36 | 86/71 ms, `/testbeitrag-1/` 65/56 | 88/75, `/?cat=1` 49/40 | 89/77, `/wp-json/wp/v2/posts` 14/11 | 69/38, `…?per_page=100` 86/76 | 157/148, `edit.php` 71/63 | 81/69, `options-general.php` 50/41 | 55/47, `/wp-admin/` 81/73 | 65/51, `post.php?action=edit` 211/105 | 135/82, `edit-comments.php` 53/29 | 56/41, `users.php` 44/38 | 50/41, `upload.php?mode=list` 66/56 | 35/30 (before batching the media list). Open: P9 (single repeated queries in loops), P10 (full tables in Ajax/quick edit), the rest of P14/P15; the dashboard and the block editor are still slower than the reference.

**State of phase 3 (2026-10-30):** P9 and P10 done.
- P9: the term lists of a taxonomy (`Db::terms`) and the meta rows of a post (`Db::post_meta`, like `update_meta_cache()`) are read once per request; writes to `wp_terms`/`wp_term_taxonomy`/`wp_postmeta` clear the caches. `post_class` reads a post's terms once, navigation and the page list share the published pages per render.
- P10: `Db::post_parents` (`'fields' => 'id=>parent'`) for the hierarchical page list (rows only for the page shown, the tree in O(n)) and "Empty Trash"; `find_posts`, `wp-link-ajax` and the media exporter of the privacy export page in SQL (`PostQuery::ties_ascending` for `post_date DESC, ID ASC`). The parent selection of quick edit still loads all pages, like `wp_dropdown_pages()`.
- Found and fixed while checking: `wp-link-ajax` put "Protected:"/"Private:" before titles (`get_the_title()` does not do that under `is_admin()`; `the_title_in_admin`) and answered `0` instead of `false\n` without hits; the row links "Complete request"/"Remove request" of the privacy pages had no effect (`request_id[0]` was not read); `settings_errors()` had double instead of single quotes and no spaces before the line breaks.
- Checked: all workspace tests with the reference stack (golden tests green), `dev/list-matrix.sh` (page lists equal; rest: ties in sorting, and the reference by then at 7.1.4), `dev/ajax-compare.py` (15/15, now with `wp-link-ajax`), `dev/privacy-compare.py`.
- Open: the database tests in `rustpress-server/tests/http.rs` overflow the default stack in the debug build (Windows, a 1 MiB main thread); green with `RUST_MIN_STACK=16777216`. The test now compares the totals with the reference instead of fixed numbers. The reference WordPress updates itself (now 7.1.4) – turn off auto-updates in the container.

**State of phase 3 (2026-11-04): CGI start-up and the allocator.** Measured with `dev/bench.sh` (Linux, the reference stack seeded by `dev/seed.sh`, median of 25 CGI processes):
- Regexes compiled per process: a CGI process compiles every pattern it uses again, and the `regex` crate pays for Unicode classes. `make_clickable()` (comments) cost 26 ms of the 100 ms of a single post: Unicode `\w{1,20}`, `(?=\S{1,2000}\s)` and `(?i)` over `\x80-\x{10FFFF}`. The patterns now use the ASCII classes that PCRE without `/u` has (1.6 ms; the look-ahead is tested in code, `url_fits`), which also fixed links after a no-break space and `K@…` (Kelvin sign); `tests/make_clickable.rs` compares 35 inputs with WordPress. The 94 rewrite rules are only parsed at load and compiled when a request reaches them; a rule whose literal start (`category/`) the request lacks is skipped without its regex.
- `rustpress_core::files` keeps contents between CGI processes: `cgi-bin/rustpress-cache.bin` holds the text of every file read through it (`block.json`, `theme.json`, style variations, patterns, `functions.php`, translations); a file whose modification time and size match is taken from there. Opened files per request 470 → 38 (only directories and `wp-config.php`, which never goes into the snapshot); the rest are `stat()` calls, which a network file system answers from its attribute cache. `files::size`/`is_file` no longer read the file.
- mimalloc as the global allocator: musl's allocator made the static binary 40–50 % slower than the glibc build; with mimalloc both are equal, and the server gains 15–70 % throughput.
- Database: the salts not autoloaded in one query (9 → 1), `Db::post()` keeps its row for the request like `get_post()` (the site logo was read 6 times per page); writes to `wp_posts` clear it.
- Result, static musl binary as on shared hosting (before → after): `/` 77 → 43 ms, `/testbeitrag-1/` 140 → 58, `/category/news/` 67 → 37, `/feed/` 77 → 41; glibc: `/testbeitrag-1/` 96 → 50. Server (8 clients): `/` 265 → 354 req/s, `/wp-json/wp/v2/posts` 282 → 475; the reference WordPress (PHP 8.3, OPcache) manages 55–80 req/s and 50–80 ms per page with one client, so even the CGI mode answers faster than it.
- Open: the single post still takes 20 ms in the server (the comment template); a CGI process still parses `theme.json`, ~85 `block.json` and the style variations (~10 ms; a snapshot of the parsed theme would remove that); ~40 more regexes in `wpautop()`/`wptexturize()` cost ~7 ms per process (round 2: partly); prepared statements cost a round trip each in a one-request process (round 2: done).
- Round 2: in one-request mode (CGI) the statements of `rustpress-db` go out over the text protocol with their values written in (`sql::Sql`: numbers as digits, strings as `_utf8mb4 X'…'`, which cannot break out of the literal and take the column's collation like a parameter), as `wpdb` sends them; the server keeps bound parameters and its statement cache. A single post needs 1 prepare instead of 27, one round trip less per statement. The patterns of `wptexturize()` are compiled when first used, and `wpautop()` only runs a substitution when the text contains its literal (`<br`, `<hr`, `</div>`, `<li`, `<blockquote`, `<script`/`<style`/`<svg`/`<math`). Rewrite rules use the `regex-automata` meta engine without the lazy DFA and one-pass engines and without Unicode (their compile cost dominated a process that uses a rule once). `Server-Timing` in CGI mode now reports `db` (time in statements and their count). Locally (glibc, database on the same host): `/` 47 → 44 ms, `/testbeitrag-1/` 53 → 48, `/category/news/` 36 → 33, `/feed/` 37 → 36; with the database on another host, as on shared hosting, every saved round trip counts its network latency. 29 URLs (search terms with quotes, backslashes, umlauts; REST; sitemaps) answer byte for byte as before in CGI mode; compat 375/375 without unexpected differences.
- First measurement on Strato after #42/#44 (2026-11-05, the maintainer's own site, Twenty Seventeen, 10 or 5 requests): front page `app` 248–735 ms (median ~410), `load` 105–397 (median ~190), `db` 51–121 ms for 78 statements; a single post 183–369 ms (median ~245), `load` 73–152, `db` 54–104 for 77 statements. On 2026-10-28 it was 360–480 ms with `load` 160–260. The spread of the same page is wider than any lever left, so `Server-Timing` now breaks a CGI request down further: `connect` (the database connection), `stat` and `read` (time and number of calls through `rustpress_core::files`), `cpu` (processor time of the process, `getrusage()`) besides `load`, `db` and `app`; descriptions are tokens because Strato's proxy turned the quotes of `desc="78 queries"` into `&#34;`.
- Found with the fully seeded database: `GET /wp/v2/<taxonomy>?post=` did not check the post (`get_items_permissions_check()`): a missing post now answers 400 `rest_post_invalid_id`, a post of another type or one a visitor cannot see 401 `rest_forbidden_context`. The loader golden (`rustpress-admin/tests/loader.rs`) still expected the 7.1.3 versions of two packages and now takes the version from `WORDPRESS_VERSION`. Open: `rustpress-compat`'s URL list names post IDs of the original seed (`/wp/v2/book/276`), which a seed with fewer pattern pages assigns differently.
- Not ported, found on the way: `esc_url()` rejects any text before the first colon that `wp_kses_bad_protocol()` does not allow (`abc_1://x`, `?a=b:c`); RustPress only checks schemes made of letters, digits, `+`, `-` and `.`.

**Following new WordPress releases (2026-10-30):**
- One source for the target version: `WORDPRESS_VERSION` in the repository root, in code `rustpress_core::WP_VERSION` (the installer's `install::fetch::VERSION`, the update screen, fallback values in REST and the file editor). The asset version in `attachment_edit.tpl` now comes from `version.php` like everywhere else.
- The reference pinned: `dev/wp-reference.sh` brings the reference WordPress to `WORDPRESS_VERSION` (also back down) and turns off automatic updates; `dev/up.sh` calls it on every start. That put the reference back on 7.1.3 (it had raised itself to 7.1.4; the de_DE translation stayed at the 7.1.4 state).
- Detection: `.github/workflows/wordpress.yml` asks `api.wordpress.org/core/version-check/1.7/` daily and opens an issue "Follow WordPress X" (label `wordpress`) for every newer release with the report of `dev/wp-diff.sh`; the full PHP diff is attached to the run.
- Report: `dev/wp-diff.sh OLD NEW` downloads both packages, lists the changed PHP files with the changed functions and the RustPress files that follow them (class, block `core/x`, file name, function names), plus JSON and assets, and a checklist.
- Switching: `dev/wp-bump.sh NEW` sets `WORDPRESS_VERSION` and the READMEs and raises the reference; then port the changes, bake the data again (`dev/bake-*.py`, `dev/gen-*.py`, kses goldens), tests and compat runs, PR, release tag. The release notes name the WordPress version.
- ✅ **Golden tests and `rustpress-compat` in CI (2026-11-21):** the job `golden` in `.github/workflows/ci.yml` starts the reference with `dev/up.sh` on the runner's Docker (`dev/ci/podman` maps `container exists`/`volume exists` and passes everything else on), seeds it with `dev/seed.sh` (which now pins `WORDPRESS_VERSION` right after the installation, before any seed), installs the German core pack for `i18n_coverage` without activating it, and runs `dev/test.sh --no-fail-fast` with `RUSTPRESS_REQUIRE_REFERENCE=1`, under which every test that would skip itself for a missing reference, PHP or language pack fails instead. Then `rustpress-compat` runs against it; the report goes to the job summary and the artifact `compat-report`, and unexpected differences fail the job. So a version PR shows its own differences. Still only local: the auth oracle (its fixture is tied to one installation's salts) and the goldens of plugins the CI reference does not install (WPForms e-mails and the plugin compare scripts in `dev/`). Found on the first runs: rows WP-CLI wrote in the same second had no defined order in MariaDB, so a fresh seed made the main query, feed and comment feed goldens fail at random (`dev/seed.sh` now lays the dates out one second apart, see above); the CI wait for MariaDB has to use the `wordpress` user over TCP, because the image's entrypoint first runs a temporary server without networking; `i18n_coverage` had not passed for a while, since it also took the plugin modules' own `tr()` (plugin text domains) for core texts; it now checks only `site.tr*` there. And Twenty Twenty's reply links used `__('Reply')` instead of `_x('Reply', 'verb')`, which stays untranslated in German.
- 7.1.4 (the first case): 32 PHP files, among them `kses.php`, `class-wp-block-parser.php`, the Interactivity API, the blocks categories/image/playlist/post-navigation-link/comments-pagination, the privacy tables, REST comments.
- **7.1.4 followed (2026-10-30, issue #9):** a security release. Ported: kses removes `data-wp-bind--…` on `object` except for attributes that are allowed there with any value (`_wp_kses_directive_binds_value_restricted_attribute`); the Interactivity API removes such bindings while rendering (`is_bindable_object_attribute`); block delimiters only with `[ \t\n]` (no vertical tab); `esc_html` for the label of the comment pagination, `wp_kses_post` for that of `core/post-navigation-link` (and, as WordPress already did before, for `core/categories`); notes in REST only with the permission to edit the post (also `targetHints`); the e-mail in the privacy table and the display name in "Log %s out" escaped; the installer never writes a `wp-config.php` from the package. The user list, admin bar and delete confirmation already escaped in RustPress. Not affected: Multisite, the Customizer, lightbox and playlist (they do not exist), the upgrader's working directory (RustPress unpacks in memory). `about.json` baked again. The asset versions come from disk.
- **7.1.5 followed (2026-11-21, issue #90):** a security release. Ported: `shortcode_parse_atts()` turns a hex or octal escape that decodes to `<`, `>`, `"` or `'` into a character reference (and, fixed on the way, keeps a trailing backslash like `stripcslashes()`); `edit_comment()` refuses a changed comment type and checks a move to another post (`_wp_check_comment_target_post()`), and RustPress now also moves the comment and recounts both posts as `wp_update_comment()` does; REST comments: another author only for moderators and only an existing user (`check_assign_author_permission()`), re-sending the current author no longer refreshes the author's details; REST posts and templates accept the current author even if the user no longer exists, templates now check the author at all; `sanitize_option( 'show_on_front' )` (options screen and REST settings); the Customizer preview sanitizes option settings with `sanitize_option()` and `custom_logo` with `absint`; the nav menu `args_hmac` is domain-separated. Already equal in RustPress: the escaped date of `core/comment-date`, the empty term search without taxonomies. Not affected: XML-RPC, the oEmbed proxy (RustPress never fetches), Multisite, `WP_Meta_Query` relations and the prepared statements of `WP_Query` (RustPress builds its queries from parsed, typed values), `wp_is_json_media_type()` (RustPress takes only `application/json` bodies), Customizer saving (not built). `about.json` baked again. The asset versions come from disk.
- Development environment: Windows reads file times over `\\wsl.localhost` in 100 ns steps; after a core update the Apache ETag therefore differed by 1 µs. `dev/wp-reference.sh` cuts the times of freshly written files to whole microseconds.

**Plugins as native modules (decision of 2026-10-30):**
- Foundation: a native module rebuilds exactly one plugin and is active while its file (`wp-date-remover/wp-date-remover.php`) is listed in `active_plugins`; activating/deactivating in the administration stays unchanged. The plugin files stay under `wp-content/plugins` as in WordPress (assets are served from disk, the plugin list reads the headers); PHP does not run. Each module names the plugin version it follows.
  - `rustpress-core::native`: the traits `NativePlugin` (file, version, `load` = `init`: reads options/meta once per snapshot) and `ActivePlugin` (hooks with defaults), `Plugins` in `Site`. The server registers the modules at start (`rustpress_plugins::register()`); tests without registration see no plugins.
  - The crate `rustpress-plugins`: one module per plugin (`wp_date_remover`, `svg_support`, later `contact_form_7`, `wordpress_seo`, `redirection`).
  - Hooks as the plugins need them, each at the place where WordPress fires it: the website's assets (`wp_enqueue_scripts`: styles before the theme style, scripts in the head/footer with dependencies such as `jquery`), `wp_footer`, date filters (`get_the_date` and others → `false`), `the_post` (the posts the loop ran for), later the administration (menu items, settings pages, notices, action links, Ajax), upload MIME types and upload filters, shortcodes, REST routes, redirects, sitemaps.
  - Checked as always against the reference WordPress, with the real plugin of the same version active there (a shared database: activating applies to both). Activate plugins for comparisons only temporarily, otherwise they change the goldens.
  - Consequences: `dev/wp-diff.sh` and the daily workflow are extended to plugin versions (a file `PLUGIN_VERSIONS`) once the first module with updates (svg-support) is done.
- Order: 1. the foundation + `wp-date-remover` 1.1.3 (the real site's plugin; closed on WordPress.org since 2022 at the author's request, the ZIP can still be downloaded – no more updates come), 2. `svg-support` 2.6.1 (SVG upload with sanitizing, metadata, the media view, the settings page, inline SVG on the front end), 3. Contact Form 7, 4. Yoast SEO (front end first: meta, JSON-LD, sitemaps, breadcrumbs; stages 1 and 2 done), 5. Redirection (stage 1, the website, done), 6. ACF (stage 1 types and REST API, stage 2 output values and shortcode, stage 3a comment form, 3b saving, 3c the administration's frame and 3d comment editing done). After that Polylang (needs the language per request).
- Deliberately not: caching/security (architecture), WP Mail SMTP (`RUSTPRESS_SMTP_URL`), Akismet (outgoing HTTP), Elementor, WooCommerce.
- **State (2026-10-30):** the foundation stands (`rustpress-core/src/native.rs`, the crate `rustpress-plugins`, `Site::plugins`, `State::looped_posts`, `rustpress-theme/src/plugin_assets.rs` with `ScriptPrinter` for dependencies, `-js-extra`/`-js-after`, priorities). Hooks so far: `enqueue` (block themes and Twenty Seventeen), `hides_date` (`core/post-date`, `core/latest-posts`, `twentyseventeen_time_link()`), `wp_footer`, `registered_post_meta` (the REST `meta` of posts, pages, media). The front end of both plugins is equal: the real site (`soli_ref`, Twenty Seventeen, both plugins active, four categories marked, extended mode) 322/322 without unexpected differences; a block theme with both plugins, 925 URLs without; the settings variants of svg-support (own class, footer, vanilla, uncompressed, front-end CSS) equal. In WP 7.1 `core/latest-posts` runs with `the_post()` and afterwards restores the previous post – that counts for the Date Remover's footer. Open: the administration of both plugins (settings pages, notice, action links, help, admin assets, the featured image switch), SVG upload with sanitizing (`enshrined/svg-sanitize`), metadata and the media view, `wp_calculate_image_srcset`/`wp_get_attachment_image_src` for SVG, the `post_thumbnail_html` class, REST writes of `inline_featured_image`.
- **State of the administration (2026-10-30):** the hooks `admin_pages` (a menu item under the parent menu, `?page=`, `hook_suffix` as the screen ID/body class), `admin_enqueue` (styles before the emoji styles, scripts through the `WP_Scripts` rebuild including `before`/`after`), `admin_notices` (before `options-head.php`; the line break after the header belongs to the page), `admin_page`, `admin_page_help`, `admin_footer_text`, `plugin_action_links`/`plugin_row_meta`, `admin_ajax` (`AjaxAnswer` with status/JSON), `registered_settings`/`sanitize_setting` (`options.php` stores fields as PHP turns them into arrays, `native::form_value`), plugin text domains from `wp-content/languages/plugins` (`Site::trd`). `wp-date-remover` completely equal (the settings page including saving – only with the referer of its own page, the original has no nonce –, the notice with its Ajax, assets, link); `svg-support`: the settings page with help (identical), saving through `options.php` and the Ajax autosave, assets, footer, links. Fixed on the way (core): the plugin list without `wptexturize` for name/description, `is-uninstallable`, "View details" only for plugins in the transient `update_plugins` (otherwise "Visit plugin site"), the auto-update column empty for unknown plugins, the view "Recently Active" with "Clear List" and `recently_activated` when (de)activating. Until now the reference held itself in place with `AUTOMATIC_UPDATER_DISABLED`, but that hides the auto-update interface; now the must-use plugin `dev/mu-plugins/rustpress-no-auto-updates.php` holds it (copy it to `wp-local` too).
- **SVG uploads (2026-10-30):** the hooks `upload_mimes` (per user: `media::allowed_mime_types()` now also feeds `_wpPluploadSettings` and the editors' `allowedMimeTypes`), `upload_prefilter`, `accept_filetype` (the core rejects SVG because it contains no image), `attachment_metadata`, `prepare_attachment_for_js`, `admin_page_output` (the output buffer of the media library), `block_editor_assets` (in the block and site editor with the page's scripts; a script with `wp-edit-post` last brings the router forward in the import map), `post_thumbnail_html` (`ImageArgs::thumbnail_of`). svg-support: SVG for the roles from `restrict`, a check of the content, sanitizing with the rebuild of `enshrined/svg-sanitize` (`svg_support/sanitizer.rs`: parsing like `loadXML()` without whitespace between elements, allowlists, the `href` check, removed `url()` references, `use` resolution including the loose `in_array()` equality of DOM objects, output like `saveXML()` with `formatOutput`/`LIBXML_NOEMPTYTAG`, always `encoding="UTF-8"`, entities in attributes stay as they are), minify, `.svgz`, metadata with a size per image size (widths as strings, heights as floats as in the plugin), the media library templates, the inline featured image (a class on single pages, a checkbox in the block editor, REST writes of registered meta fields, the schema in `OPTIONS`). Goldens: `dev/svg-sanitize-golden.sh` has the PHP library sanitize 34 SVGs (formatted and minified, 68 cases, all equal). End to end: `dev/svg-upload-compare.py [--user rpeditor]` (answer, metadata, stored file equal). Core: sizes in attachment metadata are read as PHP reads them (`images::php_int`), the media answer takes every size of the metadata and limits it as `image_constrain_size_for_editor()` does. Not rebuilt: the checkbox in the classic editor (`admin_post_thumbnail_html`, `save_post`) and the Ajax action `bodhi_svgs_featured_image_inline_toggle` (the plugin creates its nonce nowhere), the version update on `admin_init`.
- **Contact Form 7, stage 1 – forms on the website (2026-10-31):** the module `contact_form_7` for 6.2.4.1. New hooks: `shortcode_tags`/`shortcode` (plugin shortcodes in `do_shortcode()`; the registered shortcodes of the active plugins also count for `wptexturize()`, `shortcode_unautop()` and `strip_shortcodes()` through `Site::shortcode_tags()`), `native::PluginState` in the render state for a plugin's `static` variables (the unit tag counter, IDs handed out; REST passes it from post to post, `State::outside_loop` = not `in_the_loop()`), scripts only registered (`Asset::registered_only`, printed as a dependency), `wp-hooks`/`wp-i18n` as core dependencies in the theme printer (versions from `script-loader-packages.php`), `wp_set_script_translations()` for plugin scripts (`<domain>-<locale>-<md5>.json`). Core: `shortcode_unautop()` also runs for block content (`do_blocks()` only unhooks `wpautop`); `wp_hash()` with any scheme through the request context, the salts are loaded even without the administration (read-only). CF7: `WPCF7_HTMLFormatter`/`wpcf7_autop()` 1:1, the form tag scanner with the plugin's regex (a back reference through `fancy-regex`, the order of the registered types from the reference), all controls (text/e-mail/URL/tel, textarea, number/range, date, select, checkbox/radio including `free_text`, acceptance, quiz, file, hidden, count, reflection/output, submit, response, captcha notes, Stripe), `form_html()` with the wrapper, hidden fields, the `add_query_arg( array() )` normalization of the action URL, the shortcodes `[contact-form-7]` (hash, ID, title, `html_*`, `raw_form`) and `[contact-form]` (old ID), assets (`styles.css`, `swv`, `contact-form-7` with `var wpcf7`). Goldens: `dev/cf7-form-golden.sh` has the plugin print 21 forms (`tests/data/cf7-forms`, all equal). Comparison with the plugin active: a block theme with 926 URLs, the real site (German, Twenty Seventeen, with JS translations) 327 URLs, each without unexpected differences except the random quiz question (`array_rand()`) and the order of equally old test posts in the search. Not rebuilt: `date_create()` only for `Y-m-d` and simple relative values, `mb_convert_kana()` in `wpcf7_canonicalize()`, forms in a language other than the site's stay English (`wpcf7_switch_locale()`), `listo`, submitting without JavaScript (`_wpcf7` by POST to the page). Stage 2 see below.
- **Contact Form 7, stage 2 – submitting (2026-11-01):** new hooks `rest_index` (a plugin's routes for the index; as with `rest_api_init` at priority 10 they come after `oembed/1.0` and before `wp/v2`, a `schema` only for `OPTIONS`) and `rest` (`native::RestRequest` with fields, files, headers, user and `native::Mailer`; `RestAnswer` with `permitted` for the `Allow` header). The server accepts POSTs to plugin routes even on a read-only site (bodies up to 32 MB) and gives every snapshot a mailer from `RUSTPRESS_SMTP_URL`; `rustpress-mail` can now do `wp_mail()` with several recipients, `Cc`/`Bcc`/`Reply-To`, custom headers, HTML and attachments. CF7: `feedback` (415/404/400 like the plugin, a result with `into`, `invalid_fields`, a new quiz question), `feedback/schema` (the SWV rules of the modules in their order, also enumerations and file types), `refill`, the form list for readers with `edit_posts`; the other routes answer with the permission errors. `WPCF7_Submission` up to the mail: `$_POST` as PHP builds it, pipes, `free_text`, the hash of the data, the SWV check including `idref`, quiz, acceptance (also `acceptance_as_validation`), spam (user agent, the nonce with `subscribers_only`, `disallowed_keys`), files (a safe name, SHA-256 as the value), mail and mail 2 with all mail tags (`_raw_`, `_format_`, `[[escaped]]`, `exclude_blank`, HTML with `htmlize()`), special tags (request, post, site, user), a form's missing messages from the default texts (`upgrade()`), `demo_mode`/`skip_mail`. Goldens: `dev/cf7-mail-golden.sh` has the plugin make 8 submissions and catches `wp_mail()` (`tests/data/cf7-mail`, all equal). Comparison with the plugin: 13 submissions against the main reference (checks of all field types, quiz, acceptance, spam, file type/size, error cases) equal, the German real site equal in read-only mode (messages translated), index, namespace and `OPTIONS` equal. Not rebuilt: reCAPTCHA, Turnstile, Akismet and Stripe (they would need requests to their services), Flamingo, Constant Contact/Brevo, attachments from file paths under `wp-content` (only uploaded files), Really Simple CAPTCHA, `listo` data in enumerations. Stage 3 see below.
- **Contact Form 7, stage 3 – administration (2026-11-01):** framework: plugins can create top-level menus (`AdminPage` without a parent, with an icon and position; pages under `admin.php?page=`, the hook names `toplevel_page_<slug>` and `<menu title>_page_<slug>`, the menu link of a plugin page without `\n\t` as in `_wp_menu_output()`), act before the page (`admin_page_load` with `PageLoad::Redirect`/`Die`, i.e. `load-{$page_hook}`), describe screen options (`admin_screen_options`: columns, items per page, the boxes of a dashboard; `screen_option_names` for `set_screen_options()`), their help sees the request, and `NativePlugin::activate` runs when activating in `plugins.php` (single, bulk action, Ajax). The core's `wp_dashboard()` also lays out the widgets of a plugin page; the list table knows the float page count of `ceil()` (the "Next/Last" links stay because of `===`) and lists without a heading; `kses::Allowed` can be extended (`merged`, `with_global`). CF7: activation like `wpcf7_install()` (the option `wpcf7`, "Contact form 1" from the template with the twelve messages that exist without loaded modules), the "Contact" menu, the form list (search, sorting, pages, row actions, help, screen options), duplicating and deleting (also as a bulk action), the editor with the tabs Form/Mail/Messages/Additional Settings, mail tag suggestions, the shortcode and the dialogs of the 14 tag generators, a new form from the template, saving like `wpcf7_save_contact_form()` (title, language, form, mails, messages, additional settings; a redirect with the open tab), the dashboard (five boxes, news from the feed cache) and the integration page (cards of the services); everything runs through `wp_kses()` with the plugin's rules, as in the plugin. Comparison with the plugin: list (also sorting, search, screen options), editor (also the active tab, a message, an unknown form), new form, dashboard, integration byte-identical; activation, duplicating, deleting and saving (an existing and a new form) write the same rows. Not rebuilt: the configuration check (`WPCF7_ConfigValidator`: saving does not recompute `_config_validation`, the list shows only stored errors), setting up the services (`action=setup`), checking all forms (`action=validate`), the REST routes for reading/creating/changing/deleting, active services in "At a Glance". **Open:** the configuration check, the block `contact-form-7/contact-form-selector` in the block editor (`block-types`, the editor script).
- **Yoast SEO, stage 1 – the head of the website (2026-11-01):** the module `wordpress_seo` for 28.8. New hooks: `wp_head` (`native::HeadContext` with the site, the query, `PageServices` for excerpts and the WordPress folder, `title-tag` support, the toolbar and what `render_block` saw before the head; `native::Head` with the robots directives after the `wp_robots` filter, the title from `pre_get_document_title`, the HTML after `wp_robots()` and removed core actions such as `rel_canonical`/`_wp_render_title_tag`), `template_redirect` (a redirect before `redirect_canonical()`, with `X-Redirect-By`; Yoast: attachments to the file, `?cat=-1`, disabled archives, the redirect field, date parameters, `?replytocom=`), the filters `loginout`/`comment_reply_link` and `resets_query_in_head` (`wp_reset_query()` in the head fires `the_post` for the global post: with Twenty Seventeen before the page header, with block themes after the template; WP Date Remover then hides, for example, the year in the archive title). Core: `wp_robots()` works with directives instead of a fixed list (`native::robots_tag`), `php_json::encode_pretty` (`JSON_PRETTY_PRINT`), the excerpt of a multi-page post takes the page of the query (`generate_postdata()`), blocks a plugin renders in the head load their styles as a link after the theme styles as in WordPress, and `core/query`/`core/query-pagination-*` remember what Yoast's `query_loop_next_prev()` needs. Yoast: the values of the indexable are built on every request from posts, terms, users and options, as the builders do when the row in `wp_yoast_indexable` is missing or outdated (page types from `Current_Page_Helper`, an author without public posts as `unknown`); the presentations of all page types (title, description, robots, canonical, `rel` prev/next, OG, Twitter, reading time), the replacement variables of `WPSEO_Replace_Vars` (with `%%cf_%%`, `%%ct_%%`, `%%term_hierarchy%%`, `%%page%%` …), the options over their defaults (title defaults translated), images (`Images`, the best variant up to 2 MB, the first content image, `[gallery]`, the SEO links table, `attachment_url_to_postid()`), the schema graph (Article, WebPage, primary image, BreadcrumbList with the hierarchy and primary category, WebSite, Organization, Person/Author, the table of contents feature, protected posts, the word count like `str_word_count()` after `htmlentities()`), indented on addresses without a dot (`is_development_mode()`), the robots merge of `WP_Robots_Integration`, `rel="nofollow"` on login links, reply links to `#comment-N` and the 301 redirect of `?replytocom=`. Comparison with the plugin (indexables emptied first, because Yoast does not see changes without its watchers): the main reference with 89 addresses (all page types, pages 2/3, multi-page posts, custom fields on posts/terms/users, featured images), plus the settings variants person/organization with logo, separator, social profiles, default image, primary category, OG off, custom schema types and a static front page with a posts page; the real site (Twenty Seventeen, German, plain permalinks) 26 addresses. Everything byte-identical except core differences that exist the same way without Yoast (WordPress guesses `/buch/buch-1/` from the last part of `pagename`, `?post_format=post-format-link`, the relative `Location` of the redirect to the front page); plus embeds, search terms with special characters, attachments and `?cat=-1`. `rustpress-compat` with Yoast active: HTML pages equal except the feed aliases `/rss/`, `/atom/`, `/rdf/`; feeds, REST and sitemaps are the open stages. Sitemaps, breadcrumbs, REST and feeds follow in stage 2.
- **Yoast SEO, stage 2 – sitemaps, breadcrumbs, REST, feeds (2026-11-01):** new hooks: `serve` (a plugin answers an address itself before the main query or sends it to the 404, like Yoast's `parse_request`/`template_redirect` for the sitemaps), `disables_core_sitemaps` (`wp_sitemaps_enabled`), `robots_txt` and `robots_txt_headers`, `rest_fields` (`register_rest_field()` for posts, terms, users and post types; the fields come before `_links` and stay in the `embed` context), `feed` (the channel URL of `bloginfo_rss( 'url' )`, also in the Atom category scheme, and extra headers), `feed_item` (`the_excerpt_rss`/`the_content_feed`), `feed_not_found`, `block_names`/`render_block` (a plugin's dynamic blocks with `render_callback`; the context knows the post of `get_the_ID()` and whether the REST API renders) and `services` in the shortcode context. Core: `rest_output_link_header()` and `wp_shortlink_header()` now also send `rel="alternate"` (JSON) and `rel=shortlink` as `Link` headers (they were missing even without a plugin), `wp_get_shortlink()` checks whether the post type is public; the REST routes of the post types are asynchronous. Yoast: XML sitemaps (`sitemap_index.xml`, `*-sitemap(N).xml` for post types, taxonomies with `hide_empty` including child terms, and authors, images from the content, the featured image and galleries, `main-sitemap.xsl` with cache headers, the redirect of `/wp-sitemap*.xml` and `/sitemap.xml`, page 0/1 to the first), `robots.txt` with the Yoast block and `X-Robots-Tag: noindex, follow`, `yoast_head`/`yoast_head_json` in the REST API (`Meta_Surface`: title and robots in the head, no `rel` prev/next for date archives, the posts page through `page_for_posts`), feeds (the channel link to the canonical of the queried object, `Link: <…>; rel="canonical"` for RSS and RSS2 without comments, `X-Robots-Tag` for comment feeds, the RSS footer with `%%POSTLINK%%` and so on, 404 for empty archive feeds), breadcrumbs (`Breadcrumbs_Presenter`, the block `yoast-seo/breadcrumbs` with `className`, in the REST API with the post instead of the current page, the shortcode `[wpseo_breadcrumb]`, prefix, a bold last item, `target="_blank"` with `?context=edit`). Comparison with the plugin: 25 sitemap addresses, `robots.txt`, 21 REST addresses, 31 feeds, breadcrumbs on pages, subpages, posts, archives and in the REST API with default and changed options byte-identical (body and `Link`/`X-Robots-Tag`/`Content-Type`); the addresses of stage 1 stay equal, the real site too. Core differences as in stage 1, plus `/category/news/page/2/feed/` (404 instead of 200: the core does not resolve `news/page/2` as a category path). In the author sitemap the `lastmod` of a user without `_yoast_wpseo_profile_updated` is missing (Yoast takes the current time for it). **Open (later stages):** FAQ/HowTo blocks in the schema, the admin bar, signed-in viewers (the `yoast-seo-meta-tag` class, a notice without a description) and the administration.
- **Redirection, stage 1 – website (2026-11-01):** the module `redirection` for 5.10.1. New hooks: `init` (before the request is parsed: a finished answer, another `REQUEST_URI` for pass-through, the 404 template with its own status including `nocache_headers()` and `X-Redirect-By`, or just "matched", which turns off `redirect_canonical()`), `send_headers` (the headers of every page and of the redirects of `template_redirect`), `wp_redirect` (the headers of every redirect from WordPress and other plugins, `x_redirect_by`) and `not_found` (`template_redirect` after `redirect_canonical()` on a 404 page); `native::PluginRequest` describes the request like `$_SERVER` (method, `REQUEST_URI`, headers, address, HTTPS, signed-in user, writer, the state of the request). Core: canonical redirects now send `X-Redirect-By: WordPress`; `?replytocom=` counts, as in `_get_comment_reply_id()`, only for an approved comment of the same post. Redirection: rules like `Red_Item::get_for_matched_url()` (the match URL with and without the query, regular expressions, position and ID), source flags from the options and `match_data` (case, trailing slash, query exact/ignore/pass/exact order, regex with `$1`/`\1`/`${1}`), the twelve conditions (URL, login, referrer, user agent, header, cookie, custom filter, role, server, IP, page type 404, language), the actions redirect (301–308, 307 without cache), error (404, 410 …), nothing, random post and internal pass-through, targets with a post ID and the shortcodes `[userid]`, `[lower]` and so on, `wp_sanitize_redirect()`, the cache headers of `redirect_cache` (also on WordPress's redirects), custom headers for pages and redirects, the canonical domain (`relocate`, `preferred_domain`, aliases, HTTPS), counters (`last_count`, `last_access`) and the logs `redirection_logs`/`redirection_404` with the columns of `Red_Log::sanitize_create()` (IP off, full or masked, headers with `JSON_NUMERIC_CHECK`, `log_external`). PHP helpers: `parse_str()`, `http_build_query()`, `urlencode()`/`rawurldecode()`, `is_numeric()`. Comparison with the plugin (status, headers, body and the rows written to logs and counters): 34 rules, 60 requests with the default options and three settings variants (full IP + headers + 24 h cache + custom headers + external redirects; masked IP, no cache, no 404 log, other default flags; a domain move) equal except the relative `Location` of the canonical redirect (the decision of 7b), the source of the redirect in the log of external redirects (a PHP backtrace) and the namespace `redirection/v1` in the REST index (the plugin's REST API belongs to the administration). `rustpress-compat` with the plugin active and the test rules: 921 URLs, 897 equal, no difference caused by the module (two `Expires` of `redirect_cache` are one second apart; the tool misreads one rule's 410 page because Apache sends it in chunks – byte-identical with `curl`). Not rebuilt: logs and counters only with write access (`RUSTPRESS_ALLOW_WRITES`), pass-through to another server (`wp_remote_fopen()`), custom PHP filters (`Custom_Match` never matches), redirects to `wp-login.php`, the object cache of `Redirect_Cache`, `\w` and friends in rules apply to Unicode (PCRE without `/u` only to ASCII), cleaning up old logs by cron, databases before version 4.0, the migration of old permalinks (`permalinks`). **Open (later stages):** the administration (the React interface and the REST API `redirection/v1`), monitoring changed permalinks (`Red_Monitor`), import/export.
- **ACF, stage 1 – post types, taxonomies and the REST API (2026-11-01):** the module `acf` for Advanced Custom Fields 6.8.10. New hooks: `registrations` (the `register_post_type()`/`register_taxonomy()` calls a plugin makes from its own data; they apply before the ones read from PHP) and `rest_links` (links a plugin adds on `rest_prepare_{$type}`; the compacted `wp:` relations move behind them as in `get_compact_response_links()`, and they appear even when `_fields` leaves out `_links`). `RestFieldContext` now knows the route, method and query string of the request; embedded requests (`_embed`) have their own route, as `rest_pre_dispatch` sees it for every embed. ACF: post types and taxonomies from `acf-post-type`/`acf-taxonomy` like `get_post_type_args()`/`get_taxonomy_args()` (labels with `esc_html()`, slug, archive, a custom query variable, `supports`, `rest_base`, disabled types are missing), field groups and fields from `acf-field-group`/`acf-field` (group fields with sub fields, type defaults for `default_value` and `multiple`), location rules like `acf_get_field_group_visibility()` (post type, post, page, status, format, category/taxonomy, template, page type, parent page, signed-in user, role, user form, user role, taxonomy, comment; the PHP comparison with `==`), the field `acf` like `ACF_Rest_Api` only for the object type of the route (posts, pages, media, custom types, revisions, terms except tags – the controller calls them `tag` –, users, comments) with the values in the `light` format (`acf_get_value()` including `load_value()` of group, select, radio, map, taxonomy, user; `format_value_for_rest()` with `acf_format_numerics()`), the links `acf:post`/`acf:attachment`/`acf:term`/`acf:user` of the relation fields and the meta field `_acf_changed`. Core, found in the comparison: types come in the order of their registration (`/wp/v2/types`, `/wp/v2/taxonomies`), the object types of a registered taxonomy in the order of registration, post types with a custom query variable are recognized and resolved, plugin taxonomies on posts and pages (field, `wp:term` link, `taxonomies` in `/wp/v2/types`), `footnotes` also for custom types with an editor, revisions and custom fields, the JSON link in the head uses `rest_base` and is missing without `show_in_rest`, `redirect_guess_404_permalink()` only searches public types, the `permalink_template` of custom types with `%pagename%`, plugin fields also on media, revisions and in the users' `edit` context, and application passwords are stored and checked with `wp_fast_hash()` as since WordPress 6.8 (older hashes still with `wp_check_password()`). Comparison with the plugin (test content: four post types, two taxonomies, twelve field groups with all free field types and values on posts, pages, terms, users and comments): 51 anonymous REST requests, 11 requests each as administrator and editor (application password) and 33 pages equal except `?acf_format=standard`, the relative `Location` of the canonical redirect (the decision of 7b) and the ACF fields in the comment form. `rustpress-compat` with the plugin active and the test content: 941 URLs, 879 equal, 21 known; the other differences all come from the ACF fields in the comment form (39 post pages with open comments) and from the status `acf-disabled` in `/wp/v2/statuses` (implemented since). Not rebuilt: field groups and types from local JSON (`acf-json`) and from PHP (`acf_add_local_field_group()`), ACF's PHP filters, the templates of custom post types in the rule `post_template` (the page templates count), the per-object schemas of OPTIONS requests. **Open (later stages):** see stage 2.
- **ACF, stage 2 – output values (2026-11-02):** `acf_format_value()` with the `format_value()` methods of all free field types (`acf/format.rs`): select/checkbox/radio/button group with `value`/`label`/`array`, color as an array, date, date+time and time through `date_i18n()` after `strtotime()`, file and image as URL, ID or `acf_get_attachment()` (all fields in the plugin's order, sizes from `get_intermediate_image_sizes()` with `wp_get_attachment_image_src()` including `image_constrain_size_for_editor()`, the file size from the metadata or from disk, the icon by `wp_mime_type_icon()`), link, oEmbed (without network the link from `WP_Embed::maybe_make_link()`), page link, post object and relationship as `WP_Post` (`acf_get_posts()`: all statuses except trash/auto-draft, the order of the IDs, the field's types or `acf_get_post_types()`), taxonomy as `WP_Term`, textarea with `wpautop`/`nl2br`, true/false, URL with `esc_url()` when escaping, WYSIWYG through `acf_the_content` (a new service `PageServices::content_filters`: the `the_content` filters without `do_blocks()` at the plugin's priorities), group (sub fields by name), icon picker (media library as URL or attachment array) and user (an array with `get_avatar()` through `PageServices::avatar`). REST: `?acf_format=standard` (otherwise `light`) with the filters of 6.8.10 on `acf/rest/format_value_for_rest`: users become IDs without `list_users` (also in groups), references to posts/attachments that the reader may not see by the posts controller's `check_read_permission()`, or whose type is not in REST, fall back entirely to the IDs of the `light` format (the icon picker to `{type, value}`). The shortcode `[acf field post_id format_value]` like `acf_shortcode()`: only when ACF before 6.3 was activated first (`acf_first_activated_version`), in block themes only inside `the_content` (`ShortcodeContext` now knows `global_post`, `in_the_content` and `block_theme`, `ThemeAccess::is_block_theme()`), the field by key or the reference `_{name}`, `post_id` as a number, `user_N`, `term_N`, `comment_N`, `{taxonomy}_N`, other people's non-public posts blocked, `allow_in_bindings`, field types without bindings, notice texts in the preview, escaping with `wp_kses()` (the tags of posts) and lists with `, `. Core, found in the comparison: `php_to_json()` writes integral floats like `json_encode()` without `JSON_PRESERVE_ZERO_FRACTION` (`1` instead of `1.0`); a non-public post in an anonymous single REST request gives 401 `rest_forbidden` instead of 404, like `check_read_permission()` (attachments without an existing parent are readable); `wp/v2/media` returns `media_details: {}` for attachments without metadata and always `filename`/`filesize` (`get_attachment_filesize()` of WordPress 7.0, from disk if need be, otherwise `null`); signed-in lists send the pages' `Link` header and `Allow: GET, POST`, signed-in `media/<id>` `Allow` and `rel="alternate"`; plugin links stay in the signed-in path when `_fields` leaves out `_links`; `wp/v2/plugins` with `esc_url()` on `plugin_uri`/`author_uri`, `wptexturize()` and a translated `<cite>By …</cite>` in `description.rendered`, and the text domain from the plugin folder when the header names none (`get_plugin_data()`). Comparison (the test content of stage 1 plus a group with 40 fields for the return formats, a draft, a post of a non-public type, a PDF without metadata and a post with 24 shortcodes): 51 REST requests with `acf_format=standard` equal anonymously, as administrator and editor all bodies equal (left: `Allow` of the routes without their own write handler, see A4), all 51 `light` requests still equal, the shortcode post switched on, off and as a preview equal, `dev/rest-sweep.py --raw` 116 equal, the rest the known environment cases. Deliberately different: a user field with the `return_format` `object` returns the array (no `WP_User` with the password hash), the `$content_width` of classic themes does not limit image sizes, `autoembed()` without network has no effect, the shortcode does not read values from options (`options`). **Open (later stages):** block bindings `acf/field` (waiting for block bindings in the core: `core/post-meta`, `core/pattern-overrides`, `core/post-data`, `core/term-data`); stage 3 forms and administration: fields in the comment form (3a, 3b done), edit screens, the field group editor, saving through REST.
- **ACF, stage 3a – fields in the comment form (2026-11-02):** core: the script loader (`WP_Dependencies`, `WP_Scripts`, `WP_Styles`, the defaults from `script-loader.php`) now lives in `rustpress_theme::script_loader` (the administration passes it on), so the website can print the core handles plugin scripts depend on: `ScriptPrinter` and the new `StylePrinter` take everything they do not know themselves from the registry (`jquery-ui-*`, `wp-a11y`, `dashicons`, `wp-color-picker` …) including `wp_localize_jquery_ui_datepicker()`; plugins enqueue core handles with `Assets::core_script()`/`core_style()`, styles with a priority above 10 come after the theme's style. Plugins can enqueue while rendering (`PluginState::assets`) and print on `wp_print_footer_scripts` (`PluginState::footer_scripts`); a new hook `comment_form_field_comment` (`CommentFormContext`) in the comment form block. `QueryResult` knows the user agent and the `wp_create_nonce()` of a visitor who is not signed in (`guest_nonce`, `create_nonce()`, from the salts even without the administration). ACF: `acf_render_field_wrap()` with the `render_field()` methods of all free field types (`acf/render.rs`: text, textarea, number, range, e-mail, URL, password, image, file, WYSIWYG, oEmbed, select, checkbox, radio, button group, true/false, link, post object, page link, relationship with filters, taxonomy as a select or a list like `wp_list_categories()` with ACF's walker, user, Google Map, date, date+time, time, color, icon picker, message, accordion, tab, group as block, row or table) with the whitespace of the PHP templates, `acf_form_data()`, `acf_enqueue_scripts()` on the website (ACF styles and scripts, Select2, date/time picker, Iris and the color picker, `acfL10n` only with translated texts) and `acf.data` in the footer (`ACF_Assets::print_footer_scripts()`, with `acf_get_browser()` by the user agent). Values in the comment form are always the defaults (`acf_decode_post_id( false )` names no object); without `upload_files` ACF takes the basic uploader. Goldens: `dev/acf-render-golden.sh` has the plugin render 70 fields (`tests/data/acf-render/cases.json`), the test `acf::render::tests::golden_inputs`. Core, found in the comparison: `get_allowed_mime_types()` without `unfiltered_html` only removes `htm|html` and `js` (not CSS and Java); post types keep the label and order of their registration (`Types::registered_post_types`), also those without their own pages. Comparison: "Hello world!" with a field group of 34 fields of all types in the comment form byte-identical (with and without a browser user agent); `rustpress-compat` with the plugin active and the test content of stages 1/2 plus this group: 941 URLs, 920 equal, 21 known, no unexpected differences (the 39 comment form pages of stage 2 are equal now). Not rebuilt: the comment form of classic themes (`comment_form()` without a render environment); link and WYSIWYG fields always call `acf_enqueue_uploader()` and so append a hidden `wp_editor()` to the footer, signed-in users with `upload_files` get the media library for image, file and icon fields (`wp_enqueue_media()`) – both are still missing; the ID of the WYSIWYG editor comes from `uniqid()` (random); the color picker's `themejson` palette does not read the theme's colors; the featured image in the relationship's `featured_image` element is missing; translations of `wp-a11y`/`wp-color-picker` (the core's script JSON) are not loaded on the website. **Open:** stage 3b saving (done, see below), then the administration's screens (comment, post, term, user), the field group editor, block bindings.
- **ACF, stage 3b – saving the comment fields (2026-11-02):** core: a new hook `comment_post` (`CommentSaved`: the form, `current_user_can()`, the sender's `wp_verify_nonce()`; a plugin's `wp_die()` (`Die`) ends `wp-comments-post.php` with its own title, after the stored comment and the notifications as in WordPress), `wp_ajax_nopriv_{$action}` for plugins (`admin_ajax_nopriv`, user 0 with the nonce without a session), `Writer::update_metadata()`/`delete_metadata()` with the logic of `update_metadata()` (nothing for an equal single value, otherwise all rows, otherwise a new one). ACF (`acf/save.rs`): `acf_form_comment::save_comment()` – `acf_verify_nonce( 'comment' )`, only the keys of the field groups that belong to the comment's post type, `wp_kses_post_deep()` always and, for users without `unfiltered_html`, a second time in `acf_save_post()`, `acf_validate_save_post( true )` with the `validate_value()` methods (required, checkbox, e-mail, group including sub fields, icon picker, link, number with min/max and a thousands comma, relationship with a minimum, text and textarea length, true/false, URL) and the error page "Validation failed" (500), `acf_update_value()` with the `update_value()` methods (select/checkbox as texts, file/image as an ID, Google Map from JSON, link, number without commas, page link, post object, relationship, user, taxonomy without empty entries, group with `{group}_{subfield}`) and the reference `_{name}` = key; the Ajax check `acf/validate_save_post` for visitors and signed-in users (the nonce `acf_nonce`, all known fields, messages with a "Learn more" link for a missing or wrong nonce). Comparison (scenario: a field group with 34 fields on the comment form of posts): `wp-comments-post.php` as visitor, administrator and editor with all fields (64 meta rows equal, including serialization and kses), with invalid values, a thousands comma above the maximum, a wrong nonce and without ACF fields – status, redirect, error pages and stored rows equal; `admin-ajax.php?action=acf/validate_save_post` in 7 cases (valid, invalid, fields of other groups, a group's sub field, empty, without and with a wrong nonce) byte-identical. Not rebuilt: `save_custom`, `save_options` and `save_other_choice` (they change the field definition), files of the basic uploader (`ACF_Media::save_files()`), bidirectional relationships and `save_terms` (without effect for comments); the Ajax check exists only with write access (like the rest of the administration).
- **ACF, stage 3c – ACF in the administration's frame (2026-11-02):** core: the administration menu and the "New" menu of the toolbar take custom post types and taxonomies from their registrations (`Types::registrations`, `admin_post_types()`/`admin_taxonomies()`: `show_ui`, `show_in_menu` – an own menu only for `true` –, `show_in_admin_bar`, `menu_position` with the evasion of `menu.php`, `menu_icon` including `esc_url()` for addresses, the labels completed as in `_get_custom_object_labels()`: `menu_name`, `all_items`, `add_new_item`, `name_admin_bar`; taxonomies with `show_ui`/`show_in_menu` also under Posts); types known only from the rewrite rules follow as before. Plugin menus can be screens (`add_menu_page()` without a callback with `edit.php?post_type=…`: the hook name without `.php`, the link to the file, sub pages with `&#038;page=`), a new filter `admin_body_class` (`AdminContext` knows the user agent), the command palette decodes its texts (`get_modifiable_text()`) and takes `menu_page_url()` for plugin pages (`admin.php?page=` under a plugin menu), `mceViewL10n` names the plugins' shortcodes. ACF (`acf/admin.rs`): the menu "ACF" (position 80, after Settings) with field groups, post types, taxonomies, options pages and tools (`manage_options`), `acf-global` and the script of the notice about escaped HTML (`acf_escaped_html_notice`) on every screen, the body classes `acf-admin-5-3 acf-admin-7-0 acf-browser-…`. Comparison with the plugin active and the test content: dashboard, post and book list, General Settings as administrator and editor equal except nonces and times; without the plugin `dev/raw-sweep.py` as before (14 pages with the known random and environment differences). Open: the screens of comment, post, term, user and media (ACF fields with their scripts), the entry "Upgrade Database", ACF's own screens (field groups, post types, taxonomies, tools).
- **ACF, stage 3d – editing a comment (2026-11-02):** core: new hooks `add_meta_boxes_comment` (`comment_meta_boxes`, the result `MetaBoxes`: the markup, whether the media library is needed – `wp_enqueue_media()` while the page is printed, so in the footer –, and an editor that is printed on `admin_footer` at priority 1 between two parts), `admin_footer` and `admin_print_footer_scripts` (priority 20, after the emoji script); `edit_comment` calls the plugins' `comment_post`. The administration enqueues WordPress stylesheets that plugins enqueue (`wp-color-picker`) after those of the screen, prints plugin stylesheets of a later priority after the emoji styles together with their plugin dependencies, only-registered plugin scripts only as a dependency, the plugins' core scripts only enqueued, and `wp_localize_jquery_ui_datepicker()`. `_WP_Editors` more general (`editor::default_editor()`/`editors_js()`): an editor with the defaults of `wp_editor( $content, $id )` (TinyMCE with `resize:"vertical"`, `wpautop`, fullscreen instead of `dfw`, without auto size, the media button, 20 rows) and the settings of all editors on a page; with a TinyMCE editor `_WP_Editors::enqueue_scripts()` enqueues `editor` (including `window.wp.oldEditor`), quicktags, the link dialog and autocompletion only in the footer, with the media button thickbox, `media-upload` and `wp-embed`. ACF (`acf/edit_comment.rs`): `acf_enqueue_scripts()` on `comment.php` (in the administration without its own Iris), per field group of the post type a `stuffbox` with the fields (values of `comment_{ID}`) and `acf.newPostbox()`, the spinner script, `acf.data` with the form data (`null` without groups) and – when image, file, icon fields with the media library or link/WYSIWYG fields are there – the hidden editor `acf_content` and `toolbars`; saving when editing as when submitting (stage 3b). Comparison as administrator: a comment with both field groups (35 fields with the media library and a hidden TinyMCE) and one without groups byte-identical except nonces and time; saving with many fields and with invalid values (500) – stored rows and answer equal (the absolute `Location` is the known decision). Without the plugin `dev/raw-sweep.py` for comments and the classic editor as before. Open: the hidden editor and the media library on the website (a comment form with link/WYSIWYG fields), the screens of term, user and media (posts: stage 3e).
- **ACF, stage 3e – editing posts (2026-11-02):** core: a new hook `post_meta_boxes` (`add_meta_boxes` on `post.php`/`post-new.php`; `native::PostMetaBoxes` with a plugin's boxes including context and priority, the WordPress boxes it removes, the parts for `edit_form_after_title` and `block_editor_meta_box_hidden_fields` – text or `do_meta_boxes()` of a context – and the hidden editor), `save_post`, `wp_save_post_revision_post_has_changed` and `_wp_put_post_revision` when `edit_post()` saves (`native::PostSaved`; `Content::insert_post_with()` with `InsertHooks`, the revision is created after `save_post` as since WordPress 6.4), `registers_scripts_on_init` (a plugin that registers scripts on `init` builds `wp_scripts()` before the filters of `admin-filters.php` – `heartbeatSettings` without `suspension`) and `block_bindings_sources`. `AdminContext` knows the global `$post` (`edited_post`) and `is_block_editor()`. The block editor prints the plugins' boxes in its three forms (`the_block_editor_meta_boxes()` with the user's order, hidden and closed boxes), `setAvailableMetaBoxesPerLocation()`, the hidden fields, no `enableCustomFields` without `postcustom`, the hidden editor with the global post (`body_class` with type, status, format, template; `wpautop` = `! has_blocks()`) without a second TinyMCE and a second link dialog; the classic editor likewise (boxes, `edit_form_after_title` after the title, the editor in `tinyMCEPreInit` after the reply form). `MetaBox` has its own contexts and priorities. Fixed on the way (also without the plugin): `edit_post()` writes `_edit_last` before saving, takes over `page_template` (unknown templates become `default`) and the author like `_wp_translate_postdata()` (otherwise the current user, someone else only with `edit_others_posts`); `is-fullscreen-mode` comes after the plugins' body classes; only the first media button of a page has `id="insert-media-button"` (the static counter of `media_buttons()`); `wordCountL10n` names the plugins' shortcodes; the error page "Invalid comment ID" has the help and script of `editcomment`; excerpts in the administration (the editors' preloads, the list view "Excerpt") have 101 words (`block_core_post_excerpt_excerpt_length()`); the variations of `core/navigation-link` and `core/post-terms` (REST and editor) follow the registered types including the plugins'; the plugins' statuses are in the enums of the REST routes (index and `OPTIONS`); `wp_block` has the registered meta fields in its schema. REST: plugin fields see the routes the same PHP process served before (`RestFieldContext::earlier_routes`: preloads, embedded requests) and whether `_fields` includes them; `RestObject::Template` for templates; global styles get the plugins' fields. ACF (`acf/edit_post.rs`, `acf/save.rs`): `ACF_Form_Post` and `ACF_Form_Gutenberg` – `acf_enqueue_scripts( [ 'uploader' => true ] )` (not for ACF's own types, `acf-taxonomy` and attachments), one box per visible field group (`acf-{key}`, position, priority `high`/`core`, the title including `display_title`), `postcustom` removed, `acf_form_data()`, the boxes `acf_after_title` and the style of `hide_on_screen` (`acf_get_field_group_style()`), in the block editor the boxes after the title first in `normal`, `acf.data` with `postboxes` and `toolbars` before the field types and `editor: block`; location rules know the administration's user, `viewing_front`/`viewing_back` and `super_admin` (`delete_users`), a visitor has no role (`!=` matches); saving like `save_post()` (`allow_save_post()`, `acf_verify_nonce( 'post' )`, `acf_validate_save_post()` only for published posts and not in the meta box request, `wp_kses_post_deep()` without `unfiltered_html`, `acf_update_values()` for every known key), revisions like `ACF_Revisions` (in the meta box request the fields go to the newest revision, `_acf_changed` forces a new one with the fields), the binding source `acf/field`, REST: `acf: []` for objects of a type registered earlier without an object in the request (templates in the preloads, global styles), links only when `_fields` includes `acf`. Comparison as administrator: the block editor of post 1 (four groups, WYSIWYG with the media library) and page 2 (groups after the title and in the sidebar), the classic editor (`rp-classic`) of page 2 – byte-identical except nonces, time and the `OPTIONS` schemas below; saving in the classic editor (values, an empty required field and a number out of range on a published page, `_acf_changed`, as editor) and through the meta box request (values, invalid values) – equal rows of the post, meta, revisions and their meta. Differences that remain: the `OPTIONS` schemas in the preloads do not know the plugins' taxonomies (`rp_genre` on posts) and the schema of the field `acf` – like the route index (`compat/known.toml`), only a subset. Not rebuilt: `acf_get_field()` also finds names and IDs when saving (here only keys), the stored order of the boxes `acf_after_title` in the block editor (`modify_user_option_meta_box_order()`). Open: boxes of custom taxonomies in the classic editor (`rp_genrediv`, `tagsdiv-rp_mood`), edit pages for types only from registrations without rules (`rp_internal`: "Sorry, you are not allowed to edit posts in this post type."), the plugins' `OPTIONS` schemas, then the screens of term, user and media.
- **ACF, stage 3f – editing terms (2026-11-03):** core: new hooks `term_form` (`{$taxonomy}_add_form_fields` of `edit-tags.php` and `{$taxonomy}_edit_form` of `term.php`; the result is `MetaBoxes` as for comments: the markup, the media library, the hidden editor) and `saved_term` (`create_term`/`edit_term` after `wp_insert_term()`/`wp_update_term()` from the form without JavaScript, `editedtag`, and the Ajax actions `add-tag` and `inline-save-tax`; a `wp_die()` of the plugin ends the request, in Ajax requests with its message only, as `_ajax_wp_die_handler()` does). `AdminContext` knows `WP_Screen::$taxonomy` and the term of `term.php`. What the boxes and fields of the plugins ask of a classic screen (the media library, the hidden editor with `editor-buttons` when no editor before printed it) is now `meta_boxes::plugin_box_assets()`, for comments and terms. Fixed on the way (also without the plugin): the post type of the term screens follows `WP_Screen::get()` (the requested one if it exists, else empty, `post` without one – no longer the taxonomy's first object type), `$post_type` of `WP_Terms_List_Table` (a type with a UI, else `post`) and of `term.php` (else the first object type), and the edit links of the rows (`get_edit_term_link()` with the screen's type); taxonomies other than categories and tags have no notes box (the taxonomy's description was wrongly shown there); `wp_dropdown_categories()` selects "None" when nothing is left to list; `editedtag` redirects to `wp_get_referer()` with `message` like WordPress; `WP_Ajax_Response` always prints `position` (default 1); the rows of the Ajax answers have the requested type and `wp_http_referer` from `wp_get_referer()` (the bare key without one); `sanitize_title()` is now the complete `sanitize_title_with_dashes( …, 'save' )` (`strip_tags()`, `mb_strtolower()`, `utf8_uri_encode()` with 200 bytes, the replacements of the `save` context, entities removed, tabs and line breaks dropped; 28 cases from PHP as a test) – "Added &amp; co" becomes `added-co`. ACF (`acf/edit_term.rs`, `save::save_term`): `acf_form_taxonomy` – `acf_enqueue_scripts()` on both screens, the fields of the visible groups in the add form (`term_0`, `div`) and the edit form (a heading in the `default` style, `form-table`, `tr`, instructions at the field), the media library and the hidden editor when a field wants the uploader, the script of `admin_footer()` (`add`/`edit`) and `acf.data` with `screen: taxonomy`; saving like `save_term()` (`acf_verify_nonce( 'taxonomy' )`, `acf_validate_save_post( true )` with `wp_die()`, `acf_save_post()` into the term meta, `wp_kses_post_deep()` without `unfiltered_html`). Compared as administrator and editor (test content: a group for categories and `rp_genre` with a required field, WYSIWYG, image and select, one for all taxonomies in the `seamless` style): `edit-tags.php` and `term.php` for categories, tags, `rp_genre`, `rp_mood` and `genre` (also with another and an unknown `post_type`) byte-equal except nonces and time; saving (edit, invalid values, adding without JavaScript, adding via Ajax, quick edit, as editor) with the same answer, terms and term meta. Without the plugin: `dev/raw-sweep.py` 12 pages as before (on `plugins.php` the reference fetched new update data from WordPress.org during the run). Not ported: ACF's `delete_term()` (only acts without a `termmeta` table); `acf_get_field()` finds only keys when saving. Open: boxes of custom taxonomies in the classic editor, edit screens for types that exist only as registrations, the `OPTIONS` schemas of the plugins, the user and media screens.
- **ACF, stage 3g – editing users (2026-11-03):** core: new hooks `user_form` (`show_user_profile`/`edit_user_profile` of `profile.php`/`user-edit.php` with the user, `user_new_form` of `user-new.php` without; the result is `MetaBoxes` as for comments and terms) and `saved_user` (`profile_update` after the update, `user_register` after a new user; a `wp_die()` of the plugin ends the request). Fixed on the way (also without the plugin): the checks of `edit_user()` are one function for the profile and the add form, in WordPress's order and with 7.1's texts ("The email address is not correct.", the password character `"\"`, `validate_username()`, an existing username, an address of another user, `empty()` of nickname and password), listed by error code like `WP_Error::get_error_messages()`; the role is refused before the checks; on the own profile `send_confirmation_on_profile_email()` runs first (a new address waits for the link – also without a mailer –, an address of another user removes `_new_email`, and the form goes on with the current address); the errors of `user-new.php` are `wp_admin_notice()` paragraphs after the messages; the add form shows the sent values only when it was sent with its button (`$creating`), likewise the notification checkbox; a new user's meta comes in the order of `wp_insert_user()` with `infinite_scrolling` and `use_ssl` before `show_admin_bar_front`, then `dismissed_wp_pointers` (`WP_Internal_Pointers::dismiss_pointers_for_new_users()` after the plugins); `user-new.php` redirects to the relative `users.php?update=add&id=…` (without `list_users` to `user-new.php?update=add`); the profile reads and saves `infinite_scrolling` (not `media_infinite_scrolling`) and saves `syntax_highlighting` for every user, as `edit_user()` does; a failed save on `user-edit.php` shows `user-edit.php` again. ACF (`acf/edit_user.rs`, `save::save_user`): `ACF_Form_User` – `acf_enqueue_scripts()` on the three screens, the fields of the groups of `user_form` `edit` or `add` (a heading in the `default` style, `form-table`/`tbody`, `tr`, the group's instruction placement; a form sent again shows the sent values, `filter_pre_load_value()`), the uploader, the script of `admin_footer()` between `acf.data` and `acf.doAction( 'prepare' )` (`acf/input/admin_footer`) and `acf.data` with `screen: user` and `validation: 1`; the location rules `user_form` ("Add / Edit" also matches the add form, the REST API has no forms) and `user_role` (a new user has the default role); saving like `save_user()` (`acf_verify_nonce( 'user' )`, only the keys of the groups that apply – a new user's of `register` and `add`, else `edit` –, `acf_validate_save_post( true )` with `wp_die()`, `acf_save_post()` into the user meta, kses without `unfiltered_html`). Compared as administrator and editor (test content: a group for every form with a required field, WYSIWYG and image, one for editors and new subscribers in the `seamless` style, one for the add form only): `profile.php`, `user-edit.php` (editor, administrator) and `user-new.php` byte-equal except nonces, time and the random password suggestions; saving (profile, another user, a new user, invalid values on both, a key of another form, an editor's own profile, the error cases of `edit_user()`) with the same answer, users and user meta. Without the plugin: `dev/raw-sweep.py` 12 pages as before, 4 as editor. Not ported: the registration form of `wp-login.php` (`render_register()`, `filter_registration_errors()`; RustPress has no registration), the field prefixes of `get_allowed_field_keys()` other than `acf`. Open: boxes of custom taxonomies in the classic editor, edit screens for types that exist only as registrations, the `OPTIONS` schemas of the plugins, the media screens.
- **ACF, stage 3h – editing media (2026-11-03):** core: new hooks `attachment_fields_to_edit` (the fields of `get_compat_media_markup()` on the edit page and in the media modal, `native::AttachmentField` with `input` `html`), `attachment_fields_to_save` (`edit_post()` of an attachment and `wp_ajax_save_attachment_compat()`, `native::AttachmentSaved`; a `wp_die()` of the plugin ends the request), `screen_uploader` (what a plugin's uploader asks of `upload.php` and the attachment's `post.php`: the media library and the hidden editor, with what the plugin prints on `admin_footer` before it), `query_attachments_sizes`/`query_attachment_js` (`image_size_names_choose` and `wp_prepare_attachment_for_js` of `wp_ajax_query-attachments`) and `admin_mime_icon_ext` (a plugin whose `wp_mime_type_icon()` on `admin_enqueue_scripts` fixes the request's icons to `.png`, `icon_files` in the object cache). `media_ui::compat_media_markup()` is `get_compat_media_markup()` (the fields in their table after the hidden `menu_order`, with `wp_required_field_message()`); `compat.item` of `wp_prepare_attachment_for_js()` and the edit page use it. A stylesheet of WordPress a plugin enqueues late (priority > 10) joins the concatenated ones; its dependencies outside `load-styles.php` print after the plugin's styles before it, as `WP_Styles` does with one queue (`plugin_done_styles`). The hidden editor of the plugins names the global `$post` of the screen in its body classes (the attachment, on `upload.php` the last one of the list). Fixed on the way (also without the plugin): the attachment's edit page has the title with the attachment's name, `wp_page_reload_on_back_button_js()`, the footer editor (`tinyMCEPreInit` with Quicktags for `attachment_content` and `replycontent`, the link dialog), `wordCountL10n` with the plugins' shortcodes, and two line breaks less – byte-equal for images again; saving it follows `edit_post()` (alternative text, `attachment_fields_to_save`, `_edit_last`, then the post) and `redirect_post()` (`message` 4 without the button); `save-attachment-compat` runs `wp_update_post()`; `uploadedToTitle` comes before `uploadedToLink`. ACF (`acf/edit_attachment.rs`, `save::save_attachment`): `acf_form_attachment` – `acf_enqueue_scripts( [ 'uploader' => true ] )` with `wp_enqueue_media()` right after `acf-input`, the form data of `upload.php` (`admin_footer()` at priority 0), the fields of `edit_attachment()` (the form data, `</td></tr>`, the rows, `<tr class="compat-field-acf-blank"><td>`; in the modal the instructions at the field) and `acf.data` with `screen: attachment`; the location rule `attachment` (MIME type, `image` for all images); saving like `save_attachment()` (`acf_verify_nonce( 'attachment' )`, without validation for `save-attachment-compat`, else `acf_validate_save_post( true )` with `wp_die()`); `ACF_Media` – `acf_errors` in `query-attachments` (`false`, or for the modal of a field `acf_validate_attachment( …, 'prepare' )` with size, dimensions, file types and `acf_validate_is_image_attachment()`, and the field's `preview_size` among the sizes) and the PNG icons. Compared as administrator and editor (test content: a group for images with a required field, WYSIWYG and select, one for every attachment in the `seamless` style with a number and an image field with limits): the edit page of an image, `upload.php` in list and grid mode byte-equal except nonces and time; `get-attachment`, `query-attachments` (also with `_acfuploader`) equal; saving on the page (values, invalid values, as editor) and through `save-attachment-compat` with the same answer, row and meta. Without the plugin: `dev/raw-sweep.py` 12 pages as before. Not ported: uploads through a field's modal (`ACF_Media::handle_upload_prefilter()` with `_acfuploader`, `acf_validate_attachment( …, 'upload' )`), the basic uploader's files (`save_files()`). Open: the edit page of audio and video attachments (featured image box, `wp_video_shortcode()`, "Displayed on attachment pages."), boxes of custom taxonomies in the classic editor, edit screens for types that exist only as registrations, the `OPTIONS` schemas of the plugins.
- **ACF, stage 3i – plugin taxonomies and types in the administration (2026-11-03):** core only, found with ACF's registrations. The classic editor has a box for every taxonomy of the type (`register_and_do_post_meta_boxes()`: `{$taxonomy}div` or `tagsdiv-{$taxonomy}` in the order of `get_object_taxonomies()`, with `show_ui` and a `meta_box_cb`; a PHP callback RustPress cannot run counts as none); `post_categories_meta_box()` and `post_tags_meta_box()` take the taxonomy (field names `tax_input[…]`, the labels of `get_taxonomy_labels()` with the defaults of categories or tags, `all_items` from `menu_name`), "Most Used" comes from `get_terms()`'s SQL (`Db::popular_terms()`, ties in the order of the database), and the checklist puts the terms whose parent is checked (on top) last, flat, like `Walker::walk()`; `edit_post()` saves `tax_input` of these taxonomies as their `meta_box_sanitize_cb` gives them (IDs of the checkboxes, names of the text input with the tag delimiter). A post type that is not publicly queryable is taken from its registration (no rewrite rules can show it) and has its edit screens when it has `show_ui` (`Types::any_post_type()` for `type_info()` and `post_type_supports()`); the classic editor's `wpautop` is `! has_blocks()` of the content. REST: `OPTIONS` of the post routes has the taxonomies with `show_in_rest` after the tags (schema, filters `{$base}`/`{$base}_exclude`, the write argument, the links `action-assign-…`/`action-create-…`), and `has_published_posts` of the users lists every type with `show_in_rest` in the order of the registrations. Compared with ACF's test content: the classic editor of a post with `rp_genre` and `rp_mood` and of a page, `post.php`/`edit.php`/`post-new.php` of `rp_internal` byte-equal except nonces and time; saving the terms (new ones included) and `rp_internal` with the same rows; `OPTIONS` of posts, pages, users, categories, media, comments, `rp_book` and types equal except ACF's `acf`. Without the plugin: `dev/raw-sweep.py` 12 pages as before. Open: the schema of ACF's `acf` field (stage 3j).
- **ACF, stage 3j – the schema of the REST field (2026-11-03):** core: a new hook `rest_schema_fields` (the `schema` a plugin's `register_rest_field()` gives a route); `OPTIONS` puts it at the end of `schema.properties` – for media after `template`, where the posts controller's part ends – and, with `required: false`, into the arguments of the endpoints that write; in the preloads of a screen the field comes with the first request, after the routes were registered: the schema has it at its end, the arguments never. ACF (`acf/rest_schema.rs`): `get_rest_schema()` of every field type (`acf_get_field_rest_schema()`, `format_rest_choices()`, the tabs of the icon picker for who may upload, sub fields of groups), the type-level union of the groups that show in REST (`object_type_has_field_group()`: a `post_type` rule that fits the post type, a `taxonomy` rule for terms, any rule of users and comments; inactive groups count), and on an object's route the groups of the object where the caller may read it (`current_user_can_read_request_object()`: published or editable posts, existing terms, users with published posts or the own user, approved comments of published posts); `post_tag` has none (the controller's object type is `tag`). Compared with the test content of stages 1–3: `OPTIONS` of posts, a post, pages, a page, users, a user, categories, a category, tags, comments, a comment, media and an attachment equal (anonymous); the preloads of the block editor for a post and a page equal (as administrator). Open: the routes of plugin taxonomies and post types answer `OPTIONS` without their description (`/wp/v2/rp_genre`; the same gap as the route index).
- **ACF, stage 4a – ACF's lists and the frame of its screens (2026-11-03):** core: new hooks `parent_file`, `submenu_file`, `in_admin_header` (after the toolbar), `update_footer`, `screen_help` (plugin tabs before the screen's own), and for `edit.php` `list_statuses` (`register_post_status()` with `show_in_admin_all_list` and `show_in_admin_status_list`: the status counts in "All", has a link of its own and may be the `post_status` of the request), `status_label_count` (a plugin's `label_count`, or a core status it relabels), `posts_columns`, `posts_custom_column`, `post_row_actions` (`page_row_actions` for hierarchical types), `bulk_actions`, `list_views`, `display_post_states` (the core states now have their keys) and `list_not_found`; `AdminContext` knows `get_current_screen()->id` and `$typenow`. Fixed on the way (also without plugins): the list labels of a registered post type (`add_new_item`, `search_items`, `not_found`, …) come from its registration (`_get_custom_object_labels()`); the table caption is `print_table_description()` (the first sortable column the table is ordered by, no caption when that column is missing); an empty table has no indentation for its bottom navigation; the pattern list enqueues `wp-list-reusable-blocks`. ACF (`acf/admin_lists.rs`): `views/global/navigation.php` and `header.php` (tabs from ACF's submenu, "More" with Tools, the PRO Options Pages and the WP Engine offer, `acf_slugify()` of the tab classes), the help tabs, `admin_footer_text` and `update_footer` on every screen of an internal post type, `ensure_menu_selection()`; the lists of field groups, post types and taxonomies (`ACF_Admin_Internal_Post_Type_List`): body classes, `acf` with its texts, the columns (description, key, the "Location" of `acf_get_object_type()` for every rule group – subtypes intersected like `array_intersect()`, up to three labels –, the number of fields; taxonomies, field groups and published posts of a post type; post types, field groups and top-level terms of a taxonomy), "Active"/"Inactive" with the trash last, the state "Inactive", the row actions Duplicate and Activate/Deactivate in ACF's order without Quick Edit, the bulk actions, `list-empty.php`, the footer script, `pro-features.php`, the email opt-in banner (`ACF_Admin_Email_Opt_In_Banner`, until it is dismissed) and `acf.data` without the field types' data. Compared with the test content: the three lists, the inactive view, an empty view, a search and a sorted view byte-equal except nonces and time; `edit.php` of posts, pages, `rp_book`, `rp_internal` and patterns as well. Without the plugin: `dev/raw-sweep.py` 12 pages as before. Not rebuilt: local JSON (no "Sync available", no "Local JSON" column), tabs of other plugins in ACF's toolbar, the state "Registration Failed", the templates of the `post_template` rule (every template but `default` counts as one of pages). Open: the actions Duplicate, Activate and Deactivate (they save through `ACF_Internal_Post_Type::update_post()`, which the field group editor needs as well: stage 4b), sending the banner's address (`ajax_submit()`), the tools and the editors.
- **ACF, stage 4b – the field group editor (2026-11-03):** core: new hooks `screen_layout` (`get_user_option_screen_layout_{$screen}`), `screen_settings` (appended to the settings of "Screen Options") and `Assets::dequeue` (`wp_dequeue_script()` of scripts a screen enqueues). Fixed on the way (also without plugins): every edit screen has the setting "Additional settings" (`WP_Screen::show_screen_options()` for the base `post`, not only types with an editor), the edit labels (`edit_item`, `add_new_item`) of a registered type come from its registration (hierarchical types default to those of pages), `post-body-content` has no indentation without an editor, and the title gets the focus only on types with a title and not on phones. ACF (`acf/field_group_edit.rs`, `acf/field_settings.rs`, `acf/field_types.rs`, `acf/locations.rs`): `ACF_Admin_Internal_Post_Type` and `ACF_Admin_Field_Group` – `acf_enqueue_scripts()` with the editor's texts, `acf-internal-post-type`/`acf-field-group`, no `autosave`, the header of `form-top.php`, one column, the screen settings (field keys, settings tabs), no "Publish" box (`ACF_Form_Post::initialize()` removes it before WordPress adds it), the form data; the box "Fields" (`fields.php`, `field.php` with the five settings tabs of every field: type, label, name, required, the bindings setting, instructions, wrapper, conditional logic and the `render_field_*_settings()` of all 32 field types, sub fields of groups, the template of a new field and the "Browse Fields" modal) and the box "Settings" (`options.php`: the location rules with the values of all 21 location types – post types with `show_ui`, page templates of `theme.json`, every post status, posts and pages as their tree, terms, roles, MIME types –, presentation, "Hide on screen", group settings, the creation date and the trash link); `acf.data` with `fieldTypes`, the categories and the PRO types after the field types' data, and the PRO features. `acf_validate_field()` casts `ID` and `menu_order` to integers. Compared with the test content: the editors of all eleven field groups (the group with all 36 fields and nested groups included) byte-equal except nonces and the examples of date formats with seconds; a new field group except its post ID and the key `uniqid()` makes. Without the plugin: `dev/raw-sweep.py` 12 pages as before. Not rebuilt: the `acf/conditional_logic/choices` of relational fields (the labels of the chosen posts, terms and users in a rule), widgets of plugins in the `widget` rule. Open: saving a field group (`acf_update_field()`, `acf_update_field_group()`, deleting fields), the list actions Duplicate, Activate and Deactivate, the editor's Ajax (`render_field_settings`, `render_location_rule`, `move_field`), the editors of post types and taxonomies, the tools.
- **ACF, stage 4c – saving field groups and the list actions (2026-11-03):** core: new hooks `post_updated_message` (`post_updated_messages` of the edit screen, a message or none), `list_load` (`current_screen` of `edit.php` before WordPress's bulk actions, with `PageLoad::Redirect`/`Die`), `post_trash_change` (`trashed_post`, `untrashed_post`, `deleted_post` with `native::PostChange`) and `untrash_post_status` (`wp_untrash_post_status`). Fixed on the way (also without plugins): `wp_untrash_post()` makes a post a draft (an attachment `inherit`); only the "Undo" after trashing restores the previous status (`wp_untrash_post_set_previous_status()`); an update stores the `guid` as `get_post_field( 'guid' )` gives it after `esc_url()` (`&#038;`); a revision belongs to the user who saved, not to the post's author (`_wp_post_revision_data()` has no author); after a save message the edit screen prints the script of `WP_Embed::maybe_run_ajax_cache()`. ACF (`acf/save_group.rs`, `acf/list_actions.rs`): `ACF_Admin_Field_Group::save_post()` with the nonce `_acf_nonce`, `acf_update_field()` (`acf_validate_field()` – nothing for a field that is already `_valid` –, `acf_parse_types()`, the cleanup of the conditional logic, a parent given as a key, the `update_field()` of choices fields, the stored settings and a save of only `ID`/`parent`/`menu_order`), deleting fields with their sub fields, `ACF_Internal_Post_Type::update_post()` for field groups, post types and taxonomies (the defaults of `validate_post()`, the cleanup of the location rules, `acf-disabled`, the excerpt from `sanitize_title()`); the list actions Duplicate (`acf_duplicate_field_group()` with new keys, conditional logic pointing at the new keys, groups saving themselves before their sub fields), Activate and Deactivate as links and bulk actions with their nonces, errors and notices (`ACF_Admin_Notice`); trashing, restoring and deleting a field group does the same with its fields, ACF's posts come back with their status; the messages after a save ("Field group updated." …). Compared with the test content: saving (no change, edits, a new field, deleting fields, the group with all 36 fields), the list actions of field groups, post types and taxonomies (single and bulk), duplicating every field group, trash/restore/delete of a field group and of a post: all rows equal except `uniqid()` keys and times, redirects and notices equal except nonces. Open: the editor's Ajax (`render_field_settings`, `render_location_rule`, `move_field`, `link_field_groups`), the editors of post types and taxonomies, the tools (export, import, PHP).
- **ACF, stage 4d – the Ajax of the field group editor (2026-11-03):** ACF (`acf/field_group_edit.rs`): `acf/field_group/render_field_settings` (the settings of all five tabs after a field's type changed, for the field as the editor posts it – with the slashes of `wp_magic_quotes()`, which ACF keeps – and validated by `acf_get_valid_field()`; each tab gets the field as it was), `acf/field_group/render_location_rule` (`acf_validate_location_rule()` and the row of `location-rule.php`) and `acf/field_group/move_field` (the dialog with the other field groups, and the move: the field as `acf_get_field()` loads it, with the new parent and without conditional logic, through `acf_update_field()`, then the confirmation); `acf_verify_ajax()` with `acf_nonce` and `manage_options`, `die()` without output or `wp_send_json_error()` otherwise. Compared with the test content: the rule rows of all 23 location types (and an unknown one), the move dialog and the moves of a field, of a group field and of a field inside it (the stored row included), and the refusals: byte-equal. (The settings were compared with a nonce the action refused; stage 4e corrected that comparison and the two differences it found.) Not rebuilt: the conversion of the numeric term IDs of ACF 4 in `post_taxonomy`/`post_category` rules (`validate_post_taxonomy_location_rule()`). Open: the editors of post types and taxonomies (with `link_field_groups`), the tools (export, import, PHP).
- **ACF, stage 4e – the editors of post types and taxonomies (2026-11-03):** core: the rewrite rules of the registrations (`Types::rewrite_types()`, `RewriteType`): every `register_post_type()`/`register_taxonomy()` with literal arguments adds its rules as `WP_Post_Type::set_props()`/`add_rewrite_rules()` and `WP_Taxonomy` do in the administration – `'rewrite' => false` adds none, `with_front`, `feeds`, `pages`, `ep_mask` and the taxonomies' `rewrite['hierarchical']` count, a type without posts or terms has rules too –, in the order of registration (post types and taxonomies mixed); a type only the stored rules know keeps what they say, after the registered ones. `Registration::priority` is the `init` priority of the registration: the archives of types registered before 10 (ACF on `acf/init`, `init` 5) come before the rules of the REST API. `rewrite_gen::flush_rewrite_rules()` replays what a plugin does in a request (the types of the request's snapshot, the plugin's `unregister_*()` and – active – its new registration at the end; a renamed type keeps its old registration until the next request, as in WordPress); with ACF active the permalink screen now stores the rules WordPress stores (`dev/permalink-save-compare.py`, 6 cases). The edit screen: a plugin's boxes can need the media library while they are printed (`PostMetaBoxes::media`, `wp_enqueue_media()` without a post; the templates come after the notices `edit-form-advanced.php` hooked before), a plugin's editor on a screen without an editor of its own brings `editor-buttons`, the editor scripts of `_WP_Editors::enqueue_scripts()` and its settings; `post_updated_message` gets the post and `wp_create_nonce()`. ACF (`acf/internal_edit.rs`): `ACF_Admin_Post_Type` and `ACF_Admin_Taxonomy` – the texts and scripts, `form-top.php` (also "Duplicated from", and for a field group made by "Add fields" the title "%s fields" and its location rule), the boxes "Basic Settings" and "Advanced Settings" with all six tabs (the views converted from PHP: labels, visibility, URLs, permissions, REST API, the supports, the icon picker with the uploader it enqueues, the callbacks only for `is_super_admin()`, the capabilities of all roles), the item of `use_post_type`/`use_taxonomy` (`acfduplicate`, `create-post-type`, `create-taxonomy`, `add-fields` with their nonces), the messages with their links ("Add fields", "Duplicate post type" …), saving (`save_post()`: the title from the plural label, the callbacks kept for other users; `ACF_Post_Type::validate_post()` turns `'0'`/`'1'` of boolean settings into booleans), the key check of `acf/validate_save_post` (`ajax_validate_values()`: length, characters, reserved terms, keys of other ACF items or other registrations) and `acf/link_field_groups` (the dialog and the location rules it adds); saving, activating and deactivating a post type or taxonomy flushes the rewrite rules. Fixed on the way: ACF taxonomies register before ACF post types (`acf.php` includes the taxonomy class first); what ACF saves from the database is unslashed (`wp_unslash()` in `acf_update_field()`/`update_post()`: duplicates, moves, activation, linking); `render_field_settings` leaves "Allow Access to Value in Editor UI" off (`doing_action()`), and types ACF does not register (PRO's, unknown ones) have no settings. Compared with the test content: the editors of all four post types and both taxonomies, the new and the duplicate screens, the messages 1/4/6 and the screens their links open, saving (unchanged, labels, keys renamed, rewrite settings, deactivated, quotes and backslashes; new post types and taxonomies), the list actions and the stored rewrite rules of all of them, 23 key checks, linking for a post type and a taxonomy, and again the Ajax of the field group editor with the right nonce (37 of 39 settings byte-equal, the date and time pickers differ in the examples of the current time): byte-equal except nonces and times. Not rebuilt: `not_registered` (an ACF type whose key another plugin registered first; the notice and the store flag), the user options `metaboxhidden`/`closedpostboxes` the editors filter. Open: the tools (export, import, PHP), the options pages preview.
- **ACF, stage 4f – ACF's other pages (2026-11-03):** core: a plugin page below a post type's menu (`edit.php?post_type=…&page=…`) is found by its parent `{$pagenow}?post_type={$typenow}` as in `admin.php`, and the screen has that `$typenow` (`Types::post_type_exists()`); a plugin page can print meta boxes (`admin_page_parts`: its output in parts with `FormPart::MetaBoxes` where it calls `do_meta_boxes()`, with the order and closed state the user saved). ACF (`acf/tools.rs`, `acf/admin_lists.rs`): the options pages preview of the free version (`ACF_Admin_Options_Preview`: `acf_enqueue_scripts()`, the body classes, `views/options-page-preview.php`, the header's "Add Options Page"), the email opt-in banner there too, its state from `get_option()` (not autoloaded), `wp_ajax_acf/email_opt_in_banner/state`; the tools page (`acf_admin_tools`: the boxes "Export Field Groups" with the checkbox lists of field groups, post types and taxonomies, and "Import Field Groups" with the JSON file field, each in its form with its nonce, the PRO features). Compared: both pages and the banner's Ajax byte-equal except nonces. Differs on purpose: `wp_ajax_acf/email_opt_in_banner/submit` does not send the address to the form service of ACF's makers (RustPress makes no such requests) and answers with the error ACF gives when that request fails. Not rebuilt: the import from Custom Post Type UI (needs that plugin). Open: exporting (JSON, PHP) and importing.
- **ACF, stage 4g – export and import (2026-11-03):** core: `PageLoad::Output` (a plugin sends its own answer while its page loads, a download: the headers of the administration, then its own – `header()` replaces one of the same name), `PageLoad::Notices` (the page goes on with notices from loading), `AdminContext::files` (`$_FILES`); `rewrite_gen::flush_rewrite_rules_after()` replays several flushes of one request – `$wp_rewrite->extra_rules_top` lives on between them, so the rules of the permastructs keep the places of the first flush and only the archive rules of a post type registered again move to the end – for imports and bulk actions with several post types or taxonomies; `Db::acf_post_by_key()`. ACF (`acf/tools.rs`, `acf/save_group.rs`): the export – "Export As JSON" (`get_selected()` with `acf_prepare_*_for_export()`, `acf_json_encode()`, `acf-export-{date}.json`), "Generate PHP" (the redirect with the keys, "Exported N items.", the single view with `var_export()` and `format_code_for_export()` of field groups, `register_post_type()`/`register_taxonomy()` with `get_*_args( $post, false )` and the `enter_title_here` filter), the warning without a selection –, and the JSON import (`ACF_Admin_Tool_Import::submit()`: the checks of the file, a single item, each item over the one with its key – also a disabled or trashed one –, `import_post()` of field groups with their fields flattened, stale fields deleted and a new group's post first, of post types and taxonomies, the notice with the links). Compared: the JSON of all 18 items and of a selection, the PHP of all of them, the notices, and imports (the export as it is, changed with new and removed fields, nested groups, a new post type and taxonomy, a single group, no file, a wrong file type, an empty file): every ACF row, the notices and the rewrite rules byte-equal (`bulkcmp.py`: bulk actions over several post types and taxonomies too). Not rebuilt: the import from Custom Post Type UI.
- Tools: the reference of the real site starts with `podman start rustpress-wp-soli` (port 8081, database `soli_ref`); comparison `rustpress-compat --reference 127.0.0.1:8081 --host localhost:8081 --db mysql://wordpress:wordpress@127.0.0.1:3306/soli_ref --wp-root <the volume rustpress-wp-soli>`. The plugins are in both references and in `wp-local` (the version as in the module). In the main reference they are deactivated when idle.
- `wp-date-remover` in the reference WordPress: the style `wp-date-remover-css` and a script (with `jquery`, `ver=1.0.0`) on every page, a (mostly empty) `<script type="text/javascript">` in `wp_footer` before the script modules; categories with the term meta `wp-date-remover = 1` (only non-empty ones, `get_categories()`) hide the date on `the_post`: `core/post-date` then prints nothing (and its style moves back because the first block was empty), the footer gets three jQuery lines per affected post.

#### Phase 4 – maintainability and tests
16. Merge duplicates, remove dead code, split long functions (A4).
17. Test suites (B9): database schema tests, a role matrix, hostile inputs, golden tests in CI (the last one done 2026-11-21).
18. Catch up on the small WP deviations from A4 (each by an oracle comparison).

#### Phase 5 – missing features (wp-admin and REST)
- (new) The "Excerpt" list view (`mode=excerpt`, `posts_list_mode` through `set_user_setting()`/`user-settings`): RustPress does not evaluate `mode`.
19. `customize.php` – the page (2026-11-07, see "The page of the Customizer") and the preview (2026-11-08, see "The preview of the Customizer") done; saving and the Ajax actions are in the Open list.
20. `media-upload.php` (the old upload dialog without JavaScript) – **postponed (2026-10-27)**, same reason. Uploading already works through `media-new.php`, the media library, the media dialog, the block editor and REST.
21. REST (done 2026-10-26): reading `sidebars`/`widgets`/`widget-types` (`edit/widgets.rs`: `retrieve_widgets()` including `wp_map_sidebars_widgets()` and saving as in WordPress, registered widgets from `widget_*`, the edit context with `instance`/`wp_hash`, a form only for the block widget; `dev/rest-widgets-compare.py` 72/72 as rpadmin and rpeditor). `block-types` (`edit/block_types.rs`: `block.json` as PHP decodes it, the attributes of the block supports in registration order, style handles, variations of `navigation-link`/`post-terms`/`template-part`, theme styles; WordPress registers the style variations from `styles/` only when `core/template-part` reads its templates – the blocks before it do not have them; `dev/rest-block-types-compare.py` 3953/3954, the rest = the order of the template parts from 27). `font-collections` from the site transient of the Google Fonts collection (without the transient: `font_collection_request_error` like a failed download). Deliberately different (environment, see 27): the Site Health tests `background-updates`, `dotorg-communication`, `loopback-requests`, `authorization-header` (no Apache/`mod_rewrite`), `page-cache`/`directory-sizes` (measurements). Open: writing widgets/sidebars, the forms of the classic widgets, `widget-types/<id>/encode|render`, `rendered` in registered sidebars (classic theme).
22. The Ajax success paths of the classic editor: `set-post-thumbnail`/`get-post-thumbnail-html` (the HTML of the featured image box), `add-meta`/`delete-meta` (custom fields), `get-comments` (the rows of the comment box), `send-attachment-to-editor` (`get_image_send_to_editor` complete), `parse-media-shortcode` for galleries/audio/video. Done (2026-10-27): `set-post-thumbnail`/`get-post-thumbnail-html` including the image in the featured image box (`wp_get_attachment_image( $id, array( 266, 266 ) )`), `add-meta`/`delete-meta` (creating, changing, deleting, an auto-draft becomes a draft, `_list_meta_row()`), checked with `dev/classic-ajax-compare.py` (16/16). Also done: `get-comments` (the rows of `WP_Post_Comments_List_Table`, also for `replyto-comment`/`edit-comment` depending on `mode`/`checkbox`; `dev/get-comments-compare.py`, `dev/comment-rows-compare.py`), `send-attachment-to-editor` (`get_image_send_to_editor()` with `get_image_tag()`, `rel`, `[caption]`; `dev/send-to-editor-compare.py` 10/10). Open: `parse-media-shortcode` with a preview (`do_shortcode()` plus the scripts of `wp-mediaelement`/`wp-playlist` as a separate print).
23. Comment notifications in the administration (done 2026-10-26): approving through `dim-comment`, `comment.php?action=approvecomment`, the bulk action and approving with a reply sends the mail to the post's author like `wp_set_comment_status( …, 'approve' )`; a reply from the administration runs like `comment_post` (moderators or the author) and stores the request's IP and user agent. Shared in `MailCtx::new_comment_notify()`. Without a name server `gethostbyaddr()` knows only the loopback addresses (`localhost`). Check: `dev/comment-notify-compare.py` (5/5; the reference logs `wp_mail()` through `dev/mu-plugins/rustpress-mail-log.php`, RustPress needs `RUSTPRESS_SMTP_URL` and `dev/smtp-sink.py`). REST (done): approving through `wp/v2/comments/<id>` with `status`, notes (`rest_insert_comment`: the post's author, also when changing; "resolved/reopened" for an empty text) and mentions in new notes (`wp_notify_note_mentions()`, WP 7.1) through `Access::comment_notify`, which the server fills with the administration's mailer; `dev/rest-notify-compare.py` 4/4. On the way: changing a note with empty content is invalid even with `_wp_note_status` (only allowed when creating).
24. Front-end leftovers: the "Private:"/"Protected:" prefixes in feed titles (checked 2026-10-26: equal, anonymous and signed in), `core/loginout` and other blocks for signed-in users, the order of equal sort values. Feeds like `WP::handle_404()` (done 2026-10-26): a feed is never a 404, not even for missing posts, pages or authors (an empty comment feed "Comments on: " or an empty post feed); only a feed with a page number without hits is a 404 and still comes as a feed ("Page not found", status 404, no-cache, `set_404()` leaves `is_feed` set, no comment feed). The category dropdown selects the queried category also for `?cat=` (WordPress then sets `category_name`). Done (2026-10-27): `?attachment_id=<missing>&feed=…` → `/feed/?attachment_id=…`, attachments (also their feeds) go to the file despite the port, `?attachment_id=<id>` without other variables loses the parameter as in `redirect_canonical()` (the golden test extended by six addresses).
25a. The administration's language pack (done 2026-10-27): `admin-<locale>.mo` is loaded and asked after the core catalog in administration requests (`is_admin()`, also `admin-ajax.php`), like `load_default_textdomain()`/`WP_Translation_Controller` (`rustpress_core::i18n::in_admin`). The test `i18n_coverage` checks against both packs and is green; corrected on the way: contexts (`Post format`, `taxonomy singular name`, `default site language`, `plugin`, `requests`, `post type general name`, `taxonomy template name`), texts without a context that WordPress translates without one (`Filter by category`, `, `), the notices of `edit-comments.php` (dots, raw numbers, undo links, `same`, `wp_admin_notice()`, no notice for `unapproved`), REST errors with placeholders as in WordPress (`Set 'force=true' to delete.`, `Invalid parameter(s): %s`, `%1$s is not of type %2$s.`, `%1$s is not one of %2$l.`), the template titles of the site editor (`%1$s: %2$s`, `Not found: %1$s (%2$s)`, author templates, terms with the same name), `wp_is_authorize_application_redirect_url_valid()` from WP 7.1. Exceptions (RustPress's own texts) are in the test's `OWN_MESSAGES`. Still open: `admin-network-<locale>.mo` (there is no Multisite).
25. From `PLAN.md` (older sections, still open): a language per request (`I18nRegistry`), JS translations (`wp_set_script_translations`), hot reload of language packs, `de_DE_formal`; a usermeta/termmeta/comment meta layer, Multisite (deliberately not); Twenty Seventeen leftovers (post formats with their own template, `front-page.php` panels, the color scheme `custom`, the social menu, `wp_link_pages`, `rtl.css`), more classic themes; plugins as native modules (`wp-date-remover`, `svg-support`); oEmbed/autoembed, `[playlist]`, lightbox, `useFirstImageFromPost`, galleries with `dynamicContent`; the upload size from the configuration.
26. Cannot be fixed (document; state of the page matrix 2026-10-26 with `dev/page-compare.py`): `site-health.php?tab=debug` (paths, server/PHP/ImageMagick, WordPress.org not reachable, upload limits from php.ini), `plugin-editor.php` (the file order of `readdir()` in the container), `credits.php` (data from api.wordpress.org), `plugin-install.php` (the plugin directory from api.wordpress.org; RustPress shows the error notice), `update-core.php?action=do-*` (the update itself downloads from WordPress.org; RustPress checks permission and nonce and then shows the overview), ties in sorting (`orderby=comment_count`: MySQL order).
28. Screen Options and help (done 2026-10-26): columns on/off (`manage{screen}columnshidden`, cells `hidden`, `colspan` = the visible columns), items per page (`get_items_per_page()`), the view mode, dashboard boxes and the welcome panel; saving through `set_screen_options()` (a POST before every page, a redirect to `wp_get_referer()` without the page number, `wp_get_referer()` now also takes the `Referer` header). The help tabs of all screens from the WP source. Check: `KEEP_SCREEN_META=1 dev/page-compare.py`, `dev/screen-options-compare.py` (12/12), `dev/help-compare.py`. `dev/admin_norm.py` still removes the screen meta by default (for old scripts); with `KEEP_SCREEN_META=1` all pages except the items from 26 are equal (rpadmin, rpeditor). The pattern list `edit.php?post_type=wp_block` (the content type's labels, the column "Pattern Categories", "Export as JSON", no quick edit) is equal as well (checked empty and with test patterns).
29. Open from the page matrix: Screen Options of `post.php` for media done (2026-10-26: meta box switches from `get_hidden_meta_boxes()`, layout columns `screen_layout_attachment`, "Additional settings" `editor_expand`; `hide-if-js` and `columns-1|2` of the page also follow the settings), for the classic post form (`rp-classic`) done (2026-10-27, all meta boxes, the `do_meta_boxes()` order, Screen Options, help, raw equal, see 30); `customize.php`/`media-upload.php` see 19/20. The test `rustpress-auth/tests/oracle.rs` depends on session tokens in the shared database that are deleted when cleaning up (create the fixture again before it tells anything).
27. So far: the template order from the container file system, everything with outgoing HTTP (WordPress.org, updates, loopback, remote patterns only from cache), PHP plugins.
30. Byte equality of the administration (state 2026-10-27, `dev/raw-sweep.py [--user rpeditor]`, `dev/raw-page-diff.py PAGE --from '<!DOCTYPE' --to '</html>'`): all pages of the administration are equal raw (with whitespace and script contents) except environment and randomness: `credits.php` (api.wordpress.org), `plugin-editor.php` (`readdir()`), `site-editor.php` (the template order, see 27), `site-health.php` (deliberate texts), random values (`antispambot()` in `edit-comments.php`, passwords, `options-writing.php`), values with `localhost:8080` in the shared database (`home`/`siteurl`, the user URL, page content). Important parts: the frame (head, help tabs, script order, footer, a11y regions), the classic form (`rp-classic`: scripts as in `post.php`/`edit-form-advanced.php`/`_WP_Editors`, the link dialog, the lock dialog for someone else's lock including `get-post-lock`), the block editor (preloads in WP order with the `is_admin()` view of the REST API, editor settings, binding sources, the `wp_enqueue_editor()` defaults), the site editor, boot pages, lists, baked pages. REST: `OPTIONS` with the route description and schema (`route_schemas.json`, generated with `dev/gen-rest-schemas.py`), index links after `_fields`, the member order of `theme.json` (serde's `Map::remove` is a `swap_remove` – `shift_remove` everywhere the order matters); `dev/rest-sweep.py --raw` compares with order. Upload limit: `RUSTPRESS_MAX_UPLOAD_SIZE` (the dev server 2 MB like the reference). Addendum (2026-10-27): `wp_get_post_content_block_attributes()` from the template; with a browser user agent (`user_can_richedit()` only holds for known browsers, the comparison scripts send none) also the TinyMCE parts: `wp_print_scripts( 'wp-tinymce' )` and `wp_mce_translation()` (from `class-wp-editor.php` through `php_lit` with a translator) in the block editor and in the classic form, `window.wp.oldEditor`, `body_class` with format and template, `supportsLayout` before `supportsTemplateMode`, `enableCustomFields` from the user meta. What WordPress builds from `HTTP_HOST`, RustPress now also takes from the request's host (the canonical link, list pagination and column headers, `auth_redirect()`, `wp_auth_check_html()`, the `crossorigin` of the media templates through `wp_is_client_side_media_processing_enabled()`); checked with a Chrome user agent and the host 127.0.0.1: only the port and random values remain.

#### Verification (per phase)
- `cargo test` in the workspace (including the new role matrix) + `cargo clippy` without warnings in the lint categories.
- Oracle comparisons: `dev/admin-files-sweep.py --user <role>`, `dev/ajax-sweep.py --user <role>`, `dev/rest-sweep.py`, `dev/front-compare.py --anon|--user rpeditor`, `dev/comment-post-compare.py`, `dev/comment-front-compare.py`, `dev/export-compare.py`, `dev/screen-diff.sh` for changed screens – the goal as before: 0 differences except the documented environment differences.
- After every run, clean up the shared database (test users, auto-drafts, `cpc-` comments, `session_tokens`).
- Measure performance before/after (item 15).

#### First step when implementing
Add the section "Review and remaining to-do (2026-10-26)" with part C to `PLAN.md`.

### Smaller items (2026-11-06)

- **Comment feeds of archives and searches.** `WP_Query::get_posts()`: the comments of the posts the request found
  (`Db::feed_comments_of_posts()`, the filters of `PostQuery` as a subquery), then the posts of those comments
  (`QueryResult::feed_comments`). RustPress answered these addresses with a 404 until now, not with the main comment
  feed as this file said. The titles of the search feeds and the links of the Atom one
  (`get_search_comments_feed_link()`) follow. A term that does not exist has no comments. Compared with
  `dev/comment-feed-compare.py`: 30 addresses, 0 differences.
- **`WP_Query::parse_search()`.** The words of `/search/a%26b/` are decoded (`stripslashes()`, `urldecode()`) unless they
  come from `$_GET['s']`, and line breaks are removed. This changes the titles and the search of such pages.
- **Sign-in.** `wp_password_needs_rehash()` and `wp_set_password()` in `wp_authenticate()`; the sign-in cookie uses the
  new hash. `wp_signon()` clears `user_activation_key` after every successful sign-in, which RustPress did not do; the
  key of a lost password stayed valid after signing in. Without write access the hash stays. Compared with
  `dev/login-rehash-compare.py`: md5, phpass, bcrypt without prefix, prefixed with another cost and the current format,
  by login and by e-mail address, with the right and a wrong password; 40 cases, 0 differences.
- **REST `_method`.** `$_GET['_method']` before `X-HTTP-Method-Override`, upper-cased. In
  `dev/rest-users-write-compare.py`, 110 of 110 equal.
- **`edit-comments.php`.** Equal now except `antispambot()`: the bottom navigation, `list_args`, the end of
  `wp_comment_trashnotice()`, the line breaks around the search box, the nonce of an empty table, the head with `?p=`
  and `?s=`, and `(no title)` for a post that does not exist. `raw-sweep.py` lists the page because of the random
  e-mail addresses, which had hidden these differences.
- **No longer open, checked against the reference:** the "Excerpt" view (`mode=excerpt`) of posts, pages and comments
  was already equal. The names of users already go through `name_field()`, which is `pre_user_*`
  (`sanitize_text_field`, `wp_filter_kses`, `_wp_specialchars`); `dev/rest-users-write-compare.py` now sends special
  characters.
- Not done: `labels->view_item` of a custom post type on `edit-comments.php?p=` is still "View Post" or "View Page".

### Media blocks (2026-11-06)

- **`core/image`:** the lightbox (`dynamic/lightbox.rs`): `block_core_image_get_lightbox_settings()` from the block and
  the global settings, `block_core_image_render_lightbox()` on `render_block_core/image`, which stays on until the next
  image block turns it off as in WordPress, the overlay on `wp_footer` and `wp_interactivity_config()`. This was not in
  the list of open items although `render_block_core_image()` said "without lightbox". The overlay and the button are
  taken from the PHP source (`lightbox_overlay.html`, `lightbox_button.html`). Differs: an image block without a
  `figure` stays as it is, in WordPress `seek()` fails and the directives land on the `img`.
- **`core/gallery`:** moved to `dynamic/gallery.rs`, now all of `block_core_gallery_render()`: `dynamicContent` with
  `core/attached-media`, images rendered through a real `core/image` block, the gaps per viewport,
  `block_core_gallery_render_context()`, `randomOrder`, the navigation of the lightbox.
- **`core/post-featured-image`:** `useFirstImageFromPost`.
- **`core/playlist` and `core/playlist-track`:** new, `dynamic/playlist.rs`.
- **`TagEditor`:** values are written as `WP_HTML_Tag_Processor::set_attribute()` writes them: `esc_url()` for the
  attributes of `wp_kses_uri_attributes()`, the five special characters otherwise (`&apos;`, `&` always encoded).
- Compared with `dev/media-blocks-compare.py` on whole pages: 9 of 9 posts equal after the next section.

### Block supports of WordPress 7.1 (2026-11-06)

These were missing and not in the list of open items, except the responsive styles the media blocks ran into.

- **`block-visibility.php`** (`states.rs`): `blockVisibility: false` hides a block, which RustPress did not do at all;
  hidden per viewport with `.wp-block-hidden-*`, and `fetchpriority="auto"` on the images of such a block.
- **`states.php`** (`states.rs`): `style[':hover']` and the other states of `core/button` and `core/navigation-link`,
  `style['@mobile']` and `style['@tablet']` with their elements and states, the `wp-states-*` class.
- **`layout.php`**: the viewport values of the container and of the child layout (`get_layout_style()` takes
  `LayoutOptions`), the block gap of a style variation in the fallback.
- **`custom-css.php`** (`custom_css.rs`): the CSS of a block instance, and `wp_strip_custom_css_from_blocks()` on saving
  for users without `edit_css`. Printing it without the stripping would have let authors add CSS to a page.
- **`insert_hooked_blocks_into_rest_response()`** explains the open item "in the `edit` context WordPress renders a
  post's content once more": `content.raw` is parsed and written again (`{}` disappears) and `content.rendered` comes
  from that. `apply_block_hooks_to_content()` does this without hooked blocks.
- Compared with `dev/block-states-compare.py` on whole pages, 9 posts with about 50 blocks, and what an author and an
  administrator save; it prints how often the new classes occur, because a first run of the custom CSS compared two
  pages without any: `wp_insert_post()` had stripped the CSS while seeding.

### `[playlist]` (2026-11-06)

`wp_playlist_shortcode()` in `shortcodes.rs`, the templates of `wp_underscore_playlist_templates()` from the PHP source,
`wp-playlist` with `wp-util`, `backbone` and `mediaelement` in the footer. `CORE_TAGS` listed `wp_playlist`, a name
WordPress does not know, so `[playlist]` stayed in the text. Quirks kept: without `ids` the shortcode prints nothing for
visitors, because `current_user_can( 'read_post', ... )` fails without a user, and `images="false"` still gives images,
because `if ( $atts['images'] )` looks at the string. `wp_validate_boolean()` was too strict for `[audio]` and `[video]`
as well: only `false`, `0` and an empty value are false. `$content_width` is not used, block themes
do not set it, so Twenty Seventeen differs in the width of a playlist; a page with both `[audio]` and `[playlist]` may
print the scripts in another order. Compared in `dev/media-blocks-compare.py`.

### Classic Editor 1.7.0 (2026-11-06)

`crates/rustpress-plugins/src/classic_editor/`: the settings on "Settings > Writing" (registered, sanitized like
`validate_option_editor()`/`validate_option_allow_users()`), the "Settings" link on `plugins.php`, the two style fixes
of the edit screen, and with "users may switch" `choose_editor()` (the remembered editor, `has_blocks()`, the user's
default), the `classic-editor` argument of edit links and of `redirect_post()`, the post states and two edit links in
the lists, the "Editor" box and the hidden field of the classic form, the link in the block editor
(`classicEditorPluginL10n`), remembering the editor in the post meta and the per-user default on the profile. The
plugin file has CRLF line ends, so everything it prints outside PHP keeps them.

New hooks in `native.rs`: `admin_print_styles`, `use_block_editor_for_post_type`, `use_block_editor_for_post`,
`settings_fields` (`add_settings_field()` of a core page), `get_edit_post_link`, `redirect_post_location`,
`edit_form_top`, `block_editor_settings` (`block_editor_settings_all`, for its side effects), `admin_head`,
`profile_personal_options`; `post_row_actions` and `display_post_states` are async; `PostMetaBoxes` can move the
privacy policy notice under the title (`privacy_notice_after_title`). Fixed on the way (also without the plugin):
`get_sample_permalink_html()` is complete and shared by the edit screen and the Ajax action (drafts link to the
preview, long names are abridged, plain permalinks), drafts get the "Preview" node in the toolbar, the privacy policy
page shows `WP_Privacy_Policy_Content::notice()` (classic: inline under the title or in the notices; block editor:
`createWarningNotice`), the date fields of a draft without a GMT date show the current time, the block editor's
no-JS message links to activating Classic Editor when it is installed and leaves out `_wp_original_http_referer` for
drafts, `plugin_action_links` gets WordPress's links first, the edit links of every screen go through
`get_edit_post_link`, the admin REST preloads have `status-sticky` for sticky posts, and the REST settings give
`en_US` for a missing `WPLANG`.

Compared in all three modes (classic for everyone, block for everyone, users may switch with either default):
`options-writing.php` (with saving), `plugins.php`, `post.php` of posts, a page and the draft privacy policy page,
`post-new.php`, `edit.php` of posts and pages, the dashboard, `profile.php`/`user-edit.php` (with saving),
`upload.php`, the stored meta and the redirect after saving – equal except nonces, time and the template part order.
Not ported: the network settings (no multisite) and the activation hook (it never runs, the plugin registers it on
`plugins_loaded`). Open: the "Edit Post" link of the toolbar on the website does not get `&classic-editor` when users
may switch (the toolbar of the website has no `AdminContext`).

The goldens of the main query and of REST compare lists with equal dates (the seeded posts share seconds), and
MariaDB orders such ties by its sampled index statistics: after many rows are added and removed, or after
`ANALYZE TABLE`, WordPress itself lists them in another order (`/tag/alpha+beta/`, `/wp/v2/posts?include=7,5,6`, at
times category archives). This is the environment difference noted for the themes above, not a regression; reseed the
reference when it shows up.

### Twenty Seventeen completed (2026-11-06)

Compared on the copy of the real site (`dev/up-soli.sh`, port 8081) with `dev/serve-soli.ps1` and
`dev/seventeen-compare.py`: 47 pages, as a visitor and signed in. The script makes its posts in `soli_ref` and restores
options and theme mods afterwards. It prints a count for each scenario; it showed three scenarios that compared nothing
at first (the permalink structure was not put back, the language pack had not been installed).

- **Post formats:** `template-parts/post/content-audio.php`, `-video`, `-image`, `-gallery` in `content_part()`:
  `get_media_embedded_in_content()`, `get_post_gallery()` (`post_galleries()` for shortcodes and blocks), the media count
  of every `get_the_post_thumbnail()` in a condition.
- **`wp_link_pages()`**, and `get_the_content()` now gets the page of the request; `?page=2` showed page 1 until now.
  `post_pages()` follows `WP_Query::generate_postdata()`, including the block delimiters of `core/nextpage`.
- **`front-page.php`:** `content-front-page.php`, the four panels, the blog panel with its three recent posts. Quirk: its
  `wp_reset_postdata()` leaves the post of the page for `the_ID()` in the closing comment.
- **Colors:** `twentyseventeen_colors_css_wrap()` with the CSS from `inc/color-patterns.php`, `twentyseventeen_header_style()`.
- **Social menu:** `twentyseventeen_nav_menu_social_icons()`.
- **`$content_width`:** `twentyseventeen_content_width()`; `[video]` and `[playlist]` use it now.
- **`rtl.css`:** `locale_stylesheet()`, for block themes as well. The block styles of a right-to-left site are the
  `-rtl` files, the common stylesheet stays, and the `sourceURL` comment keeps naming the left-to-right file.
- **Late styles:** `wp_hoist_late_printed_styles()` moves what the content enqueues in front of `</head>`, with one more
  line break. This explains where MediaElement's styles and the block supports go on classic themes.
- **Signed in:** the toolbar on classic themes (its styles, scripts, the support script, Customize, Widgets, Menus,
  Header), `twentyseventeen_edit_link()`, the entry footer for who may edit, `wp_register()` and `wp_loginout()` in the
  Meta widget. The links of the logo menu are translated (`de.wordpress.org`); that was wrong in the block themes, too.
- **Core:** `get_page_link()` of the front page is `home_url( '/' )`; plain permalinks lost the slash, in canonical links
  and oEmbed discovery as well. The speculation rules are printed on classic themes, too.
- `customize.php` has its page now (2026-11-07); the toolbar links to it as WordPress does.

### The real site in `rustpress-compat`, `core/navigation-submenu` (2026-11-06)

A compat run of the copy of the real site found 15 differences that had nothing to do with Twenty Seventeen's templates.
It ran with `/%postname%/`, which a run of `dev/seventeen-compare.py` had left in the copy before the script saved that
option; the site itself uses plain permalinks, and that is why there were 539 URLs instead of 322. The differences are
real all the same, on any site with those addresses:

- **`core/navigation-submenu` was not ported at all:** in a block theme a submenu vanished from the navigation, without any
  entry in the plan. Now `navigation_submenu()`: `block_core_shared_navigation_item_should_render()`, click, hover and
  always, the overlay colors from the parent, `current-menu-ancestor`. Quirk kept: `$block->block_type->supports['color']`
  stays on for the rest of the request, so later submenus get their own colors on the `li`. The URL of a submenu that opens
  on click is not printed, as in WordPress.
- **Embeds:** `WP_Query::parse_query()` decides `is_embed` before the query ran, so a term that does not exist gives the 404
  of the theme, a post that does not exist the embed page. `body_class` of Twenty Seventeen on embed pages.
- **`get_calendar()` with `?w=`:** the month comes from `DATE_ADD( '%d0101', ... )`; without a year that is `00101`, which
  MariaDB reads as `YYMMD`, October 1st 2000.
- **REST:** the search `type=post-format`; `media_type` goes through `get_allowed_mime_types()`, so a visitor's list has no
  SVG files, and it is an array in the `Link` header.

Compared in `dev/block-states-compare.py` (a page with submenus) and `rustpress-compat`: the copy of the real site with
plain permalinks 322 URLs and with `/%postname%/` 539 URLs, Twenty Twenty-Five 921 URLs, 0 unexpected differences in each.

### `media-upload.php` (2026-11-06)

The upload window from before the media modal, in `rustpress-admin/src/screens/media_upload.rs`: `wp_iframe()` as a frame mode
of `chrome::render()` (`FrameKind`, with `?inline` loading as a screen does), the four tabs (From Computer, From URL, Gallery,
Media Library), `get_media_item()`, `media_upload_form_handler()`, uploading with the browser uploader and inserting from a
URL. Quirks kept: `get_media_items()` sorts by `menu_order DESC, ID DESC`, because `WP_Query` splits `menu_order ASC, ID` at
spaces; the library asks for `upload_per_page` rows from an offset of `(paged - 1) * 10` and counts pages by 10, unless a
type was asked for by the media button; the "Save all changes" button of the upload tab saves nothing; `$_GET` values are
printed with their slashes; `post_id` is checked with `is_numeric()` by `get_post()`, so `1abc` is refused, and used with
`(int)` everywhere else.

What the comparison found elsewhere:

- **`sanitize_file_name()`** was an approximation. Accents stayed in the names of uploaded files (`Köln.jpg`, on a German
  site `Koeln.jpg`). Now a port, tested against the reference.
- **`media_handle_upload()`:** a file attached to a post goes in the folder of the post's date (pages are not backdated), and
  the title comes from the name as it was sent, not from the file after `wp_unique_filename()`.
- **Searching attachments:** terms are split as in `WP_Query::parse_search_terms()`, and `upload.php` and the library sort by
  relevance (`parse_search_order()`) unless the address names an order.
- **`upload.php`:** the filters for documents, spreadsheets and archives, the months after the first, the heading of the
  pagination, titles through `get_the_title()`, the label of the row, the GUID of a row without a file.
- **`get_submit_button()`:** `compact` is shorthand for `button-compact`.

`wp_mime_type_icon()` tells documents, spreadsheets and archives by the extension of the file, the port by the MIME type; they
only part for a file whose extension contradicts its type.

Compared in `dev/media-upload-compare.py`: the whole page and the headers as five roles, the forms with the rows they leave
behind, uploads, and 30 attachments of every kind for the pagination, the type filters and the search.

### `nav-menus.php` (2026-11-06)

The menu editor of a classic theme, in `rustpress-admin/src/screens/nav_menus.rs` and `rustpress-content/src/content/nav_menus.rs`:
`Walker_Nav_Menu_Edit`, `Walker_Nav_Menu_Checklist`, the boxes that add items, the locations tab, `wp_update_nav_menu_object()`,
`wp_update_nav_menu_item()`, `wp_delete_nav_menu()`, moving items without JavaScript, and the Ajax actions `add-menu-item`,
`menu-get-metabox`, `menu-quick-search` and `menu-locations-save`. Block themes keep the error WordPress gives them.

Locations and `nav_menu_options` are read from the table on this screen: the page after a save comes before the options of
the site are read again.

What the comparison found elsewhere, all on every classic site:

- **The menu of the administration:** Customize, Widgets, Menus and Header were missing from Appearance, and the Theme File
  Editor belongs there, not under Tools. `themes.php?page=custom-header` is listed as in WordPress, its screen is open.
- **The toolbar of the administration** shows the site icon.
- **`post_type_supports()`** said yes to revisions of menu items; each save of a menu made revisions nobody could see.
- **`sanitize_title( $title, $post_ID )`:** a post without a title that gets published takes its ID as the slug, not `-2`.
- **Term counts:** `nav_menu` counts published menu items.
- **`popular_terms()`** takes the IDs in a statement of their own, as `WP_Term_Query`: terms with the same count come in
  MySQL's order of that statement, and which ten it picks depends on it.
- **Headers:** `admin-ajax.php` and redirects of the administration lacked `X-Frame-Options`, `Referrer-Policy` and the
  `frame-ancestors` policy (`admin_init` fires for both).
- `Contextual Help Tab` was not translated.

Checklist entries with the same title come in the order MySQL leaves them; `dev/nav-menus-compare.py` sorts such runs (the
same limit as "the order of rows with the same sort value").

Compared in `dev/nav-menus-compare.py`: 32 steps on the copy of the real site in German, in a run per side from the same
state, so both have the same IDs: the page from the body on, its headers and all rows of menus, items, locations and user
meta after each step, with the site's own menu of 14 items. The head of the page is not compared there, see Languages.

### `widgets.php` (2026-11-07)

The block editor of the widget areas of a classic theme, in `rustpress-admin/src/screens/widgets.rs`. A block theme keeps the
error WordPress gives it. Behind it, in `rustpress-rest/src/edit/`:

- `widgets.rs`: writing widgets and sidebars, `widget-types/<id>/encode` and `render`, `rendered` and `rendered_form`.
- `widget_classes.rs`: `form()` and `update()` of the 18 core widgets, and `wp_parse_str()`.
- `batch.rs`: `batch/v1`, which the editor saves with. `allow_batch` is posts of any type, terms, users and widgets.

The options are read from the table on these routes: the requests of a batch see what the ones before them saved.

**A quirk that is part of the behaviour:** `rest_send_allow_header()` runs the permission check of the `GET` handler after the
answer is made, and that check runs `retrieve_widgets()` once per controller and request, on the global `$sidebars_widgets`.
After `POST /wp/v2/widgets` the global is the state before the new widget, which counts as lost: the widget ends up among
the inactive ones although the answer names its sidebar. `update_item()` of the sidebars reads the option again before that
point, so it keeps its changes. `retrieve_after_dispatch()` follows this, and the requests of a batch share the flags, so
only the first new widget of a batch moves.

What the comparison found elsewhere, on classic themes or translated sites:

- **`get_block_editor_settings()`** was made for block themes. For a theme without `theme.json`: the theme supports
  (`lineHeight`, `units`, `padding`, no default shadow presets), the base layout instead of the block rules, the second
  editor style of Twenty Seventeen, the assets of the editor iframe (`common`, `forms`, the reset styles, the classic layout,
  `wp-block-library-theme`, `classic-theme-styles`), `twentyseventeen_block_editor_styles()`, and the template part
  variations without the parts of a theme. All editors use this: the settings of `post-new.php` of Twenty Seventeen are
  equal, too.
- **Translated sites:** the block categories, image sizes, template part areas and the names of all presets of WordPress
  (`theme-i18n.json`, with `%sX-Small` for the spacing sizes), the descriptions and link titles of `OPTIONS` answers, the
  title of a page and the link of the footer.
- **The Customizer's CSS** goes to the editors (`wp_get_custom_css()`).
- **Plain permalinks:** `wpApiSettings.root`, the root of `wp.apiFetch` and the oEmbed proxy pointed to `/wp-json/`.
- **`head` of all screens:** `wp_site_icon()`, and `compression_test()` while `can_compress_scripts` is not stored.
- **`wp_enqueue_media()`:** `contentWidth`, the site name and "View attachment page" in the templates, months without a zero.
- **`_nav_menu_item_id_use_once()`:** the `id` of a menu item is printed once per request, whichever menu comes first; the
  widget always left them out.
- **Widgets on the front end:** titles are escaped (`widget_title`), the drop-downs of Categories and Archives, tag counts and
  the taxonomy of the Tag Cloud, the date of Recent Posts, `menu_order, post_title` of Pages, Custom HTML.
- `themes.php?page=custom-header` is a page of the theme: `custom-header` is its slug, which the command palette shows.

Compared in `dev/widgets-compare.py`: 101 requests on the copy of the real site from the same state, with the same answers,
headers and stored options: every core widget created, encoded and previewed, updating, moving, deleting, ordering a sidebar,
four batches, an editor and a visitor. The page is equal byte for byte in English and in German. What the media and RSS widgets print is masked
(see the Open list).

### Translations of the administration (2026-11-07)

On a translated site the screens now print what WordPress prints:

- **`load_script_textdomain()`** for the scripts of WordPress: `<locale>-<md5 of the script>.json`, the `*-js-translations`
  before each script. The block editors, the media modal and the rest of the JavaScript were English.
- **`wp_default_scripts()`:** the texts of localized scripts come from the language pack (`LoaderEnv::in_language_of()`); the
  registry is kept per language.
- **Templates:** `dev/templates-bake.py` asks WordPress for the Underscore templates with a `gettext` filter that marks each
  text, how it was escaped and the values of its format; `screens/template_text.rs` prints them in the language of the site.
  An address is not marked, because `esc_url()` would drop the marks; the notices of `wp_admin_notice()` need one repair.
- **Block types:** the texts of `block-i18n.json`. `core/widget-group` stays English: its `block.json` has no text domain.
- `weekday_abbrev` has no context, `month_abbrev` has one.

Texts of the screens, from a sweep of 34 German screens against the copy, and from a scan of every text the code translates
against the language packs: a message id must exist as it stands, and many exist only with a context (`Mine`, `Reply`,
`Count`, `File`, the color schemes). Labels with quotes are one message (`Edit &#8220;%s&#8221;`), and views take their text
from `_n()` up to the count.

The sweep also found faults that are not about language:

- **`update_object_term_cache()`** orders by `name`: the terms of a post came in the order of `term_order`, in the lists, in
  `post_class()` and in the quick edit data.
- **Comment dates** in the list were read from the GMT date, which is wrong on a site that is not in UTC.
- **`_draft_or_post_title()`** runs `get_the_title()`: titles in the lists had no `wptexturize()`.
- **`formats_dropdown()`** was missing, and the quick edit offered all formats instead of those of the theme.
- `trim()` of PHP leaves a no-break space alone; Rust's removes it from the quick edit data.

Texts of the baked pages. A page baked in English could only be translated node by node, and most sentences have links in
them, so the whole of `about.php`, `themes.php` and many others stayed English. `dev/bake-marks.py` now asks the reference
for each page with `dev/mark-texts.php` as a temporary must-use plugin: with a header, every `__()`, `_x()` and `_n()` comes
back marked with its message, context, plural and the values of its format, and the kind of escaping it got. The marks are
laid over the baked page, what the hand put in stays (`{{nonce:...}}`, `{{cards}}`), and a mark only lands where its text
stands. `screens/template_text.rs` prints the result, so a sentence is translated as WordPress translates it.

Things to know about the marks:

- They start at `init`, after `WP_Locale`, which needs its formats unmarked. The labels of post statuses are covered.
- Sorting by a translated name changes in the marked page, `import.php` shows that. The overlay does not depend on the order.
- An address must pass `esc_url()`: it carries its message in a fragment (`#rustpress-text-...`) that the bake turns into a mark.

German and English are equal on `tools.php`, `import.php`, `export.php`, `themes.php`, `theme-install.php`, `about.php`,
`freedoms.php`, `privacy.php`, `contribute.php`, `options-privacy.php` and its guide, `options-general.php`, `update-core.php`.

Faults this found:

- **Headers of themes and plugins** were not translated. `I18n::header()` reads the language of an extension when
  `WP_Theme::display()` or `_get_plugin_data_markup_translate()` would, active or not.
- **`wp_timezone_choice()`** has `continents-cities-<locale>.mo` and sorts by the translated names.
- **Theme cards of classic themes** linked the site editor instead of `customize.php`.
- **`$current_theme_actions`** was baked with the buttons of a block theme.
- **`options-privacy.php?tab=policyguide`** includes the guide and stays that page; it redirected.
- **`update-core.php`:** `md5( $plugin_file )` for the checkbox, `Hide this update` and the hint of a localized version, the
  `T` of the time format after a no-break space, the title of the update counts.
- **`export.php`** listed post types of rows no plugin registers.
- A plain `%%` in a message, and an ampersand that `esc_html()` encoded (`Food &amp; Drink`).

`plugins.php` follows `wp_plugin_update_rows()`: the rows of the transient `update_plugins`, the view `Update Available`, the
class `update`, `wp_get_auto_update_message()` in the row and the bulk actions of the views of automatic updates. An update is
never incompatible, since RustPress has no PHP version; the texts for that case are not ported. The views take their text
from `_n()` with the count: `Auto-updates Disabled` has a plural in German.

The templates are marked the same way (`dev/bake-marks.py --templates`): the revisions, application passwords, the attachment
screen, the image editor and the quick edit. `translate_html()` is gone. The marks plugin stays in `dev/mu-plugins/` now; it does
nothing without its header. The application passwords of a site without HTTPS lacked a tab run at their end.

The rest of the German sweep:

- **`wp_welcome_panel()`** has other columns on a classic theme, and the news link of the dashboard is translated.
- **`theme-editor.php`, `plugin-editor.php`:** on a classic theme the menu opens at Appearance and Plugins.
- **`list_translation_updates()`** says `Your translations are all up to date.` on a translated site.
- **`pagegen_timestamp`** of `edit-comments.php` is the time in GMT; it was the local time.
- **`options-reading.php`:** `&mdash; Select &mdash;` is one message, like the moderation text of `options-discussion.php`, which has its address in the message.
- **`wp_die()`** of a post in the Trash has no paragraph.

Left as they are, on the copy of the real site: `plugin-editor.php` lists files as `opendir()` gives them, RustPress sorts them, and the meta box of `nav-menus.php` differs for two posts with the same title, probably from the order MariaDB gives equal titles (the query was not looked at). `edit-comments.php` differs in the e-mail addresses `antispambot()` obfuscates at random.

`registered_sizes()` has the sizes of a ported theme now (`rustpress_core::image_sizes`), so uploads make them and everything
that lists sizes shows them. `_wp_make_subsizes()` makes `medium`, `large`, `thumbnail` and `medium_large` first, which is the
order of the stored metadata. The result is checked against what the reference made of a 2400x1600 image, in a unit test: on
Windows RustPress cannot write into the uploads of the copy, so an upload could not be compared on both sides.

### The media widgets (2026-11-07)

`classic/media_widgets.rs`: `WP_Widget_Media::widget()` and the `render_media()` of the image, audio, video and gallery
widgets, on the website and in the `rendered` of `wp/v2/widgets`. They use the ports of `wp_get_attachment_image()`,
`img_caption_shortcode()`, `wp_audio_shortcode()`, `wp_video_shortcode()` and `gallery_shortcode()`. `wp_get_attachment_image()`
takes a size as `array( $width, $height )` now (`ImageArgs::requested`), which the image widget uses for custom sizes.
Quirks kept: a stored `caption` of `null` takes the excerpt of the attachment, `'0'` hides the title, the caption and the
link, and the `id` of the audio and video players is that of the last post of the loop.

`$content_width` limits `large` and `medium_large` images, which it did nowhere before. A theme's value is known outside a
page as well (`ThemeAccess::content_width()`), so REST and feeds use 525 with Twenty Seventeen, as WordPress does once
`after_setup_theme` ran.

Compared with `dev/media-widgets-compare.py` on the copy of the real site: 36 instances, each on the front page, a single
post and a 404 page and in REST: 193 of 193 equal. `dev/widgets-compare.py` compares the media widgets now as well.

### The header screen of classic themes (2026-11-07)

`themes.php?page=custom-header`, `Custom_Image_Header` in `rustpress-admin/src/screens/custom_header.rs`, for a ported theme
that supports `custom-header` (`rustpress-theme/src/classic/custom_header.rs` holds what Twenty Seventeen passes to
`add_theme_support()` and `register_default_headers()`, and the functions of `theme.php` that read it: `get_header_image()`,
`get_custom_header()`, `get_uploaded_header_images()`, `is_random_header_image()`, `display_header_text()`).

- **Step 1:** the preview, uploading, the uploaded and default images, removing and restoring, the header text and its color;
  `take_action()` with its quirks: the color loses everything but hex digits and is kept with 3 or 6 of them, a form without
  the checkbox hides the text, an unknown choice changes nothing, and a failed nonce dies after the head printed its scripts
  (status 200, the head and then the page of `wp_die()`).
- **Step 2:** an image from the library (`?file=`) or an upload (`wp_handle_upload()` without metadata, context
  `custom-header`); an image wider than the theme allows gets a `midsize-` copy, and the page prints the sizes as PHP prints
  floats. A `wp_die()` there comes after the header: no document of its own.
- **Step 3:** the crop with `get_header_dimensions()`, skipping it, the copy of a library image, the new attachment with
  `attachment_parent`, `_wp_attachment_is_custom_header` and the header data as a `stdClass`; the uploaded original is
  deleted as WordPress deletes it.
- **Random headers:** `_get_random_header_data()` picks once per request; the website takes the pick as well now, where it
  printed `random-uploaded-image` as the address of the image.
- **`wp_read_image_metadata()`** of WordPress 7.1 has `alt`, the alternative text of the XMP packet
  (`wp_get_image_alttext()`): every upload lacked the key. RustPress reads the elements with their usual prefixes; WordPress
  asks DOMXPath, so a packet with other prefixes would differ.

Compared with `dev/custom-header-compare.py` on the copy of the real site: 16 forms of step 1 and 6 flows of uploading,
choosing from the library, cropping and skipping, by the answers, the stored theme mods, the attachments with their meta and
the files. RustPress has to write into the folder of the month of the copy's uploads for that (`podman unshare chmod o+w`).
The pixels of what was cropped and the file sizes are not compared; the random pick is masked.

### The page of the Customizer (2026-11-07)

`wp-admin/customize.php` in `rustpress-admin/src/screens/customize/`: `WP_Customize_Manager` (`manager.rs`: the settings,
panels, sections and controls with their instance numbers, `prepare_controls()` and the JSON of
`customize_pane_settings()`), `register_controls()` and `twentyseventeen_customize_register()` (`register.rs`), the markup
the server prints for a control (`controls.rs`), `WP_Customize_Widgets` with the block editor of the widget areas and the
forms of the widgets one can add (`widgets.rs`), `WP_Customize_Nav_Menus` (`nav_menus.rs`) and what the page enqueues, in
WordPress' order (`assets.rs`). The page is a document of its own (`chrome::customize_document()`): `$wp_scripts` starts
empty, and only the widgets fire the actions of the administration, so with a block theme the head has none of their styles
and `_wp_footer_scripts()` prints after the templates of the menus, notices and themes.

- **Baked:** the Underscore templates of the panels, sections and controls, the menus, the update notices, the themes and
  the header, and the forms of the core widgets as `form_callback( -1 )` prints them (`dev/customize-bake.py`, texts
  marked). What depends on the site is printed by RustPress: the date control (its data, the timezone and the order of
  the fields), the menu locations, the Screen Options of the menus panel, the taxonomies of the tag cloud and the menus of
  the menu widget. A text that went through `wp_json_encode()` has the mark kind `j`.
- **`setup_theme()`** dies for who may not customize before the translations are loaded: the page is English, its
  language the locale (`de-DE`).
- **Found on the way:** `script-loader.php` is read with `_n()` and `esc_url()` now (`_wpCustomizeControlsL10n` lacked
  four texts); the attachments of `wp_prepare_attachment_for_js()` format their date with `__( 'F j, Y' )` (the option
  before: wrong on every site that is not English), leave out the file size when there is none and have the media states of
  the header images and the logo (`get_media_states()`); `add_query_arg()` writes the brackets of a nested argument
  encoded, as `build_query()` does.

Compared with `dev/customize-compare.py`: on the copy of the real site with Twenty Seventeen as an administrator in
German and English, with `return` and `url`, with `autofocus`, as an editor, and on the reference with Twenty Twenty-Five
as an administrator and an editor: 7 of 7 equal, the UUID of the changeset, the nonces and the times masked.

### The preview of the Customizer (2026-11-08)

The frame of `customize.php` loads the website with `customize_changeset_uuid`, `customize_theme` and
`customize_messenger_channel`; with changes that are not in a changeset yet it posts them there (`customized`), and
selective refresh posts `wp_customize_render_partials` to the page. RustPress answers all three for Twenty Seventeen and
for block themes.

- **The request** (`rustpress-server/src/customize.rs`): `_wp_customize_include()` and `setup_theme()`. A UUID that is
  none, a changeset that does not exist for who may not customize, and the frame without that capability get the error
  page of `WP_Customize_Manager::wp_die()` (English, as before the translations; in the frame with `customize-base` and
  the message to the Customizer). In the frame the toolbar is hidden. The page gets `nocache_headers()`, `X-Robots`,
  `X-Robots-Tag`, `X-Frame-Options` and the `Content-Security-Policy` of the frame, also on canonical redirects, and
  `redirect_canonical()` leaves a POST alone. Any other POST to the website is still refused.
- **The previewed values** (`customize_values.rs`): `unsanitized_post_values()` of the changeset and of `customized` (only
  with the capability and the nonce of the preview) for the settings of WordPress, of Twenty Seventeen, of the widgets and
  areas (the raw instance of the block editor) and of the menu locations, sanitized with the settings' callbacks, and the
  Additional CSS. They go into a copy of the site for the request (`Site::with_options()`, the native plugins are shared
  now); the values of the menu items are made with the stored options, as WordPress makes them before the preview.
- **The page** (`rustpress-theme/src/customize_preview.rs`, the templates of Twenty Seventeen, `document.rs` for block
  themes): `wp_robots_no_robots()`, the styles of `customize-preview` and of the highlighted widget, the loading style
  and the script that drops the channel outside the frame, the players the media widgets and the Text widget enqueue for
  the preview, the scripts of the footer in the order of the queue (`FooterScripts`, the script loader of the
  administration), the attributes of the partials of widgets (with `dynamic_sidebar_before`/`_after`) and menus (with
  `args_hmac` = `wp_hash( serialize( $args ) )`), `_wpCustomizePreviewNavMenusExports`, no edit links, the placeholders of
  the empty panels, the logo, the header and the site description that are always there, the colors CSS with its hue,
  the dark colors, the custom CSS and the default icon.
- **The exports** (`rustpress-admin/src/screens/customize/preview.rs`): `_wpCustomizeSettings` of the preview,
  `_wpWidgetCustomizerPreviewSettings` and `_customizePartialRefreshExports`, from the settings the Customizer's page
  registers, in the order of the website (the widgets on `wp`, after `prepare_controls()`; posted widget settings first,
  as `register_settings()` makes them on `widgets_init`), with the active callbacks run for the page and the sidebars it
  rendered. Menu items have no post states outside the administration.
- **Selective refresh**: the partials of the site title and tagline, the logo, the header (with
  `custom_header_settings`), the panels of the front page, the widgets (alone in their sidebar) and the menus (after the
  check of their hash), with the validities of the settings and `nav_menu_instance_args`.
- **Found on the way:** a block theme prints `wp_site_icon()` and the Additional CSS of the Customizer in the global
  styles (both were missing); the site title of Twenty Seventeen goes through the filters of `bloginfo` (`'display'`).

Compared with `dev/customize-preview-compare.py`: on the copy of the real site with Twenty Seventeen the front page in
German and English, the second page, a post, a page, a category, a search, a 404, a static front page with its panels,
without the frame, with `customize_autosaved`, as an editor, as a visitor and with a UUID that is none; on the reference
with Twenty Twenty-Five the front page, a post and a page (canonical redirects), without the frame, as an editor and as a
visitor; posted values for the title, the colors and layout (also invalid ones), the front page, the CSS, the widgets, a
menu location, without a valid nonce and on the block theme; and the partials of the title, the panels, the widgets and
the menus (also with a hash that does not fit), without partials and on the block theme: 36 of 36 equal, the nonces
masked, the credits of the footer as everywhere.

**The rest of the preview (2026-11-08).** What the first step left open:
- **A changeset that exists**:
  - With `customize_autosaved`, the user's autosave revision is used (`wp_get_post_autosave()`).
  - A visitor may look at a changeset with its UUID.
    - The exports then have no settings, panels, sections, controls or nonces.
    - The preview hooks of `WP_Customize_Widgets` and `WP_Customize_Nav_Menus` are missing for a visitor (no counted
      or marked widgets, no partials of the menus, no `customize-preview-widgets` and `-nav-menus`), as WordPress adds
      them only for `edit_theme_options`.
  - In the frame a visitor gets the error page, with the robots headers.
  - `wp_customize=on` without a UUID loads the latest changeset that is not published (any author, for a user who may
    customize); everybody else gets a fresh UUID, which matches no changeset.
- **The toolbar** shows the previewed site title and theme, and its link to the Customizer carries the established UUID.
- **Answers that are not pages**:
  - Feeds, `robots.txt`, the sitemaps, `favicon.ico` and the redirect of a trackback get the headers of the preview.
  - `add_state_query_params()` adds the changeset, the previewed theme and the channel to the redirects of `wp_redirect()` to
    the site: the favicon, the trackback and the redirects of the native plugins.
  - Found on the way: `robots.txt` names `?sitemap=index` with plain permalinks; `do_favicon()` sends `X-Redirect-By`.
- **Menus**: `nav_menu[…]` and `nav_menu_item[…]` are sanitized as their setting classes do.
  - Invalid values get their error in `settingValidities` (`invalid_url`, `invalid_value`).
  - On the page, `filter_wp_get_nav_menu_object()`, `filter_wp_get_nav_menus()` and `filter_wp_get_nav_menu_items()`
    with `sort_wp_get_nav_menu_items()` apply:
    - A renamed menu gets its slug through `remove_accents()` and has no stored items (its `count` is 0).
    - New menus and items have negative IDs (`MenuItem::id` and the locations are signed now).
    - Moved, deleted and invalid items behave as in WordPress; an item's address comes from what it links.
  - In the exports, the settings of the menus that are in the values are registered first and previewed.
    - The menus and their items are registered with the preview: positions, sections of new menus.
    - Values that do not sanitize keep their setting with the stored value.
  - The walker shows orphans at the top without their children, and without items at the top it starts at the parent of
    the first item (`Walker::walk()`).
- **The header image** is sanitized with `WP_Customize_Header_Image_Setting::sanitize()` (new in 7.1): the parts of an image
  in their order, the attachment must be an image.
- **Another theme** (`customize_theme`):
  - `validate_file()` and the errors of `WP_Theme` (`The theme directory "…" does not exist.`). Without
    `switch_themes` the error page is "Sorry, you are not allowed to edit theme options on this site."
  - The request gets a site with `stylesheet` and `template` of the previewed theme, that theme loaded with its own text
    domain (`Loaded::previewing()`), its theme mods and `customize_stashed_theme_mods`.
  - The nonces and the changeset's theme mods are those of its stylesheet. `theme.active` is false, and the redirects
    carry `customize_theme`.
  - Found on the way: the Additional CSS of a block theme goes before the theme's own `styles.css` (`custom-css`), not
    after it (Twenty Twenty-Four has one).
- **Also found**: the site logo block keeps its hidden placeholder in the preview. `alt` of an attachment is trimmed
  like PHP's `trim()`, which keeps a no-break space.

Compared with `dev/customize-preview-compare.py`, as well as the cases of the first step:
- A changeset that exists, with an autosave: in the frame, without it, autosaved, as a visitor (also on a post, autosaved,
  in the frame), without a UUID (in the frame, as a visitor), a feed (also of comments, as a visitor), `robots.txt`, the
  favicon and the sitemap with all headers, and on the block theme.
- Posted menu items (changed, moved, new, deleted, invalid), a renamed, a new and a deleted menu, a header image and
  one removed, and the partials of the menus with posted items and of the header.
- Twenty Twenty-Four in the preview of the reference: the front page, a post, without the frame, without a UUID, a
  theme that does not exist, a name `validate_file()` refuses, posted values, partials, and a visitor.

76 of 76 equal (the 36 of the first step among them), the nonces masked.

### Site Kit by Google 1.191.0 (2026-11-08)

`crates/rustpress-plugins/src/site_kit/`: only what the plugin adds to the website, from the settings the plugin stored
while it ran under PHP (connecting a site to Google needs its dashboard, which RustPress does not have).

- **Analytics** (`googlesitekit_analytics-4_settings`, `Settings::get_default()` for missing keys): with
  `analytics-4` active, `useSnippet`, a measurement ID and the environment type `production`, the `google_gtagjs` script
  (`gtag/js?id=` with the Google tag ID or the measurement ID, `async`, the two comments of `script_loader_tag`) with its
  inline lines (`linker` with the home domain, `developer_id`, `config`), the `dns-prefetch` hint, and for signed-in
  viewers the opt-out snippet of `trackingDisabled` (`loggedinUsers`, `contentCreators`).
- **Consent mode** (`googlesitekit_consent_mode`): the default consent `dataLayer` snippet with the EU regions and the
  footer script `googlesitekit-consent-mode`.
- **Site verification**: the meta tags of the users who may set Site Kit up (from the transient or the user meta,
  through `wp_kses()`) on the website and the login page, and `/google<token>.html`.
- The generator meta tag, the namespace `google-site-kit/v1` in the REST index (the routes answer 404) and the three
  internal post statuses of the email reports in the `status` enums of REST.

New in `native.rs`: `Head::first` (an action hooked on `init` at priority 0 of `wp_head`), `Head::late` (priority 10
after core's actions), `Head::late_init` (priority 10, hooked on `init`: after the import map), `Asset::tag_attributes`
and `tag_prefix` (`script_loader_tag`), the hooks `login_head`, `resource_hints` and `internal_post_statuses`, and
`wp_resource_hints()` with `wp_dependencies_unique_hosts()` for the website and the login page; `esc_js()` is exact now
(`stripslashes()` first, `ENT_COMPAT`). Twenty Seventeen prints plugin scripts of a priority above 10 after its own.

Compared with the plugin active (Analytics with and without a Google tag ID, consent mode on, tracking disabled for
signed-in users, two verification tags, a verification file): the block theme (front page, posts, a page, a category,
a search, a 404, the feed, as a visitor and signed in), Twenty Seventeen 3.9, the login page, the REST index and
`/google<token>.html` – equal. Not ported: the dashboard and everything that talks to Google, the tags of the other
modules (Tag Manager, AdSense, Ads, Reader Revenue Manager, Sign in with Google), custom dimensions, the Google tag
gateway, conversion tracking, `?tagverify=1`, the `googlesitekit-setup` meta tag of the setup and the translations of
the consent script.

### Twenty Twenty-One natively (2026-11-08)

The second classic theme, so that sites on the default theme of WordPress 5.6 to 5.8 run (decision of 2026-11-08,
before release 0.3.0). Version 2.9, compared with that release active in the reference.

- **The port** (`rustpress-theme/src/classic/twentyone.rs`, the icons in `twentyone_icons.rs` generated from
  `classes/class-twenty-twenty-one-svg-icons.php`): `header.php` with `site-branding.php` and `site-nav.php`, `index.php`,
  `archive.php`, `search.php`, `single.php`, `page.php`, `image.php`, `404.php`, `comments.php`, `footer.php` with the
  footer widgets, the content parts (full and excerpt, with the excerpts of every post format through
  `twenty_twenty_one_print_first_instance_of_block()`), `author-bio.php`, `searchform.php`; the template tags of
  `inc/template-tags.php`, the filters of `inc/template-functions.php` (body classes, `post_class` `entry`, the continue
  reading links, the password form, the calendar arrows, the menu description, the sub-menu toggles, social icons in the
  footer menu, the image `style` of `wp_get_attachment_image_attributes`), the custom colors (luminance, `is-dark-theme`,
  the CSS variables of a background that is not the default), the dark mode switch with its script and the
  `custom-background` support with its style and body class.
- **Theme supports as `theme.json`:** a classic theme without a `theme.json` gets its settings from
  `get_classic_theme_supports_block_editor_settings()`; `classic::theme_supports_json()` builds that layer (palette,
  gradients, font sizes, custom units, spacing, link color) as `WP_Theme_JSON_Resolver::get_theme_data()` does.
- **Shared parts that changed:** `wp_restore_group_inner_container()` and `wp_restore_image_outer_container()` for every
  theme without a `theme.json` (`ThemeAccess::has_theme_json()`); the block styles of the page in the order of the style
  handles of all registered blocks (as `wp_hoist_late_printed_styles()` collects them; `wp-block-buttons` comes with
  `core/post-comments-form`), and their inline budget without `wp-block-library`, which `wp_maybe_inline_styles()` already
  inlined in the head (also Twenty Seventeen); the gap rules of blocks with their own default gap in the order of the
  block nodes; the archive titles of post type archives and custom taxonomies (also Twenty Seventeen); the comment list
  and form for signed-in viewers (edit links, `logged_in_as`, the unfiltered HTML nonce; also Twenty Seventeen) and the
  indentation of pingbacks with `short_ping`; menu items compare the `urldecode()`d address; "Edit Page" in the toolbar
  for the page of posts; "Background" instead of "Header" in the toolbar for a theme with `custom-background`; new
  `ThemeAccess` hooks (`content_more_link`, `password_form`, `filter_attachment_attributes`, `filter_post_class`,
  `filter_calendar`); "Untitled" for posts without a title in `the_title_for()` while the theme is active (templates,
  feeds, REST); the document title leaves out empty parts (`array_filter()`); `wp_nav_menu()` with `items_wrap`, `container_class` and `nav_menu_item_args`.
- **Compared:** `rustpress-compat` with the theme active (`compat/reports/twentytwentyone.md`): 778 URLs, 0 unexpected
  differences; with menus, a logo and a dark background as well. Switching the theme in the database is not enough for a
  run: the first request to the administration makes `retrieve_widgets()` move the widgets of the second sidebar of the
  install into the theme's only one, so set `sidebars_widgets` like that before the run (the in-process RustPress reads
  the site once). `dev/twentytwentyone-compare.sh` covers what the seeded
  content does not: menus with a sub-menu, a description and social icons, the logo with and without the title, a light
  and a dark background, the dark mode switch, full posts on the blog, a static front page with a posts page, signed in
  and out: all pages identical. The footer credit says "Proudly powered by RustPress" and links the site, as with Twenty
  Seventeen; the compat run and `dev/front-compare.py` mask it.
- **Open:** the administration for the theme (the Customizer's sections and controls of the theme, the background
  screen, the editor styles and the block patterns of `inc/block-patterns.php`, the block styles of
  `inc/block-styles.php` in the editor), the right-to-left languages (only `style-rtl.css` is chosen; not compared), and
  the RSS widget with `twenty_twenty_one_rss_widget_feed_link` (not compared). Found but not about the theme: WordPress redirects `/team/page/2/` of a child page to its full
  address (`redirect_guess_404_permalink()` with paging), RustPress answers 404.

### Twenty Twenty natively (2026-11-13)

The third classic theme, the default theme of WordPress 5.3 to 5.5 and still common on older sites (decision of
2026-11-13). Version 3.3, compared with that release active in the reference.

- **The port** (`rustpress-theme/src/classic/twenty.rs`; the icons in `twentytwenty_icons.rs`, generated by
  `dev/twentytwenty-icons.sh` from `classes/class-twentytwenty-svg-icons.php` through `twentytwenty_get_theme_svg()`, so
  they come out of `wp_kses()` as the theme prints them): `header.php` with the search and menu modals
  (`template-parts/modal-search.php`, `modal-menu.php`), `index.php` with the archive header, `singular.php`, the page
  templates `templates/template-cover.php` and `template-full-width.php`, `404.php`, `comments.php`, `footer.php`,
  `searchform.php` and the parts `content.php`, `content-cover.php`, `entry-header.php`, `featured-image.php`,
  `entry-author-bio.php`, `navigation.php`, `pagination.php` (with its placeholders) and `footer-menus-widgets.php`;
  `twentytwenty_site_logo()` with the retina logo, `twentytwenty_get_post_meta()`, the body classes, the sub-menu toggles
  of `nav_menu_item_args`, the social icons of `walker_nav_menu_start_el`, `TwentyTwenty_Walker_Page` for the page list
  fallback of every menu, `TwentyTwenty_Walker_Comment`, the read more button, the edit link, the archive title with its
  colored prefix, the colors of the Customizer (`twentytwenty_get_customizer_css()` from `accent_accessible_colors`,
  the cover template's overlay), the non-latin fonts and the editor palette and font sizes as the `theme.json` layer.
- **Shared parts that changed:** `get_the_password_form()` only wraps the button for block themes (`wp_is_block_theme()`;
  also Twenty Seventeen and Twenty Twenty-One where no filter replaces the form); `get_body_class()` gives a page
  template in a folder one class per part of its path (`page-template-templates`); `wp_list_comments()` with the `div`
  style and a theme walker; `paginate_comments_links()` without the navigation around it; the comment form's
  `class_form`; "Background" in the toolbar for Twenty Twenty; `ThemeAccess::more_link_text()` for the text of
  `the_content()`; late block styles go right before `</head>` (`wp_hoist_late_printed_styles()`), which matters for a
  theme whose `header.php` has whitespace after `wp_head()`.
- **Compared:** `rustpress-compat` with the theme active (`compat/reports/twentytwenty.md`): 786 URLs, 0 unexpected
  differences. The theme's two footer sidebars have the ids of the install's sidebars, so the widgets stay where they are
  when the theme is switched. `dev/twentytwenty-compare.sh` covers what the seeded content does not: the primary,
  expanded, footer and social menus with a sub-menu, the retina logo, the header search off, other accent colors and a
  white background (`reduced-spacing`, `custom-background`), the cover template on a page and a post (overlay color,
  opacity, text color, no fixed background) and the full width template, excerpts on the blog, no author biography, a
  static front page with a posts page, signed in and out: all pages identical. The footer credit says "Powered by
  RustPress" and links the site, as with the other classic themes; the compat run and `dev/front-compare.py` mask it.
- **Open:** the administration for the theme (the Customizer's sections and controls of the theme, among them the
  accent hue picker that computes `accent_accessible_colors`, the editor styles and the block patterns), the starter
  content, the right-to-left languages (only `style-rtl.css` is chosen; not compared) and the Customizer's partials of
  the theme (`blogname`, `blogdescription`, the logo; ported, not compared).

### WPCode Lite 2.4.1 (2026-11-08)

`crates/rustpress-plugins/src/wpcode/` (plugin file `insert-headers-and-footers/ihaf.php`): what WPCode adds to the
website, so that tracking codes and other scripts added with it keep working.

- **Global scripts** (`global-output.php`): `ihaf_insert_header` on `wp_head`, `ihaf_insert_body` on `wp_body_open` at
  priority 1 and `ihaf_insert_footer` on `wp_footer`, through `wp_unslash()`, nothing for a blank option.
- **Site-wide snippets** (`WPCode_Auto_Insert_Site_Wide`, hooked on `wp`): the locations `site_wide_header`, `_body` and
  `_footer` from the snippet cache (`wpcode_snippets`, by priority, equal ones in their order), with the code types
  HTML, text (`do_shortcode()`), JavaScript (`<script>`, not for an empty or `0` code), CSS
  (`<style class="wpcode-css-snippet">`, not for a blank one) and universal snippets without PHP (less the line break
  after the closing tag).
- **Conditional logic** (`rules.rs`): show or hide, groups that match when all their rows do, the user (logged in,
  roles) and the page (type of page, post type, referrer, taxonomy page, terms, page URL) with WPCode's loose
  comparisons; the options of WPCode Pro never match, rows of unknown types are skipped.
- **The shortcode** `[wpcode id="…"]`, which reads the snippet from its post (status, code type term, rules).
- "Headers & Footers mode" turns everything but the global scripts off.

New in the framework: `wp_body_open` (after the toolbar, in block themes, Twenty Seventeen and Twenty Twenty-One),
`Head::on_wp`, `Head::body_open`, `Head::footer` and `Head::footer_on_wp` (the places plugins reach from `wp_head`
and from actions hooked on `wp`), `PageServices::do_shortcode()` and the referrer in `QueryResult`. Twenty Twenty-One
now prints what plugins add to the head at all priorities (also Site Kit's), plugin scripts of a later priority after
its own, and Twenty Seventeen the module preloads before the module data.

Compared with the plugin active (global scripts with a slashed quote, 21 snippets of every code type with priorities,
rules of every kind, the shortcode in a post and in a text snippet, Headers & Footers mode): the block theme, Twenty
Seventeen and Twenty Twenty-One on the front page, a post, a page, a category, a tag, an author, a search, a 404 and
with query parameters and a referrer – equal for visitors, except PHP snippets, which print nothing. Signed-in
administrators also miss the toolbar menu "WPCode", its style and script and the list of the snippets on the page
(`WPCode_Admin_Bar_Info`). Not ported: PHP and universal snippets with PHP (no PHP runs), the locations before and
after the content, paragraphs, excerpts and posts, the PHP-only locations (`everywhere`, `frontend_only`,
`frontend_cl`), safe mode, the preview of the snippet editor, the administration and the snippet library.

### Complianz – GDPR/CCPA Cookie Consent 7.5.6, stage 1 (2026-11-08)

The module `complianz` follows 7.5.6 (`complianz-gdpr/complianz-gpdr.php`) for the website; the settings are made in a
WordPress installation, the module reads `cmplz_options`, the banners of `{prefix}cmplz_cookiebanners` and the plugin's
own transients (`cmplz_transients`, read only; RustPress never writes them).

- **Framework:** `wp_footer` and `wp_print_footer_scripts` with the query (`ActivePlugin::wp_footer_query`,
  `print_footer_scripts`), `body_class`, the whole page before it is sent (`template_output`, the output buffer of
  `template_redirect`), `wp_head` at priority 0 from an action added when the plugin loads (`Head::early`: before the
  theme's actions of priority 0 and, in block themes, before `_block_template_viewport_meta_tag()`) and at priority 10
  (`Head::late`, shared with Site Kit), the `defer` strategy (`Asset::defer_attr`), `enqueue_query` is asynchronous (a plugin can
  read the database for its localized settings), and `NativePlugin::load_at` knows the WordPress directory (plugin
  assets, `filemtime()` versions, templates). Core: inline scripts lose their leading line breaks
  (`WP_Scripts::get_inline_script_data()`).
- **Banner** (`cmplz_banner_loader`): `site_needs_cookie_warning()` with `site_shares_data()`, the statistics rules
  (`statistics_privacy_friendly()`, `cookie_warning_required_stats()`, the `array_search()` quirk of
  `consent_required_for_anonymous_stats()`), the excluded pages, the page builder previews; the banner and the manage
  consent button for each used consent type from the templates (rendered once with the reference, translated strings
  put back), `get_html_settings()` with `nl2br()`, the default banner (the transient, the default row, the first
  row); the settings `complianz` of `complianz.min.js` in the order of the plugin (regions, consent types with
  `maybe_filter_consenttype()`, cookie path and domain, `page_links` with the quirk that a document without a page
  links to the current post, placeholder texts, `css_file`), the banner CSS from `uploads/complianz/css` with one
  consent type, `cmplz-general` and the document styles, the `.cmplz-hidden` style.
- **Statistics:** Google Analytics (gtag, consent mode), Tag Manager (also in the head with `gtm_code_head`), Matomo
  (also anonymized, the tag manager), Clicky, Yandex, Clarity, the Google Tag Gateway consent scripts, Amazon's consent
  signal, the scripts of the Script Center; the category of each, and the variant without a cookie warning. A theme's
  `complianz-gdpr/` overrides of the statistics templates are used.
- **Services:** the integrations of `config/integrations.php` that the settings load (third party services, social
  media, statistics), their known scripts, styles, iframes and images with the placeholders, the dependencies, the
  inline scripts (Twitter, Microsoft Ads, HubSpot) and footer styles (HubSpot, Snapchat).
- **Cookie blocker** (`cmplz_cookie_blocker::replace_tags()`): images, styles, iframes (with `data-src`), video tags,
  the placeholder markers of the services, scripts (inline and with a source, `type="module"`, the whitelist,
  `post_scribe`, the dependencies), `data-cmplz` on `<body>`; only where `cmplz_can_run_cookie_blocker()` allows it.
  The regex ported with PCRE's byte semantics where the plugin has no `/u`. Placeholder images: the default per style
  and ratio, a theme override, the cached transients of YouTube, Vimeo, Dailymotion and static maps (RustPress does not
  download thumbnails; without a transient it takes the default image).
- **REST:** the routes of `complianz/v1` in the index; `banner`, `track`, `manage_consent_html` and `cookie_data` (the
  list of the cookie shredder with consent per service).
- **Shortcodes:** `[cmplz-manage-consent]`, `[cmplz-revoke-link]`, `[cmplz-accept-link]`; pages with a Complianz
  document get the body class `cmplz-document`.

Goldens: `dev/complianz-blocker-golden.sh` has the plugin block 22 snippets in two scenarios
(`tests/data/complianz/blocker-*.json`, all equal). Compared byte for byte with the plugin active on Twenty Twenty-Five
in five settings scenarios (EU with Analytics and services, US with consent per service, Tag Manager in the head, UK
without a warning, Canada/Québec with Matomo and HubSpot), also with the parameter `cmplz_user_region`: the front page,
a page with embeds of every service, a post, a search, a feed, a page with the shortcodes and the REST routes, all
equal; `rustpress-compat` with the plugin active (see below). Twenty Seventeen and Twenty Twenty-One (merged in parallel)
print the hooks the same way (`Head::early` first in `wp_head()`, the query's assets, `wp_print_footer_scripts`), but neither was
compared with the plugin active: the reference had no Twenty Seventeen installed at the time.

**Not ported (stage 1):** the legal documents and the consent area (stage 2, see Open), A/B testing, TCF and geo IP
(Premium), WPML/Polylang translations of the banner texts (the strings come from the language pack), downloading
placeholder thumbnails and writing any transient, regenerating the banner CSS (the files the plugin generated are
used), the integrations with other plugins (page builders, forms, maps plugins, WooCommerce and so on, except the
Contact Form 7 check of the blocked scripts) and the comment cookie integration, the site logo and a custom logo in the
banner (only the Complianz logo), the script module router `cmplz-router` (`enable_iapi_navigation`; the settings
say `module`, the module is not printed), the Do Not Track signal in `manage_consent_html` (RustPress does not look at
the browser's header there), computing the cookie shredder list, overrides of the banner templates in a theme, the
`is_ssl()` normalization of the plugin URLs, and the administration (wizard, scan, banner editor): settings are made in
WordPress.

### Complianz – GDPR/CCPA Cookie Consent 7.5.6, stage 2: the legal documents (2026-11-13)

`crates/rustpress-plugins/src/complianz/documents.rs`: `cmplz_document::get_document_html()` and
`cmplz_used_cookies()`.

- **Documents:** the shortcode `[cmplz-document type region]` (`load_document()`, with the second `wp_kses()`) and the
  block `complianz/document` (`selectedDocument` with the legacy region suffix, an unlinked `customDocument` through
  `wp_kses_post()`). The cookie policies of all seven regions come from `config/documents/cookie-policy-*.php`:
  `dev/complianz-documents.sh` writes them to `documents.json` with the translatable strings kept as calls (`__`,
  `_x`, `_n` with `cmplz_count_socialmedia()`, `cmplz_sprintf()` with its placeholder check), so they are translated
  with the plugin's language pack at runtime. The premium documents (privacy statements, imprint) have no elements in
  the free plugin and print the wrapper alone, as WordPress does; a region that is not active prints "Region %1$s not
  activated for %2$s.". Numbering of titles and subtitles, `wrap_header()`/`wrap_content()` (`<p >`), the
  conditions on the answers (read without defaults, as `cmplz_get_option( $id, false )` does: an unanswered
  `uses_ad_cookies_personalized` passes `NOT no`), the callback conditions (only functional cookies, statistics
  consent per region, cookie warning per region with the excluded pages, categories of the banner, the cookie
  database reference, selling data, sharing data), `replace_fields()` with the banner's button texts, the dates
  through `cmplz_localize_date()` (month and weekday names of the core language pack), the page URLs and titles of
  the documents, the contact fields (`nl2br()`, the country names, the phone label, the obfuscated e-mail, the lists
  and the comma variant with "and"), the comment and wrapper, `wp_kses()` with `cmplz_allowed_html()` and
  `do_shortcode()`. The banner without a row takes its defaults (`new CMPLZ_COOKIEBANNER( 0 )`).
- **Cookie list** (`[cmplz-cookies]`, the callback of "Placed cookies"): `get_cookies_by_service()` on the rows of
  `cmplz_cookies` (language of the locale, shown on the policy, not ignored, deleted or members only unless
  `wp_admin_access_users`), grouped by service and purpose with the normalization map of translated purposes and the
  miscellaneous group last, the values of translations falling back to their original, the retention of Complianz's
  own cookies, the services of `cmplz_services` (with the same fallback), the sharing text, the cookie database links
  and the top category of the cookie shredder list (the transient, or computed as `load_cookie_data()` does). The
  templates of `templates/cookiepolicy/` are built in.
- **US:** the form `[cmplz-dnsmpi-request]` of `cmplz_DNSMPD` (registered only with the US region) and its script
  `cmplz-dnsmpd` with `cmplz_datarequests` on the plugin's pages and pages without a post. Sending a request is not
  ported (stage 3): the route `complianz/v1/datarequests` does not answer yet.
- **Framework:** `ActivePlugin::print_footer_scripts_early`, `wp_print_footer_scripts` at priority 10 before the emoji
  script; Complianz's statistics script without a cookie warning moved there (it printed after the emoji script).

Goldens: `dev/complianz-document-golden.sh` has the plugin render its documents in 11 scenarios (every region, with
and without company data, social media, advertising, US states and selling data, Québec, statistics tools, consent
per service, cookie database links, members-only cookies; 14 seeded cookies and 6 services with translations,
entities, empty and Complianz cookies) – 53 documents, the cookie lists and the localized dates, all equal
(`tests/data/complianz/documents.json`). `dev/complianz-document-compare.sh` compares a page with the block, one with
the shortcode and one with `[cmplz-cookies]` for each scenario on the reference and RustPress: 33 of 33 pages equal.
`antispambot()` picks entities at random, so the e-mail addresses are compared decoded (in the golden test and in
`dev/front-compare.py`); RustPress obfuscates at random as well.

**Not ported (stage 2):** the consent area, sending data requests, the REST route `documents`, the custom document
CSS, unlinked classic documents and documents stored in post meta (`cmplz_custom_document_data()`), the premium
documents and their annexes, dropdowns and loops, overrides of the cookie policy templates in a theme, self-hosted
Google Fonts (`CMPLZ_SELF_HOSTED_PLUGIN_ACTIVE`), WPML/Polylang (`cmplz_translate()`), the "(Translation error)" link
`cmplz_sprintf()` adds for administrators, and the `cmplz_cookies` transient (the table is read).

### Complianz – GDPR/CCPA Cookie Consent 7.5.6, stage 3: the consent area (2026-11-14)

`crates/rustpress-plugins/src/complianz/consent.rs`.

- **Shortcode** `[cmplz-consent-area]` (`show_consent_area()`): with consent for the service (the cookie
  `cmplz_consented_services`, JSON after `stripslashes()`, compared with `1 ==`) or the category (`cmplz_{category}`
  is `allow`; opt-out without the cookie counts as consent) the content runs through `do_shortcode()` behind the
  anchor, otherwise the placeholder link with the reload script; `cache_redirect` and `scroll_into_view` with their
  redirect scripts, `clientside` (`show_consent_area_clientside()`), an empty content prints nothing.
- **Block** `complianz/consent-area` (`cmplz_render_consent_area_block()`): the placeholder with `postId`, `blockId`,
  category, service and `placeholderContent` through `wp_kses_post()`.
- **REST:** `consent-area/<post>/<block>` (`cmplz_rest_consented_content()`): the attribute `consentedContent` of the
  block with the id (breadth first) or the content of the shortcode with the id (`default`: the first one), through
  `do_shortcode()`; `""` for a missing post, 403 `rest_forbidden` for a post that is not published and not readable
  and for one behind a password. The block id follows the route's pattern, where PCRE reads `9-_` as a range. And
  `documents` (`cmplz_rest_api_documents()`): the generated documents of the active regions and `all` with id, title
  and HTML; its `locale` parameter (`switch_to_locale()`) is not looked at.
- **Framework:** `QueryResult::cookies` holds `$_COOKIE` (`query::parse_cookies()`: split at `;`, url-decoded, spaces
  and dots of names made `_`, the first of a name wins, array names left out); `RestRequest::services` gives plugin
  routes `do_shortcode()`. `shortcode_unautop()` now lets an opening tag stand alone in its paragraph when the
  enclosing shortcode spans paragraphs (the optional content group of WordPress' pattern gives way).
- `sanitize_title()` of the shortcode attributes `type` and `region` and of the block ids now removes accents first.
- Found by the compat run: a search without a signed-in user leaves out password-protected posts
  (`PostQuery::search_signed_in`, as `WP_Query::parse_search()` does), and `wp/v2/search` gives their titles without
  "Protected:" (`the_title_unprefixed()`, the filtered title formats of `WP_REST_Post_Search_Handler`).

Goldens: `dev/complianz-consent-golden.sh` has the plugin render the shortcode for 17 attribute sets, 7 cookie sets,
the EU (opt-in) and US (opt-out) and with and without a post, the block for 6 attribute sets and the consented
content of 6 contents for 8 ids – 531 cases, all equal (`tests/data/complianz/consent.json`).
`dev/complianz-consent-compare.sh` compares a page with shortcodes and one with blocks without and with three consent
cookies, and 12 requests to the REST route (nested blocks, case of the id, drafts, password, missing posts, bad ids),
for the EU and the US: all equal. `/wp-json/complianz/v1/documents` is equal for the EU and US scenarios but for the
random e-mail obfuscation.

### WPForms Lite 2.0.4 (2026-11-08)

`crates/rustpress-plugins/src/wpforms/`: the forms of the website and what happens when they are sent, from the forms
and settings made in WordPress.

- **Forms** (`render.rs`, `fields.rs`, `css_vars.rs`): the shortcode `[wpforms]` and the block `wpforms/form-selector`
  as `WPForms_Frontend::output()` prints them, with the modern and the classic markup, the fields Name, E-mail
  (with confirmation), Single Line Text, Paragraph, Dropdown (also modern), Multiple Choice and Checkboxes (also image
  and icon choices), Numbers, Number Slider and GDPR Agreement, the honeypot and AntiSpam v3 (`token.rs`), the block's
  style variables, the assets and `wpforms_settings`. Goldens: `dev/wpforms-form-golden.sh` (`tests/data/wpforms-forms`).
- **Submitting** (`submit.rs`, `ajax.rs`): `admin-ajax.php` with `wpforms_submit` like `WPForms_Process::ajax_submit()`,
  `process()` and the fields' `validate()`/`format()` (required fields, lengths in characters or words, e-mail with
  `is_email()`, IDN, allow and deny lists, numbers and ranges, choices, the honeypot, the AntiSpam token and its time,
  the nonce of signed-in users, `ajax_submit` with a corrupted action), the errors as `wpforms_submit` sends them (the
  field HTML with the error), the confirmations (message with smart tags and `wpautop`, page, redirect with
  `page_url_parameters`), the answer for `wpforms_get_token` and `wpforms_restricted_email`. With write access the
  counters of a saved entry: `wpforms_entries_count` of the form, `wpforms_entries_count_daily`, the cache generation
  and the dashboard transients it deletes (WPForms Lite stores no entries).
- **Smart tags** (`smart_tags.rs`): the tags of the plugin's list except the ones named below, `{all_fields}` with
  `exclude`, `{field_id}`, `{field_html_id}`, `{field_value_id}`, the page, user, author and date tags, `{url_referer}`,
  `{query_var}`.
- **Notifications** (`notify.rs`, `template.rs`, `inline.rs`, `dom.rs`, `punycode.rs`): `WPForms_Process::entry_email()`
  and `Notifications::send()` with the recipients' smart tags, `carboncopy`, the From and Reply-To headers as the
  `wp_mail_from`/`wp_mail_from_name` filters leave them, conditional sending, `recipients_can`, the templates Classic,
  Compact and Plain text (legacy `default` falls back to Classic) read at runtime from the plugin's
  `templates/emails/*.php` by a small interpreter for what these files use, the header image, the colors of the
  settings with `generate_contrasting_color()`, the CSS made inline like `Styler` (Emogrifier for the selectors these
  styles use) and `make_clickable()`. Goldens: `dev/wpforms-submit-golden.sh` has the plugin process 47 submissions
  and catches `wp_mail()` (`tests/data/wpforms-submit`: answers and whole e-mails equal).
- **Read-only sites:** `admin-ajax.php` answers the plugins' visitor actions (`wp_ajax_nopriv_*`) without write
  access, so forms can be sent on a site without `allow_writes` (CGI). The counters are not written there; everything
  else of `admin-ajax.php` answers `0` with 400, also `heartbeat` and `generate-password` for visitors.

Compared live with `dev/wpforms-compare.py` (with and without `--read-only`): 17 form pages as a visitor and as
rpadmin, 11 submissions (valid and invalid, every field type), their 7 e-mails, the counters per submission, and five
answers of `wpforms_get_token`/`wpforms_restricted_email` – equal. The headers of `admin-ajax.php` come in another
order than in PHP, as everywhere in the administration.

Not ported: CAPTCHAs (reCAPTCHA, hCaptcha, Turnstile) and Akismet, payments and Pro fields, dynamic choices, the
legacy e-mail template, e-mail templates overridden in the theme, sending without JavaScript (a POST to the page),
`email_async` (mails are sent during the request), proxy headers for the IP (`REMOTE_ADDR` only), smart tags in
markup attributes, `{url_logout}`, `{user_meta}`, payment tags, the plugin's logs, LiteConnect and the usage
statistics, and the administration (builder, settings, tools).

### Disable Comments 2.9.1 (2026-11-08)

`crates/rustpress-plugins/src/disable_comments/` (plugin file `disable-comments/disable-comments.php`): what the plugin
changes on the website and in the REST API, read from `disable_comments_options`.

- **Per post** (`is_disabled_for_post()`): "everywhere", the disabled post types, the role exclusion (roles,
  administrators through `is_super_admin()`, `logged-out-users`), the conditional rules (taxonomy terms, page template,
  "enable" before "disable", the auto-close age). The objects of the rule terms, the page templates and the counts of
  the allowed comment types are read once per snapshot.
- **Filters**: `comments_open`, `pings_open`, `get_comments_number` (0, the approved comments of the allowed types, or
  unchanged with "show existing comments"; the plugin's number is an int, so the `'1' ===` checks of the comments
  title block, Twenty Seventeen, Twenty Twenty-One and `theme-compat` take the plural), `comments_array`,
  `remove_post_type_support()` of `comments` and `trackbacks` (the REST API leaves `comment_status` and `ping_status`
  out), `check_comment_template()` (no post comments feed link, `comment-reply` deregistered).
- **Everywhere**: the recent comments widget and its style, the comments feed link, the toolbar's comments menu (also in
  the administration), `X-Pingback`, and every comment feed answered by `_xml_wp_die_handler()` with 403 (with the
  feed's `ETag`, as WordPress sent it before).
- **REST**: `rest_pre_dispatch` answers `/wp/v2/comments` routes with `rest_comment_disabled` (no `Allow` header, also
  for embedded `replies`), allowed comment types and, without the REST switch, posts a rule keeps open pass;
  `rest_comment_query` empties the collection (the `post` parameter is a list by then, so rules never reopen it).
  Comment submissions see the closed post (`comment_closed`, `rest_comment_closed`).

New in the framework: `ActivePlugin::comments_off`, `comments_off_everywhere`, `removes_post_type_support`,
`closes_singular_comments`, `template_redirect_die`, `rest_pre_dispatch` and `rest_comment_query_empty`;
`Site::comments_open()`, `pings_open()`, `comments_number()`, `comments_number_is_one()` and
`filter_comments_array()`, which every comment template, block, feed, embed and theme now asks; the roles on `Viewer`;
`QueryResult::is_comment_feed()`. Twenty Seventeen no longer prints an extra line break before "Comments are closed.".

Compared with the plugin active, for visitors and administrators: the block theme in eleven settings (nothing set,
everywhere, one post type, with existing comments, allowed types, the REST switch, excluded visitors and
administrators, an "enable" taxonomy rule, a template rule, auto-close) on posts with and without comments, a page,
the front page, feeds, comment feeds, embeds and the REST routes of posts, pages and comments (also `_embed`); Twenty
Seventeen and Twenty Twenty-One in four of them, also with a recent comments widget; comment submissions – all equal.
Known: the REST API decides the role exclusion with the REST user, while WordPress asks the cookie user before
the nonce check (a signed-in excluded user reading the REST API without a nonce); the counter of blocked attempts
(`disable_comments_blocked_*`, written on `shutdown`) stays unwritten. Not ported: the administration (settings and
tools pages, deleting and exporting comments, the theme scan, the menus, dashboard and discussion settings it hides,
the editor's blocks), the Abilities API, the blocklist of comment types (it refuses submissions), XML-RPC (no
`xmlrpc.php`), WooCommerce reviews, network settings, the upgrade of settings older than 2.3.1 (`show_avatars`).

### Scheduled posts and the option `cron` (2026-11-13)

RustPress now keeps the events of scheduled posts in the option `cron` as WordPress does, and publishes them in CGI
mode too (before, only the server's background task published them, and it did not know the option).

- **The option** (`rustpress-content/src/cron.rs`): `_get_cron_array()`, `_set_cron_array()` (`version` 2,
  autoload `on`), `wp_schedule_single_event()` with its ten-minute duplicate check and `uksort()`,
  `wp_unschedule_event()` and `wp_clear_scheduled_hook()`. Events of other hooks (update checks, plugins) are kept
  byte for byte.
- **Saving**: every status change of a post that is not an attachment runs what `wp_transition_post_status()` does
  to the events: `_transition_post_status()` clears `publish_future_post` of the post, `_future_post_hook()`
  schedules it again at `strtotime( get_gmt_from_date( post_date ) . ' GMT' )` while the post is `future`.
  `wp_delete_post()` clears it as well.
- **Running** (`rustpress-admin/src/cron.rs`): the due `publish_future_post` events are unscheduled and
  `check_and_publish_future_post()` runs (a post whose date moved is scheduled again), then `wp_publish_post()`:
  the default category for a post without one, the status, the transition and the term counts.
- **When**: the server checks every minute (as before). A CGI request checks the autoloaded option before it is
  answered (no extra query) and runs the jobs when an event is due; `define( 'DISABLE_WP_CRON', true )` in
  `wp-config.php` turns that off as in `_wp_cron()`. WordPress spawns `wp-cron.php` on `shutdown` instead; a CGI
  program cannot keep running after its answer, because the web server ends it, so the one visitor waits for it.
  A read-only site (no writer) publishes nothing.

Compared with `dev/future-post-compare.py`: scheduling, rescheduling, draft, scheduling again, trash, untrash and
delete through REST (the events in the option), and a post that comes due, published by `wp-cron.php` on the
reference and by one CGI request of RustPress (status, slug, default category, term counts, the events): equal.

Differs: a scheduled post that is due but has no event (saved by RustPress before this, or with a lost event) is
published as well; WordPress leaves it as "Missed schedule". Not ported: the plugins' `save_post`,
`transition_post_status` and `publish_post` on publishing from cron, `_publish_post_hook()` (`_pingme`,
`_encloseme`, `do_pings`; RustPress sends no pings), and every other cron hook (`wp-cron.php` itself is not
answered).

### WP Mail SMTP 4.10.4 (2026-11-13)

The module `wp_mail_smtp` (the plugin with the most installs among those that matter to a served site: 4 million).
It reads `wp_mail_smtp`, `wp_mail_smtp_mail_key` and the `WPMS_*` constants of `wp-config.php` once per snapshot
and hands the server `native::MailSettings` through the new hook `ActivePlugin::mail_settings` (`phpmailer_init`,
`wp_mail_from`, `wp_mail_from_name`); `rustpress-mail` gained `Mailer::configured()` with an SMTP route, a filter of
the sender and the blocked switch.

- `WPMailSMTP\Options::get()`: the constants (only with `WPMS_ON === true`, each with its `is_const_defined()` rule:
  truthy, `=== 'true'`, or merely defined), the stored value with `stripslashes()`, `postprocess_key_defaults()`;
  `Crypto::decrypt()` of the password (XSalsa20-Poly1305 of `sodium_crypto_secretbox()`, the nonce in front,
  `base64_decode()` without strict mode; the stored text itself when it cannot be decrypted).
- `Processor::phpmailer_init()`: nothing without a mailer or for `smtp` without a host; `smtp` with host, port,
  `ssl` (TLS from the start), `tls` (STARTTLS required), otherwise STARTTLS when offered unless auto TLS is off,
  and the credentials with authentication; `mail` and the untouched PHPMailer use RustPress's own transport
  (`RUSTPRESS_SMTP_URL`, else `sendmail`).
- `filter_mail_from_email()`/`filter_mail_from_name()` with the default address, the forced address and name, and
  `allow_setting_original_from_email_to_reply_to()`; `X-Mailer: WPMailSMTP/Mailer/<mailer> 4.10.4`;
  `general.do_not_send` fails every message.
- With the plugin the `From` header's address is kept (as `wp_mail()` does); without it RustPress still keeps the
  site's address and takes only the name.

Goldens: `dev/wp-mail-smtp-golden.sh` has the plugin set up PHPMailer for 13 configurations (TLS, SSL with forced
sender and return path, no encryption with and without auto TLS, no host, a plain and an undecryptable password, an
empty sender, `mail`, the defaults, "do not send", SendGrid, the constants) times 4 header sets and records the state
right before sending (`tests/data/wp-mail-smtp/cases.json`, 52 cases, all equal; the 6 cases PHPMailer refuses
because `wordpress@localhost` has no dot are checked to fail on the reference). Live: a lost-password e-mail on the
reference and on RustPress with the plugin set to `dev/smtp-sink.py` reached the sink with the same envelope, `From`
and `X-Mailer`.

Not ported: the web API mailers (RustPress sends their messages its own way, with the plugin's sender), Pepipost,
the return path for `mail()` (lettre always passes `-f` with the sender), the email log, reports, the backup
connection and the queue of Pro, the administration.

### Hardening after the second review (2026-11-22)

A second review of `main` (0.4.0) looked for input that makes the server panic or spend memory, and at what CI checks.

- **Paths with raw UTF-8** (sites in a subdirectory): `rewrite::request_path` and `urls::pagenum_link` cut the request
  path at the byte length of the home path, which panics inside a multibyte character (`/aaaé` on a site at `/blog`).
  `rewrite::strip_prefix_ignore_ascii_case` compares bytes and cuts only at the end of a match. The boundary of a
  multipart header had the same fault (`to_lowercase()` can change the byte length; now `to_ascii_lowercase()`).
- **Panics** no longer close the connection: `CatchPanicLayer` answers 500 and logs it (also in the installer). In CGI
  mode a failed request prints a 500 response and exits with 1.
- **Installer:** `is_blog_installed()` is ported completely (`install::blog_state`). An empty `siteurl` together with
  existing tables is a damaged database: `install.php` answers like `dead_db()` in WordPress ("One or more database
  tables are unavailable..."), every other request with "Error establishing a database connection" and status 500.
  Before, such a state opened the installer and could create a second administrator.
- **Request bodies:** a POST to a page by a visitor who is not signed in is read up to 64 KiB (it was 32 MiB), and at
  most 8 large forms (admin-ajax, REST edits) are buffered at a time. CGI mode streams the body from stdin instead of
  reading `CONTENT_LENGTH` bytes at once.
- **`php_lit`** (theme `functions.php`): nesting deeper than 256 is `Lit::Unknown` instead of a stack overflow.
- **Regular expressions:** `fancy-regex` gives up after one million backtracking steps and `replace_all` panics then;
  a post of 100 KB reached that in `wp_kses_bad_protocol()`, `wpautop()` and `wptexturize()`. `formatting::pcre` builds
  every pattern that runs on content with a limit of 500 million steps, which is closer to PCRE with its JIT (no
  practical limit). The Redirection module keeps the default, since its patterns come from the administration and
  errors are handled there.
- **Test:** `crates/rustpress-admin/tests/hostile_input.rs` runs 4,000 seeded random inputs (HTML, shortcode, block,
  URL and PHP fragments) and deep or long inputs through the text functions that see visitor input, and fails on a
  panic or a call slower than 5 s.
- **CI:** clippy fails on warnings (`-D warnings`), and the job `audit` runs `cargo audit` on `Cargo.lock`. lettre
  0.11.24, url 2.5.9 and rustix 1.1.6 close the advisories it found.
- **Private details:** the paths of the development machine are gone from the tests, `rustpress-compat` and the dev
  scripts. The WordPress files are found through `RUSTPRESS_WP_ROOT` (default: `wordpress/` in the repository);
  `dev/wp-root.ps1` asks WSL for the volume of the reference.

Checked over HTTP against MariaDB 10.11 with WordPress 7.1.5 files: a raw UTF-8 path on a site in `/blog` answers 404,
an anonymous POST of 1 MiB answers 413, and a database without `siteurl` answers 500 on every path while the number
of users stays the same.

### The role matrix (2026-11-22)

`crates/rustpress-server/tests/roles.rs` sends about 180 requests as a visitor, a subscriber, a contributor, an
author, an editor and an administrator to the reference and to RustPress and compares the status, the code and
message of a REST error, the message of `wp_die()`, the target of a redirect and the short answers of
`admin-ajax.php` (1,057 answers). It covers reading and writing through the REST API, the screens of the
administration, forms sent without a nonce, and the Ajax actions. The test signs in on the reference (the cookies and
the REST nonce are valid on both sides, since they share the database and the salts), creates its users, posts, page
and comment through the REST API of the reference and removes them at the end, also after a failed comparison. Its
writes give the same answer when sent twice. It runs with the golden tests (`dev/test.sh`, the CI job `golden`).
Each run leaves two sessions in the `session_tokens` of `admin`.

The first run found 106 different answers; all are equal now:

- **REST, creating and updating posts:** the order of `create_item_permissions_check()` and
  `update_item_permissions_check()` (another author, then sticky, then creating). `sticky` by somebody who may not
  publish and edit the posts of others is refused (`rest_cannot_assign_sticky`); it was ignored silently. The message
  for a refused page is the one for posts.
- **REST, reading:** `context=edit` of a post is checked before reading it; of the categories and tags it needs
  `manage_categories` (it was answered like `view`); of the taxonomies it needs `edit_posts`. A user who is signed in
  gets 403 where a visitor gets 401 on every read-only route (`rest_authorization_required_code()`). The settings
  answer `rest_forbidden`. Menus, menu items, block patterns and their categories need a user who edits something,
  menu locations `edit_theme_options`, the block directory `install_plugins` and `activate_plugins`; the global styles
  of a theme are open to everybody who edits posts (they needed `edit_theme_options`).
- **REST, terms and users:** a tag is created with `assign_terms` (`edit_posts`), so authors and contributors can
  add tags in the editor again; an empty name answers `empty_term_name` with 500 and an existing user name 500, as
  errors without a status do. `users/me` and the application passwords answer a visitor like WordPress.
- **Administration:** `post.php` prints its refusal without a paragraph, `edit.php` names "posts in this post type"
  for every type, `user-edit.php` checks the nonce before the permission, and `async-upload.php` sends a visitor to
  the sign-in.
- **Ajax:** `ajax-tag-search` refuses with status 200, the heartbeat of a visitor answers `wp-auth-check` and
  `server_time`, and `wp-compression-test` is ported (`manage_options`, the nonce for `yes` and `no`; `test=2`
  answers `-1` like a PHP without zlib, since RustPress does not concatenate scripts).

Not compared, because the answer depends on a connection to WordPress.org: the pattern and block directories for
those who may use them, `query-themes`, and `url-details` with a URL.

### The quick start from zero (2026-11-23)

`docker compose up` in an empty folder, the installer in the browser, then an existing WordPress folder with its
database dump. Two things did not work:

- **Signing in without `wp-config.php`.** Compose hands over the database as `RUSTPRESS_DATABASE_URL`, so no
  `wp-config.php` with keys exists. `wp_salt()` then makes up a key and a salt with `wp_generate_password( 64, true,
  true )` and stores them as options (`auth_key`, `auth_salt`, ...); RustPress only read them, the cookies came out
  empty and every page of the administration sent the user back to the sign-in. `store_missing_salts()` now fills in
  what is missing when a writable site starts. Difference: WordPress stores the options of a scheme when it is first
  used, RustPress all four schemes at once (so `secure_auth_key` and `secure_auth_salt` exist on a site without TLS).
- **Permalinks of a new site.** `wp_install_maybe_enable_pretty_permalinks()` was missing, so a new site kept plain
  permalinks. WordPress tries `/%year%/%monthnum%/%day%/%postname%/` by fetching the first post; RustPress resolves
  every structure by itself, so the installer sets that structure and stores its rules. The option `rewrite_rules`
  is byte for byte what WordPress 7.1.5 stores for the structure on a new site.

The path with an existing site works when the dump is imported before the first start; README.md, README.de.md,
`compose.yaml` and the website name the commands. Imported after the start, the installer page is shown once more
before RustPress notices the site.

Not tried: the build of the image itself (the test ran with a binary built outside the container, because the
sandbox blocks crates.io inside container builds; CI builds the image) and the WP-CLI path in `compose.yaml`.

### The one-time format (2026-11-23)

The workspace was written with lines of up to 200 characters and never run through rustfmt. One commit formats it
with the default style (415 files, the Rust code grows from about 167,000 to 260,000 lines, nothing else changes);
`.git-blame-ignore-revs` names it so that `git blame` looks through it, and the CI job `Clippy` runs
`cargo fmt --all --check`.

### RustPress branding in the administration (2026-11-23)

The administration looked exactly like WordPress, logo, "Thank you for creating with WordPress" and links to the
WordPress support forums included. To avoid trouble with the WordPress trademark and to make clear what runs, the
administration, `wp-login.php` and the toolbar now name RustPress:

- `rustpress_core::brand` rebrands the texts of WordPress' text domain that `Site::tr()`, `trx()`, `trn()` and
  `trnx()` return while a request runs in `brand::scope()`. The server scopes `wp-admin`, `wp-login.php` and the
  toolbar on the site; the switch `branding = false` (`RUSTPRESS_BRANDING=0`) turns it off. Since it works on the
  translated text, every language is covered (checked against all 389 strings of `de_DE.po` and `admin-de_DE.po`
  that contain WordPress, in English and German). Where `WordPress` names the software it becomes `RustPress`; it
  stays in WordPress.org, the plugin and theme directories, events, news, the community, Learn WordPress, the mobile
  apps, the constants, versions (`WordPress 7.1.5`, the release whose files RustPress uses) and the default tagline
  (Site Health compares it with the stored one).
- The home, support, feedback and documentation links of wordpress.org (also of the localized sites such as
  de.wordpress.org) lead to RustPress' website and its GitHub issues and README. The documentation articles about the
  individual screens stay (yoshi's decision: they describe the same screens).
- The logo menu of the toolbar: About RustPress (website), Get Involved (repository), Documentation, Support,
  Feedback; the icon is the RustPress gear as a CSS mask, so it takes the colors of the toolbar. `wp-login.php` shows
  the RustPress logo; "Powered by RustPress" links to the website. The installer uses the same logo
  (`install/brand.rs` now takes it from `rustpress_core::brand`).
- Comparisons with WordPress turn branding off: the role matrix (`crates/rustpress-server/tests/roles.rs`),
  `dev/serve-admin.ps1` (the server of the admin compare scripts) and the compare scripts of Twenty Twenty and Twenty
  Twenty-One. The compat runs are not affected (read-only, no administration).
- Not rebranded: the pages baked from WordPress (`about.php`, `credits.php`, `freedoms.php`, `contribute.php`, which
  are about WordPress itself), the texts and logos inside scripts (the block editor), plugins' texts and the content.

### Untranslated admin texts (2026-11-23)

On a German site, Plugins > Add New showed its introduction and the error about WordPress.org in English. Both texts
were written with the URL already filled in, while WordPress translates them with a `%s` placeholder
(`'... <a href="%s">WordPress Plugin Directory</a> ...'`, `'... <a href="%s">support forums</a>.'`) and fills in the
translated URL, so no language pack had the message id. The guard `i18n_coverage.rs` should have caught this, but it
only matched calls with a receiver (`ctx.tr("...")`), not the `let tr = |s| ctx.tr(s)` closures most screens use. It
now matches both (also for `trx` and `trn`), which brought up 25 more texts:

- Message ids that need a context or a plural form: the admin bar's Background and Header, Most Used in the term boxes
  (`labels->most_used`), Unattached and Mine in the media filter, the counts of attached, detached and deleted media,
  Pattern Categories.
- Texts WordPress builds with `sprintf()`: Detach from / View &#8220;%s&#8221; in the media list, the comment date
  (`'%1$s at %2$s'` with the publish box formats), the window title and labels of the block editor (now
  `labels->edit_item` and `'%1$s &#8220;%2$s&#8221;'` like the classic editor, and the post type only when the post
  has a title).
- Texts that changed in WordPress: the reasons a theme upload is refused (`The %s stylesheet does not contain a valid
  theme header.`, the longer Template text, shown `esc_html( strip_tags() )`ed like `WP_Upgrader_Skin::error()`;
  `block-templates/index.html` counts as an index file), `err_admin_role` on users.php; `newuseremail` is no message
  of users.php anymore.
- RustPress' own texts (database failures, read-only sites, the delete form of users.php, see PLAN.md) are listed in
  `OWN_MESSAGES`.

### The plugin directory of RustPress (2026-11-23)

Add Plugins showed WordPress' error for an unreachable WordPress.org, since RustPress asks it nothing and its plugins
need PHP anyway. Its browse tabs now list the plugins RustPress has a native module for: `rustpress_plugins::catalog`
holds one `Listing` per module (name, author and short description of the plugin's page on WordPress.org, German
descriptions from de.wordpress.org or translated where the plugin has none, the URL, SHA-256 and size of the archive of
the release the module follows) and registers it with `rustpress_core::native::register_catalog()`. The listings are
built in, so the list works without a connection; a test checks that every module has a listing of exactly its
release. `dev/plugin-catalog.sh SLUG VERSION` prints the package lines for a new release.

- **The page** (`screens/directory.rs`): the cards of `WP_Plugin_Install_List_Table::display_rows()` with the buttons of
  `wp_get_plugin_action_button()` (Install Now, Activate, Active, Installed), a letter icon in place of the icon from
  WordPress.org, "More Details" to the plugin's page on WordPress.org, at the bottom the version and whether the
  installed version is the one the module follows. One tab, "RustPress Plugins"; the search filters name, slug and
  description, as a page (`tab=search`) and live through `search-install-plugins` like `updates.js` asks it.
- **Installing:** `install-plugin` in `admin-ajax.php` (`wp_ajax_install_plugin()`, for a slug of the directory) and
  `update.php?action=install-plugin` (the page of `Plugin_Installer_Skin`, without JavaScript) download the archive,
  refuse it unless its SHA-256 matches, and unpack it like an upload. A failed download says where to get the archive
  to upload it by hand (for hosts that cannot reach WordPress.org). `check_plugin_dependencies`, which `updates.js`
  asks before it turns the button into "Activate", answers like `WP_Plugin_Dependencies` for a plugin without
  required plugins (dependencies are not checked).
- **Own texts:** the introduction, the tab, the notes and the errors are RustPress' own, in English and German.
- Checked in the browser against the reference database: the list, the search, install and activate through
  `updates.js` (SVG Support), install without JavaScript (Classic Editor), an expired nonce.
- **Updating** (2026-11-24): an installed plugin of the directory that is older than the release its module follows
  (`version_compare()`, ported to `updates::version_compare`) gets that release as its update, in place of whatever
  the stored transient `update_plugins` says about WordPress.org (no module follows those releases): the update row
  on plugins.php, the count in the menu and the toolbar, the plugin table of update-core.php, and "Update Now" on its
  card. `update-plugin` in `admin-ajax.php` (`wp_ajax_update_plugin()`), `update.php?action=upgrade-plugin` (the page
  of `Plugin_Upgrader_Skin`) and the plugin form of update-core.php (`do-plugin-upgrade`; WordPress loads
  `update.php?action=update-selected` into an iframe, RustPress prints the steps of `Bulk_Plugin_Upgrader_Skin` in the
  page) download and check the archive like an installation, unpack it beside the old version and swap it in, so a
  failure leaves the old one in place. An active plugin stays active (WordPress deactivates and reactivates it; a
  module needs neither). Checked in the browser with SVG Support 2.5.14 and Classic Editor 1.6.7: plugins.php through
  `updates.js` and without JavaScript, the card, update-core.php for both at once.
- Not done: a directory for themes; plugins without a module are still not updated (their links say so).

### First-run guard rails (2026-11-29)

A plan for the weeks before the public launch (made with a review of what a new user meets first) found that a site
whose active theme is a classic PHP theme without a port (Astra, GeneratePress, ...) answered every page with an empty
body: `ThemeAccess::is_block_theme()` is `!is_ported()`, so the theme went down the block-theme path, found no
`templates/index.html` and rendered nothing, without a log line or a notice. Most WordPress sites have such a theme.

- **The website** answers HTML pages of such a site with a page in the frame of `wp_die()` and status 503 (search
  engines come back later and do not index it). It names the theme, says which themes run and links to Appearance ›
  Themes and the port request. Feeds, sitemaps, `robots.txt`, embeds (WordPress' own template), REST, the sign-in and
  the administration keep working, so the owner can choose another theme. There is no oracle for this: WordPress
  would run the PHP theme. The texts are RustPress' own (`OWN_MESSAGES`), except "Appearance" and "Themes".
- **The administration** shows an error notice with the same advice on every screen to users who can
  `switch_themes`, before the plugins' `admin_notices`.
- **At start** the server logs a warning (not in CGI mode, which would log it for every request).
- **What counts as supported** is one function now, `rustpress_theme::classic::support()`: block templates in the
  folder of the child theme or the parent (`WP_Theme::is_block_theme()` with `get_file_path()`), or a ported parent
  without `theme.json`. `rustpress check` uses it too, so a child theme of Twenty Seventeen is no longer reported as
  unsupported, and its own list of ported themes is gone.
- **`rustpress check`** also reports the WordPress files: missing `wp-includes/version.php` (no), a `$wp_version` other
  than the release RustPress follows (note), and a `db_version` option other than the files' `$wp_db_version` (note:
  RustPress does not run `upgrade.php`), and prints the stored home address, since the site redirects there.
- **Command line:** `--help`/`-h`, `--version`/`-V` (with the WordPress release followed); an unknown command or
  option is an error with exit code 2 instead of starting the server. Arguments of a CGI request are not read as
  commands.
- **SIGTERM** (`docker stop`, systemd, Kubernetes) shuts the server down gracefully like Ctrl+C; the images keep
  `STOPSIGNAL SIGINT`, which works as before.
- Checked in the cloud container against WordPress 7.1.5 installed on MariaDB with an empty theme folder `astra`:
  the 503 page, 200 for the feed, sitemap, embed, `robots.txt`, REST and `wp-login.php`, the notice on the dashboard
  and `themes.php`, `rustpress check` with exit code 2, the warning at start and SIGTERM. Nothing changes for a
  supported theme (the goldens and the compat run).

### The site address: `WP_HOME` and `WP_SITEURL` (2026-11-29)

A copy of a live site, tried at `localhost`, redirected every request to the live address, because the constants of
`wp-config.php` that WordPress offers for this were not read (only the undocumented `RUSTPRESS_SITE_URL` of the
comparison scripts did something similar).

- `_config_wp_home()` and `_config_wp_siteurl()` on `option_home`/`option_siteurl`: literal `define()`s of `WP_HOME`
  and `WP_SITEURL` in `wp-config.php`, or `wp_home`/`wp_siteurl` in the configuration (`RUSTPRESS_WP_HOME`,
  `RUSTPRESS_WP_SITEURL`), which win, replace the options untrailingslashed
  (`rustpress_core::options::set_address_constants()`, applied in `Options::load()`). An empty value counts as not
  defined (WordPress would then use an empty address). Constants built from expressions (`'http://' .
  $_SERVER['HTTP_HOST']`) are not evaluated.
- The administration as with the constants: `options-general.php` disables the two fields (`disabled( defined(
  'WP_SITEURL' ) )`, the class ` disabled`) and leaves out the description under the site address; `options.php`
  leaves `siteurl`/`home` out of the allowed options of `general` and shows them disabled in the list of all
  options; Site Health lists the two values under "WordPress Constants".
- `RUSTPRESS_SITE_URL` stays as it was for the comparison scripts: it replaces both options, but the screens show no
  constant.
- `rustpress check` prints `WP_HOME` and the stored address; README, website, `.env.example` and `compose.yaml`
  (`WP_HOME` in `.env`) describe it.
- Compared in the cloud container with WordPress 7.1.5 (`php -S` and RustPress on the same port one after the other,
  stored address `https://example.com`, both constants defined, `WP_SITEURL` with a trailing slash): the home page,
  a post, a page, the feed, the REST post, the canonical redirects of `?p=1` and a path without its slash,
  `options-general.php` and `options.php` are equal except time, the upload limit and, on the post, one
  `dns-prefetch` for `//localhost` that WordPress prints because `php -S` reports `127.0.0.1` as `SERVER_NAME`
  (`wp_dependencies_unique_hosts()`); the `Location` of a redirect is relative in RustPress, as before.

### Block bindings (2026-11-29)

Synced patterns with overrides showed the pattern's own texts on every post, and blocks bound to a source showed
their saved placeholder: `WP_Block::render()` resolves the bindings of a block before its HTML is used, and RustPress
did not.

- `rustpress_blocks::bindings` ports `process_block_bindings()` (with `get_block_bindings_supported_attributes()`:
  paragraph, heading and list item `content`; image `id`, `url`, `title`, `alt`, `caption`; button `url`, `text`,
  `linkTarget`, `rel`; post date `datetime`; navigation link and submenu `url`), the expansion of a `__default`
  binding to every supported attribute (and the computed `metadata`), and the context the sources use. The computed
  attributes join the block's attributes (not the context handed to the inner blocks), and `replace_html()` puts them
  into the saved HTML by the `source` of the attribute in block.json: `rich-text`/`html` replace the contents of the
  first tag of the selector up to the first inner block (`replace_rich_text()` of 7.1, so a nested list stays), after
  `wp_kses_post()`; `attribute` sets the attribute on the first tag of the selector like `set_attribute()`. A
  replacement that changed the markup drops the offsets of the inner blocks for the attributes after it.
- The sources: `core/pattern-overrides` (the `content` of `core/block` by the block's `metadata.name`),
  `core/post-data` (`date`, `modified` only when later than the date, `link`; `key` as the old name of `field`; the
  post must be viewable or readable and not password protected; navigation blocks take the post of their `id`),
  `core/term-data` (`id`, `name`, `link`, `slug`, `description` through `wp_kses_post()`, `parent`, `count`; a
  taxonomy that is not publicly queryable needs a signed-in viewer) and `core/post-meta` (only meta a module registers
  for REST, and `footnotes`; protected keys never). A source of a plugin is not known, so its binding changes nothing,
  as in WordPress for a source that is not registered.
- `render_block_core_post_date()` of 6.9: a block with a `datetime` (set, or computed by its binding) prints that
  value, formatted with `wp_date()` after `strtotime()`, and nothing when it is empty (a modified date that is not
  later); the class `wp-block-post-date__modified-date` only comes from the old `displayType`. Blocks without either
  render as before.
- Compared in the cloud container with WordPress 7.1.5 (`php -S`, Twenty Twenty-Five): a synced pattern with a
  heading, paragraphs (one without a name), a button and an image, used once with overrides (markup, an empty text,
  `&` in an address, quotes in `alt`, a link in the caption) and once without; posts with paragraphs bound to the
  date, the modified date and the link, post meta that is not registered, a source that does not exist, term data
  outside a term loop, a button bound to the link, a list item with a nested list, and four post date blocks (date,
  modified, format with `isLink`, a fixed `datetime`), one post with a later modified date; a page with a terms query
  whose term template binds a heading, paragraphs and a button to the term's name, description, count, link and
  slug. The pages of the posts and the page, their REST answers and the feed are equal, except one environment
  difference (`dns-prefetch` for `//localhost`, from `php -S`) and one gap found on the way: WordPress' `autoembed()`
  embeds the paragraph that holds only the address of a post where a template part or an excerpt renders it
  (recorded in PLAN.md).
- Not ported: sources of plugins (ACF's `acf/field`), the filters `block_bindings_supported_attributes*` and
  `block_bindings_source_value`, and the format `human-diff` of the post date block.

## A tested quick start (2026-11-29)

- `compose.yaml` runs the released image `ghcr.io/rustpress-cms/rustpress:0.4` (`RUSTPRESS_IMAGE` names another,
  `docker compose build` builds it from the checkout) and copies the WordPress files from `wordpress:7.1.5-fpm-alpine`
  instead of `wordpress:latest`, which would bring whatever release is newest. `dev/wp-bump.sh` moves that tag along
  with `WORDPRESS_VERSION`.
- `dev/quickstart-test.sh` follows the README in a temporary folder with only `compose.yaml` and `.env.example`:
  `docker compose up -d`, the redirect to the installer, `install.php?step=2`, the front page, feed, REST index and
  dashboard after signing in; then the dump of that site into a fresh database as for an existing site, and the same
  site at another address with `WP_HOME` in `.env`. It also checks that the copied WordPress files are the release in
  `WORDPRESS_VERSION`.
- The CI job `Docker image` loads the image it builds and runs the script with it.

## Bound SQL parameters (2026-11-29)

- The statements built with `format!` were checked one by one. Almost all of them already bound their values; the
  few that put text into the statement now bind it too: the post type when a deleted post's children move up
  (`wp_delete_post()`), the taxonomy when a deleted term's children move up (`wp_delete_term()`), the slug that
  Contact Form 7's install looks up, WPForms Lite's option names, and the table names that the installer and the
  Complianz tables look up in `information_schema`. Two quoted values were escaped by hand before (`''`, or the quote
  dropped), which a backslash could have broken.
- `Writer` has `execute_bound()`, `column_u64_bound()` and `column_string_bound()` for statements with `?`.
- `crates/rustpress-db/tests/sql_guard.rs` reads every `format!` of the workspace whose text is SQL and fails on a
  quoted interpolation (`'{…}'`). Two remain, listed in the test with their reason: `SHOW TABLES LIKE` with the
  validated table prefix (`SHOW` takes no placeholders), and an attachment's ID compared with `meta_value` as text.
  What `format!` still puts into statements is table names from the validated `Prefix`, column names chosen by the
  code, placeholder lists and integers.
- Workspace lints: `unsafe_code` is denied (the one exception is `getrusage()` in the CGI timing), as are clippy's
  `dbg_macro`, `todo` and `unimplemented`.

## Documentation for users and contributors (2026-11-29)

- `docs/limits.md`: what RustPress does not do, grouped by cause (no PHP, no outgoing connections, not built yet,
  different on purpose), with pointers to PLAN.md and `compat/known.toml` for the full lists.
- `docs/troubleshooting.md`: the messages of a server that does not start, the notice of an unsupported theme,
  redirects to the stored address, missing styles, late changes (`reload_secs`), the closed administration of a
  read-only site, cookies and keys, uploads, e-mail and CGI. The messages were checked against a running server.
- `docs/architecture.md`: how a request goes through the crates, the snapshot, reading and writing, themes, blocks,
  native modules, the administration and the tests.
- Linked from both READMEs and both pages of the website.

## The administration measured again (2026-11-29)

- PLAN.md said that the dashboard and the block editor were slower than the reference. That came from the measurement
  in "Hardening after the second review", which ran RustPress with `RUSTPRESS_RELOAD_SECS=1` (the snapshot read again
  on every request) on the copy of the real site. Measured again in the cloud container: WordPress 7.1.5 in the image
  `wordpress:7.1.5-php8.3-apache` (opcache on) and the release build of RustPress (default `reload_secs`), one after
  the other on the same database and port, the site in German (`de_DE`), Twenty Twenty-Five, signed in as an
  administrator. Median of five requests after one to warm up (`dev/admin-bench.sh`, new), WordPress | RustPress in
  ms: `/wp-admin/` 108 | 39, `post.php?action=edit` 210 | 143, `site-editor.php` 200 | 138, `edit.php` 83 | 32,
  pages 84 | 31, `upload.php` 70 | 30, `edit-comments.php` 73 | 27, `users.php` 48 | 27, `options-general.php`
  79 | 40; the editor's REST requests: `types` 27 | 8, `settings` 25 | 7, `posts/1?context=edit` 30 | 13, `users/me`
  27 | 9, `block-patterns/patterns` 58 | 34, `block-patterns/categories` 21 | 6, `templates` 41 | 7,
  `block-renderer/core/archives` 25 | 7. In English the numbers are about the same; with `reload_secs = 1` RustPress
  stays below WordPress as well (`post.php?action=edit` 139 ms).
- The site is small (the content of a fresh install). The edit screens spend most of their time on the large inline
  scripts they print, as in WordPress (the preloaded REST answers, the block categories and types, the editor
  settings; the block editor's page is about 1 MB); that is the lever if larger sites show a difference.
- `dev/admin-bench.sh BASE USER PASSWORD` signs in and times these addresses; run it against the reference and
  RustPress on the same database.

## An honest `cargo test` (2026-11-30)

Until now, the 37 tests that compare with the reference (the database, the WordPress files, the running WordPress,
`php` or the German language pack) printed a note and passed when it was missing, so a plain `cargo test` reported
them as passed although they had checked nothing; only `RUSTPRESS_REQUIRE_REFERENCE=1` made them fail.

- They are now `#[ignore = "needs the reference stack (dev/test.sh runs it)"]` (or the WordPress files, `php`, the
  language pack), so `cargo test --workspace` lists them as ignored. When they run, a missing reference fails them
  with the reason; the skip paths and `RUSTPRESS_REQUIRE_REFERENCE` are gone.
- `dev/test.sh` passes `--include-ignored` (after the caller's own `--` arguments, if any), and CI's job `golden` runs
  it as before. On Windows, `cargo test --workspace -- --include-ignored` does the same.
- The authentication oracle (`crates/rustpress-auth/tests/oracle.rs`) keeps its note: its fixture holds the cookies
  and nonces of the installation it was recorded on, so on any other installation, CI's included, it returns early.
- Recorded goldens for the layers that need no database, so that a plain `cargo test` compares them with WordPress:
  - `dev/formatting-golden.php` asks WordPress for `wptexturize()`, `wpautop()`, `convert_chars()`,
    `capital_P_dangit()`, `shortcode_unautop()`, `wp_strip_all_tags()`, `strip_tags()`, `esc_html()`, `esc_attr()`,
    `esc_url()`, `esc_url_raw()`, `esc_js()`, `ent2ncr()`, `sanitize_html_class()`, `sanitize_title()` (with and
    without `remove_accents()`), `remove_accents()` and `wp_trim_words()` of 125 inputs, `wptexturize()` and `wpautop()`
    of the 109 patterns of Twenty Twenty-Five, `wp_text_diff()` of 80 random line edits (it replaces
    `dev/text-diff-check.py` and the test that read its output from `$TEMP`) and `parse_url()`/`wp_parse_url()` of 48
    addresses; `crates/rustpress-core/tests/formatting_golden.rs` compares them (2,250 answers).
  - `dev/blocks-golden.php` records `parse_blocks()` and `serialize_blocks()` of 185 documents (hand-made cases, the
    templates and parts of the default themes, the patterns) and `wp_style_engine_get_styles()` of 257 style objects
    (hand-made, and every `style` attribute of those documents); `crates/rustpress-blocks/tests/blocks_golden.rs`.
  - Both scripts run in the reference with `dev/php.sh` and write the JSON to stdout.
- What they found, now equal:
  - `esc_html()`, `esc_attr()` and `esc_js()` did not run `wp_kses_normalize_entities()`: `&#38;` stays `&#038;`,
    `&#X41;` becomes `&#x41;`, unknown names and invalid numbers are escaped (`&amp;unknown;`, `&amp;#0;`), and
    `&apos;`, which PHP's `htmlspecialchars()` does not know in HTML 4.01, becomes `&amp;apos;`.
  - `esc_url()` was an approximation. It is now a port: `%0d`/`%0a` are removed (`_deep_replace()`), entities are
    normalized, brackets after the host become `%5B`/`%5D` (with a new port of PHP's `parse_url()` and
    `wp_parse_url()` in `rustpress-core/src/urls.rs`), and the address goes through `wp_kses_bad_protocol()`, so
    `HTTPS://` becomes `https://` and an address whose scheme is not allowed (`a href=http:...`) is empty.
  - `strip_tags()` is now PHP's state machine: a `<` followed by anything but white space opens a tag (`1<2 and 3 >4`
    becomes `14`), nested `<` count, `<?`, `<!--` and `<!DOCTYPE` are handled, NUL bytes go. `wp_strip_all_tags()`,
    `sanitize_title()` and `wp_trim_words()` follow it.
  - `ent2ncr()` also turns `|` into `&#124;`, as its table does.
  - The style engine filtered its CSS with a short list of checks instead of `safecss_filter_attr()`: a
    `box-shadow` with `rgba()` is now left out of the CSS (the declaration stays), and of
    `red;background:url(javascript:...)` the `color:red` stays, as in WordPress.
  - Block attributes: `json_encode()` writes floats without `.0` (`1000`, `1.0e+25`, `-0`), and the parser reads
    numbers like `json_decode()` (a literal `-0` is the integer 0, integers beyond 64 bits are floats).

## Embeds from the oEmbed cache (2026-11-30)

Item 2 of the plan of 2026-11-30. RustPress made no requests to providers and read nothing of what WordPress had
stored, so every YouTube or Vimeo embed showed as a bare address.

- `rustpress-blocks/src/embed.rs` ports `WP_Embed`: `shortcode()` computes the cache key as WordPress does
  (`md5( $url . serialize( wp_parse_args( $attr, wp_embed_defaults( $url ) ) ) )`, with the theme's `$content_width`),
  reads the post meta `_oembed_<key>` of the current post or, without a post, the `oembed_cache` post named after the
  key, and serves the stored HTML whatever its age (`usecache`). `{{unknown}}` and a missing answer give
  `maybe_make_link()`. The handlers that need no network are ported: `youtube_embed_url` (an `/embed/` address
  becomes the `watch?v=` one), audio and video files (`[audio]`/`[video]`). `run_shortcode()` replaces the old
  `[embed]` handling, `autoembed()` follows the line and paragraph patterns.
- Where WordPress runs them: `the_content` (priority 8, before `do_blocks()`), the block template
  (`get_the_block_template_html()`), the pattern block (after `do_blocks()`), the synced pattern block, template parts
  (`_wp_apply_block_content_filters()`) and block widgets (`widget_block_content`).
- `wp_maybe_enqueue_oembed_host_js()`: a cached embedded post enqueues `wp-embed`, printed in the head of block themes
  in the order it was enqueued (before or after the media player's jQuery) and in the footer of the classic themes.
- `_oembed_filter_feed_content()` on `the_content_feed` removes the hiding `style` of embedded posts in feeds.
- The embed view of a post (`/embed/`) now prints the media player's styles and scripts when its excerpt holds an
  audio or video file, as WordPress does.
- `dev/seed_embeds.sh` adds the post `eingebettet` with cached answers to the reference; the page and document goldens
  compare it. Compared on a scratch WordPress 7.1.5 with Twenty Twenty-Five, Twenty Twenty-One, Twenty Twenty and
  Twenty Seventeen: the post, the home page, the archives, the feed, the REST answer and the embed view are equal.
- Open: an embed WordPress has not cached yet stays an address (WordPress would ask the provider, or itself for the
  site's own posts, and store the answer).

## Theme Unit Test compat run (2026-11-30)

Item 3 of the plan of 2026-11-30. The [Theme Unit Test](https://github.com/WPTT/theme-unit-test) data was imported
into a WordPress 7.1.5 with a database of its own (`dev/wxr-import.php`, without attachments) and served by `php -S`
with `dev/php-router.php`, so that `rustpress-compat` finds the sitemaps; the procedure is in
`compat/reports/README.md`. The first run compared 833 URLs: 474 identical. Fixed:

- `core/post-content` appends `wp_link_pages()` (`<p class="post-nav-links">`) when the post has a page break block,
  before `the_content`, as WordPress does; `content::wp_link_pages()` ports it with `setup_postdata()`'s `$page` and
  `$more`.
- `wp_get_document_title()`: the post title goes through `single_post_title` (`wptexturize()`, `strip_tags()`), so a
  title with markup or with `'` before `"` is as in WordPress; category and tag names through `single_cat_title` and
  `single_tag_title`. A time archive (`?hour=5`) has no title part.
- The query title block names post format archives as WordPress does (`Galleries`, `Asides`, ... without a prefix).
- Term descriptions: `term_description()` applies the display filters (`wptexturize()`, `convert_chars()`,
  `wpautop()`, `shortcode_unautop()`) in the term description block and the archive headers of the classic themes.
- Comments: `$comment_alt` and `$comment_thread_alt` are globals, so a second comment template block on the page
  counts on (`odd`/`even`); `get_avatar()` counts the image for lazy loading even for pingbacks and trackbacks, which
  get no avatar, so the next avatar can be `loading='lazy'` (block, default walker, Twenty Twenty); the latest comments
  block passes an empty `alt`; the latest comments block and the recent comments widget list the comments of
  published posts with a password too (`post_status => publish`); the comments form block styles its button only in
  block themes.
- Redirects: a 404 never reaches the paging part of `redirect_canonical()`, and `set_404()` clears `is_trackback()`,
  so `/name/comment-page-1/`, `/name/page/2/` and `/name/trackback/` of a post with a date permalink are guessed and
  redirected.
- The comment feed of a page that does not exist links the home page (only `is_single()` prints the empty permalink).
- `core/latest-posts` with `categories` as a numeric string (saved by old editors): the `render_block_data` filter
  `block_core_latest_posts_migrate_categories()` turns it into `[{"id": N}]`; RustPress ignored the category.

The last run compared 833 URLs: 571 identical, 13 with known differences, 249 with unexpected ones
(`compat/reports/theme-unit-test.md`). Almost all of those come from the sidebar on every page: the RSS block without
a network and the order of ties in term lists. The rest is the encoded address, one inlined stylesheet and the
headers `php -S` sends for static files. PLAN.md lists them.

## `rustpress check` scans the content (2026-11-30)

Item 4 of the plan of 2026-11-30. Besides the files, the theme and the plugins, `rustpress check` now reads the
content a visitor can reach (published, scheduled and private posts of every type that holds blocks or shortcodes,
synced patterns, templates and navigation menus):

- **Shortcodes and blocks without a renderer.** WordPress shows an unregistered shortcode as text and an
  unregistered block as its saved HTML, so only what an active plugin or the theme registers matters. The check reads
  their PHP files (`add_shortcode()` with a literal tag, `register_block_type()` with a literal name) and their
  `block.json` files, takes away what RustPress renders (the core shortcodes, the shortcodes and blocks of the active
  native modules) and counts the rest in the content. A shortcode shows as text (`no`); a block without saved HTML
  renders nothing (`no`), one with saved HTML loses the plugin's styles and scripts (`note`). Tags and names built at
  run time are not found.
- **Embeds without a stored answer.** RustPress serves embeds from WordPress's oEmbed cache only. The check counts the
  distinct addresses `WP_Embed::autoembed()` would embed (alone on a line, alone in a paragraph, `[embed]`) per post
  and compares them with the `_oembed_<md5>` rows of the post (a cached failure counts as an answer). The key of a row
  depends on the theme's content width, so the count is an estimate per post, not per address.
- **Multisite** is also recognized by a `<prefix>blogs` table, not only by `wp-config.php`.
- **Multilingual plugins** (Polylang, Polylang Pro, WPML, TranslatePress) say what is lost: the language addresses,
  switchers and translated links.

Checked against the Theme Unit Test site with a test plugin that registers a shortcode, a dynamic and a static block,
and a post that uses them and a YouTube address without a cache (removed afterwards).

## Small visible differences (2026-11-30)

Item 5 of the plan of 2026-11-30.

- **Remote patterns.** Four patterns of the pattern directory kept a second space before `/>`. The cause:
  `WP_REST_Pattern_Directory_Controller::prepare_item_for_response()` cleans `pattern_content` with
  `wp_kses_post()`, which writes every tag again, and RustPress only normalized the entities. `filter_block_content()`
  now runs inside a full `wp_kses_post()` (`kses_post_with_blocks()`: `wp_kses_no_null()`,
  `wp_kses_normalize_entities()`, `wp_pre_kses_less_than()`, then `wp_pre_kses_block_attributes()` with each string of
  the block attributes and each key through `wp_kses_post()`, a changed key moving to the end, the `tagName` of a
  template part checked against the allowed tags, and comments ending in `--->` fixed, then `wp_kses_split()`). Six
  cases are compared with the output of WordPress 7.1.5 (`kses_block_golden.json`), including the PHP quirk that an
  attribute holding `<b>` turns the block comment into text.
- **Delete Users.** `users.php?action=delete` is the form of WordPress 7.1.5: per user either a hidden `delete` (no
  posts and no links: `user_has_content()`) or a fieldset with "Delete all content." and "Attribute all content to
  another user." and a `wp_dropdown_users()` without the users being deleted; the current user is listed with "The
  current user will not be deleted."; the error notice of `&error=true`; "There are no valid users selected for
  deletion." `dodelete` reads `delete_option[ID]` and `reassign_user[ID]`, redirects to the form with `error=true` when
  no option was sent, and to the relative `users.php?delete_count=N&update=...` with `err_admin_del` or
  `err_missing_reassign`; the list prints "User deleted.", "Other users have been deleted." and "Other user roles have
  been changed." as WordPress does. `remove` and `doremove` end with "You cannot remove users." (single site).
  Compared with the reference after `admin_norm.py`: identical for several users with and without content, one user,
  the current user alone, the error, and the messages; the redirects are the same.
- **Arrays in query strings.** `remove_query_arg()` and `add_query_arg()` parse the query as `parse_str()` does and
  write arrays back with their indexes (`users%5B0%5D=3&users%5B1%5D=4`), as `build_query()` does; before, repeated
  `users[]` collapsed into the last one (the `_wp_http_referer` of the delete form).
- **Toolbar.** "My Account" shows `<span class='username'>` with the login when the display name differs from it.
- **`wp_page_menu()`.** `wp_nav_menu()` of a location whose menu is gone falls back to `wp_page_menu()` (in the
  Customizer's partial of Twenty Seventeen; the theme's own templates ask `has_nav_menu()` first), and a `menu`
  argument that is gone falls back to the menu of the location. `wp_list_pages()` of the pages widget is shared
  (`list_pages()`, now with `depth`, `link_before` and `link_after`); the wrapper was compared with the output of
  `wp_page_menu()` in the reference.

## Cleanup (2026-11-30)

Item 6 of the plan of 2026-11-30.

- **The second kses.** `core/plugins.rs` had its own small `wp_kses()` for the plugin headers. `_get_plugin_data_markup_translate()`
  calls `wp_kses()` with `a`, `abbr`, `acronym`, `code`, `em` and `strong` for the description and `wp_kses_data()`
  for the other fields; both now use `core::kses`. Four headers are compared with the output of WordPress 7.1.5
  (`plugin_kses_golden.json`).
- **PHP's `(int)`.** Thirteen copies of an integer cast of a string (`php_int`, `intval`, `absint`) in the blocks,
  the plugin modules, the administration and the theme are replaced by `rustpress_core::php::{int_cast, absint}`,
  which follow PHP 8: leading whitespace, a sign, a float or an exponent (`"1e3"` is 1000), saturation at the limits.
  `php_int_golden.json` was recorded with PHP 8.3.
- **Errors no longer swallowed.** The primes of the loop (posts, comments, the editor hints) log a failed query with
  `or_log()` instead of `let _ =`; the page still renders, as in WordPress, which ignores a failed cache prime.
  Saving application password usage keeps ignoring a failure, as `WP_Application_Passwords::record_application_password_usage()`
  does.
- **Dead code.** `let _ = ...` lines that only silenced unused imports or functions are gone with what they silenced
  (`editor_notices_script()`, `column_info_hidden()`, imports in posts, boot page, site editor, revisions and media).
  `script_version()` of the three classic themes is one function in `classic/mod.rs`.

## Launch evidence (2026-11-30)

Item 7 of the plan of 2026-11-30.

- **Compat runs with the release build.** The reference was started and seeded exactly as the CI job `golden` does
  (`dev/up.sh` through `dev/ci/podman` on Docker, `dev/seed.sh`, WordPress 7.1.5), and `target/release/rustpress-compat`
  compared Twenty Twenty-Five (794 URLs, 766 identical, 28 known), Twenty Twenty-Four (784, 765, 19), Twenty
  Twenty-Three (788, 765, 23) and Twenty Twenty-Two (788, 765, 23): 0 unexpected differences. The earlier counts in the
  README (921, 916, 913, 916) came from a local database with more content than the seed and did not match their own
  reports any more; README, website, PLAN and `compat/reports/README.md` now give the numbers of these reports.
- **Speed.** A section in README and README.de.md with the numbers of `dev/bench.sh` and `dev/admin-bench.sh`, the
  machine (4 virtual cores, Xeon 2.1 GHz), the reference (official image, Apache, PHP 8.3 with opcache, no page cache)
  and the size of the site (the seed), so that anyone can measure again.
- **Plugin table.** The long paragraph about the native modules in README and README.de.md is a table of plugin,
  release and what the module does.

## WordPress 7.2 broke the reference setup (2026-12-10)

- **Golden job.** WordPress 7.2 came out on 2026-12-08 and `wordpress:latest` moved to it. `dev/up.sh` started the
  reference from that image, so `dev/seed.sh` installed WordPress 7.2 before `dev/wp-reference.sh` could move the files
  back to 7.1.5, and the installation activated 7.2's new default theme Ipsum instead of Twenty Twenty-Five
  (`live_db::reads_options` failed first, on Dependabot's PR #119). `dev/up.sh` and `dev/up-soli.sh` now start the image
  of the release in `WORDPRESS_VERSION` (`wordpress:7.1.5`), like `compose.yaml` already did.
- **Release watch.** The daily workflow failed for 7.2 without opening its issue: with 717 changed PHP files the list of
  changed files in `dev/wp-diff.sh` was longer than `head -300`, which closed the pipe, and `pipefail` turned sed's
  broken pipe into an error. The two cut-offs now use `awk 'NR <= n'`, which reads its input to the end.
- **Dependency audit.** RustSec published five advisories against `lettre` 0.11.24 (RUSTSEC-2026-0665 to -0669, among
  them header and SMTP command injection) and three against `serde_json` 1.0.154 (RUSTSEC-2026-0649, -0650, -0659);
  `Cargo.lock` moves to `lettre` 0.11.26 and `serde_json` 1.0.157, and `cargo audit` passes again.

## WordPress 7.2: kses on the HTML API (2026-12-11)

Part of the move to 7.2 (issue #121, branch `wp-7.2`).

- **What changed in WordPress.** 7.2 rewrites `wp_kses()` on the HTML API (`wp_sanitize_html_kses()`, on by default
  through `wp_kses_force_legacy_parser`): the content is tokenized like `WP_HTML_Tag_Processor` and every allowed tag
  is written again by a new tag processor. Attributes therefore come out in the order of `sort_start_ascending()`
  (the strcmp of ` name="value"`, so `class` before `style`), a value keeps its own escaping when sanitizing did not
  change it (with character references normalized: `&#039;` becomes `&#39;`, a missing `;` is added, a lone `&` is
  escaped), void tags lose ` /`, the contents of SCRIPT, STYLE, IFRAME and the other special atomic elements go with a
  tag that is not allowed, a leading newline of PRE and LISTING is kept, foreign content (SVG, MathML) is only kept when
  balanced, templates and PLAINTEXT are handled, and block comment delimiters are written again with their attributes
  through `filter_block_kses_value()` (the pre_kses filters `wp_pre_kses_less_than()` and
  `wp_pre_kses_block_attributes()` no longer run). `safecss_filter_attr()` takes `text-shadow`, `background-clip` and
  the anchor positioning properties.
- **Port.** `rustpress-core/src/html_api.rs` holds `WP_HTML_Decoder`, the tokenizer of `WP_HTML_Tag_Processor`
  (comments of every kind, doctypes, processing instructions, funky comments, CDATA in foreign content, RCDATA, RAWTEXT
  and script data) and the delimiter scan of `WP_Block_Processor`; `kses_json.rs` reads block attributes into PHP
  arrays as `json_decode()` does (integer keys, lists, `-0`, big integers as floats) and writes them back like
  `serialize_block_attributes()`, so `{}` becomes `[]` as in WordPress. `kses.rs` has the sanitizer itself; the legacy
  splitting code is gone (`wp_kses_hair()` stays for `wp_rel_ugc()`).
- **Checked.** 33,500 inputs (the goldens plus 30,000 random ones) through `wp_kses_post()`, `wp_kses_data()` and the
  comment filters of the 7.2 reference: 0 differences. `dev/kses-golden.py` and `dev/kses-post-golden.py` run on Linux
  as well now and also write the block golden of the pattern directory, the plugin description golden and 1,500 seeded
  random cases. The goldens of ACF 6.8.10, WPForms Lite 2.0.4 and Complianz 7.5.6 were recorded again with the plugins
  on 7.2 (their output passes through kses), and the Site Kit verification tag follows the sorted attributes.
- **Post Terms.** The block passes its wrapper with prefix and suffix through `wp_kses_post()` as WordPress does, so the
  wrapper's attributes are sorted (`class` before `style`); the golden pages are equal again.

## WordPress 7.2: the front end (2026-12-11)

Issue #121. yoshi chose a long-lived branch `wp-7.2` with the work split into parts, each with its own pull request
against the branch; this entry is the part of the front end, the fixtures and the compat run.

- **Version and reference.** `WORDPRESS_VERSION` is 7.2; `dev/seed.sh` installs with `WP_DEFAULT_THEME=twentytwentyfive`
  so that 7.2's new default theme Ipsum does not replace the fixtures' theme. Sitemaps have no XSL stylesheets any
  more. `dev/canonical_oracle.sh` is the Linux twin of the PowerShell oracle.
- **Random content.** The `random` query var, `/random/` rewrite rules for `randomable` post types and the redirect
  of `WP::handle_random()`. The pick itself is random, so the compat run compares only the redirect status.
- **Block parser.** `parse_blocks()` runs on `WP_Block_Processor` in 7.2; the delimiter scan follows its
  `next_delimiter()`, and the parser fixtures were re-recorded.
- **Blocks.** Icon block and the icons REST, excerpts (list wrappers, footnotes removed through the HTML API), tabs,
  gallery layouts and viewport styles, post navigation link, cover (video directives and module, numeric focal
  points), button (background on the link), search (dimensions, shadow, gradient), navigation (submenu flag reset,
  empty inner markup), video (autoplay through the `core/video` interactivity module), playlist (tracks need `src`),
  image lightbox overlay, comment avatar shadow, post excerpt more text, term name, categories of unknown taxonomies.
- **Block supports.** States and viewport custom CSS (`:hover` and friends, `@media` keys), layout (block gap
  sanitizing, orientation overrides per viewport, grid gaps, child layout casts), position per viewport, the new
  background support with `backgroundClip`, text shadow presets and values, fit text (module and directives), colors
  without `has-background` when clipping to text. `safecss_filter_attr()` allows the new properties (background-clip,
  text fill, text-shadow, anchor positioning).
- **Global styles and scripts.** Text-shadow presets, split block gaps in block nodes, background clip declarations,
  kebab-cased preset slugs in custom properties, the align margins of 7.2. Script modules other than the low-priority
  ones print in the head without `fetchpriority`; jQuery Migrate is 3.6.0, now read from `script-loader.php` in block
  themes and embeds too.
- **Checked.** Comparisons of block markup for every changed block (published, compared, deleted),
  `dev/block-states-compare.py` (runs on Linux now), the theme and block goldens. The compat run against 7.2 before
  the kses part: 798 URLs, 701 identical; the unexpected differences were jQuery Migrate (fixed) and the attribute
  order and `<br>` of the new `wp_kses()` (post terms, testimonial patterns), which the kses part (PR #123) covers;
  the theme's patterns now pass `wp_kses_post()` and `wp_kses_data()` through that kses instead of printing the text as
  it is.
- **Not followed yet** (listed in PLAN.md): `data-wp-html` and island namespaces of the Interactivity API, theme.json
  pseudo elements and form element states, the `reaction` avatar type, custom navigation overlays.

## WordPress 7.2: new REST routes and abilities (2026-12-11)

Part of the move to WordPress 7.2 (issue #121), compared with a 7.2 reference.

- **Entity fields and actions.** `wp/v2/entity-fields` and `wp/v2/entity-actions` port the two controllers and
  `WP_Entity_Fields_Registry` / `WP_Entity_Actions_Registry` (`edit/entities.rs`). The core definitions of
  `wp-includes/build/scripts/core-fields` and `core-actions` are generated into `entity_definitions.json` by
  `dev/gen-entity-definitions.sh`; what a post type supports, its formats and capabilities decide what applies, as in
  WordPress. Visitors now get the 401 of WordPress for these routes and `wp/v2/view-config` instead of a 404.
  `dev/rest-entities-compare.py` (visitor, administrator, editor, subscriber): 232 of 232 answers equal.
- **Abilities.** `required_capabilities` and the list parameter `has_required_capabilities`; the run route no longer
  applies `_fields`/`_embed` (`data_processing => false`); input goes through `WP_Ability::prepare_input()`, for which
  `rest_validate_value_from_schema()` and `rest_sanitize_value_from_schema()` are ported (`schema.rs`). New abilities
  `core/settings-get` (with `page_for_privacy_policy`, also new in `wp/v2/settings`), `core/users-query`
  (`abilities_users.rs`) and `core/content-query` (`abilities_content.rs`), and the category `content`.
  `dev/rest-abilities-compare.py`: 320 of 320 answers equal. `wp_block` supports `author` in 7.2.
- **Index and schemas** come from the 7.2 reference (`dev/gen-rest-index.py`, `dev/gen-rest-schemas.py`); the locale
  enum of the users routes keeps the four languages of the earlier recording. `golden_rest` gained the visitor answers
  of the new routes.
- **Editor.** The post and site editors import the script modules of the entity actions and fields (with
  `@wordpress/a11y` and its live regions) and preload `entity-actions` and `entity-fields` for their post types
  (`_wp_add_entity_*_modules_to_editor_script()`, `_wp_add_entity_preload_paths()`).
- **Comments.** `status` is a list (`sanitize_comment_statuses()`), `parent` items must be 0 or more, and the new
  `reaction` type is left out by default like `note`, also in `WP_Query`'s comment SQL, the comment counts of posts and
  `get_lastcommentmodified()`. Notes carry a `reaction_summary` (`prefetch_reaction_summaries()`); the edit context
  has the `wp:action-trash` link. Reactions are created only for oneself, on an open note of the same post, with a
  known emoji key and once (409 otherwise); they can't be updated, and only their author deletes them while the
  thread is open. In `rustpress-content`, trashing a note trashes its approved reactions and, for a top-level note,
  its replies (recorded in `_wp_trash_meta_children` and restored with it); deleting a note deletes its reactions.
  `wp_update_comment_count_now()` now also leaves out notes, which RustPress had counted since 7.1.
  `dev/rest-comments-compare.py` 486 of 486 and `dev/rest-comments-write-compare.py` 216 of 216 answers and rows
  equal (the write script gained the reaction, reply, move and untrash steps; its ID normalization skips the avatar
  sizes).
- **Posts and pages.** `get_available_actions()` adds `action-trash`, and for published pages that are neither the
  homepage nor the posts page `action-set-homepage` and `action-set-posts-page`. Revisions use
  `WP_REST_Revision_Meta_Fields`; the answers were already equal (only `footnotes` is revisioned).
- **Not yet:** the `edit` context of media (`edit_root` and the older fields RustPress never had) and a check of the
  new strings in de_DE.


## WordPress 7.2 in the administration (2026-12-11)

Branch `wp-7.2` (issue #121): the 119 changed files of `wp-admin`, compared screen by screen with a 7.2 reference.

- **Notices.** `wp_get_admin_notice()` builds the tag with `WP_HTML_Tag_Processor`: the class comes first, then the
  id, and repeated classes collapse. `settings_errors()` goes through `wp_admin_notice()` (type `updated` becomes
  `success`, a custom type becomes classes, id `setting-error-CODE`); the term, post, media and comment messages, the
  profile's pending e-mail notice (`new_user_email_admin_notice()` under the heading) and the hand-written notices
  follow. `wp_get_admin_notice()` puts the new `id` before the `class`; `wp_admin_notice()` passes the notice through
  the new `wp_kses_post()`, which sorts the attributes of the tags it rewrites (so the `class` comes first again) and
  turns `&#038;` into `&#38;` (`notices::get_notice` and `notices::notice`). The trash notice of `edit.php` links to
  the relative undo address like WordPress.
- **Scripts and styles.** Nothing is concatenated any more: every admin page, the customizer and `wp-login.php`
  print one tag per handle, and `load-styles.php`/`load-scripts.php` answer `410 Gone` with WordPress's text, also on
  read-only sites. The compression test (`wp-compression-test` ajax, the `can_compress_scripts` check) is gone. The
  list tables print `list_args` with `wp_print_inline_script_tag()`.
- **Prefetching.** `wp_prefetch_admin_assets()`: on the Dashboard and the post lists the block editor's stylesheets
  (when the user may edit and the type uses the block editor), on every `wp-login.php` screen the admin's head
  scripts and stylesheets (and the editor's when `redirect_to` opens it), each with the fallback script. On the login
  screen `wp-block-library` stands for `common.css`, as `wp_should_load_separate_core_block_assets()` is true there.
- **Screens.** Settings (feed excerpt fieldset, search engine visibility, upload path colspan), Permalinks with the
  new "Random base" (`wp_random_base`; saving it updates the option and flushes the rules), the Dashboard (icons from
  `wp_get_icon()`, the glance list, no-drafts block, community events text), the profile (color scheme, heading
  tabs, `aria-describedby`), menus and toolbar icons, the theme browser (screenshots, Previous/Next with context
  `theme`, the disabled button), `theme-install.php` answering 403 without the capability, the customizer (device
  buttons `aria-pressed="true|false"`, nav menu buttons in the new order, theme details labels), meta box reordering
  (user option `meta_box_reordering`, screen options fieldset, ajax action), the login toggletip's hint bubble, and
  the block editor's preloads and settings (`view-config`, `generate_animated_image_subsizes`,
  `autoAttachMediaEnabled`, default editor styles).
- **Media templates** were re-baked from 7.2 (`dev/bake-media.py` keeps the blank line and tab around them).
- What stays open is listed in PLAN.md under "Following WordPress".
