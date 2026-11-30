# Architecture

RustPress answers HTTP requests for an existing WordPress database and `wp-content/` folder the way WordPress 7.1.5 would. This page shows where each part lives. [AGENTS.md](../AGENTS.md) explains how changes are made and checked, and the table of crates in the [README](../README.md#crates) gives the short version.

## The rule behind every part

WordPress is the oracle. Every function that stands for a WordPress function is ported from the PHP source of that release and names it in a doc comment (`` `wp_trim_excerpt()` ``). Its output is compared byte for byte with a real WordPress through golden tests, compare scripts in `dev/` and `rustpress-compat` runs. That is why the code follows WordPress's own structure (the main query, the template hierarchy, `the_content` filters, `WP_Block`) instead of a design of its own.

## A request

```text
                 rustpress-server (axum, or one CGI request)
                          │
   wp-admin/, wp-login.php, admin-ajax.php ──▶ rustpress-admin   (only with allow_writes)
   wp-comments-post.php                    ──▶ rustpress-content
   static files                            ──▶ statics.rs: wp-includes/, wp-content/, uploads
   /wp-json/ (REST)                        ──▶ rustpress-rest
                          │ everything else
                          ▼
   rustpress-core: parse the request with the rewrite rules, run the main query (WP_Query),
                   canonical redirects, the hooks of native plugins (rustpress-plugins)
                          │
   feeds, sitemaps, robots.txt, embeds ──▶ rustpress-theme / rustpress-core
                          │ an HTML page
                          ▼
   rustpress-theme: template hierarchy → block template (block themes) or the ported classic theme
                          │
   rustpress-blocks: parse and render the blocks (dynamic blocks, block supports, bindings, style engine)
                          │
   rustpress-theme: the document: wp_head(), global styles from theme.json, scripts, wp_footer()
```

The entry point is `handle_request()` in `crates/rustpress-server/src/app.rs`. It tries the administration, the comment form and the REST routes that write, then serves static files, then runs `page()`, which answers the other REST requests and does the rest of the diagram.

## The snapshot

What WordPress loads on every request (the autoloaded options, the rewrite rules, the active theme with its `theme.json` and templates, the block types, the translations, the native modules of the active plugins) RustPress loads once. It keeps it as a snapshot (`Loaded` in `app.rs`; the `Site` of `rustpress-core/src/site.rs`) and reads it again after `reload_secs`, or right after the administration changed something. Requests share the snapshot and query the database only for what the request itself needs (posts, terms, comments, meta), with small per-request caches in `rustpress-db/src/primed.rs`.

In CGI mode every request is a new process. To avoid reading hundreds of files each time, the files RustPress reads are kept in `cgi-bin/rustpress-cache.bin` (`rustpress-core/src/files.rs`), and a changed file is read again.

## Reading and writing

`rustpress-db` holds all SQL. The website and the REST API read through `Db`, whose database session is `READ ONLY`. Writing goes through `Writer` (`rustpress-db/src/write.rs`), which exists only when the site is configured with `allow_writes`. `rustpress-content` builds WordPress's write paths on top of it (`wp_insert_post()`, `wp_delete_term()`, uploads, comments), and the administration and the REST API use those. Values go into SQL as bound parameters; `rustpress-db/tests/sql_guard.rs` checks that none are formatted into a statement.

Values that WordPress stores serialized are read and written byte for byte with `rustpress-phpser` (PHP `serialize()`/`unserialize()`).

## Themes

- **Block themes** run from their files: `theme.json` (with the core's defaults and the user's global styles), the HTML templates and parts, and the patterns. `rustpress-theme/src/block_themes/` holds the small ports of third-party block themes whose `functions.php` does more than literal calls.
- **Classic themes** cannot run without PHP. Twenty Seventeen, Twenty Twenty and Twenty Twenty-One are rebuilt in `rustpress-theme/src/classic/`, template by template. `classic::support()` decides whether a theme runs; one that does not gets the notice page.

## Blocks

`rustpress-blocks` parses the block markup (`parse_blocks()`) and renders it like `WP_Block::render()`: the block supports (colors, typography, spacing, layout, ...), the dynamic blocks in `dynamic/` (one file per core block or group of blocks), block bindings (`bindings.rs`), and the style engine. `block.json` files are read from `wp-includes/blocks/` of the WordPress files, which is why RustPress needs them.

## Native plugin modules

A PHP plugin is rebuilt as a module in `crates/rustpress-plugins`, one module per plugin and release. The framework is in `rustpress-core/src/native.rs`. `NativePlugin` names the plugin file and the release and loads the plugin's settings once per snapshot. `ActivePlugin` has the hooks, named after the WordPress actions and filters they stand for, each with a default that does nothing. A module takes over while its plugin file is listed in `active_plugins`. The plugin's own files stay in `wp-content/plugins/` for their scripts, styles and translations. [porting-a-plugin.md](porting-a-plugin.md) walks through a port.

## The administration and the editor

`rustpress-admin` renders the screens of `wp-admin`, the sign-in and the installer. Screens such as the block editor are WordPress's own JavaScript, served from the WordPress files and talking to `rustpress-rest`. RustPress renders the page around them with the same scripts, settings and preloaded REST answers that WordPress prints. Passwords, cookies, sessions, nonces and capabilities are in `rustpress-auth`.

## Testing

- **Golden tests** in each crate's `tests/` compare RustPress's output with output that WordPress produced for the same input. They are recorded by generators in `dev/` that run PHP in the reference stack (`dev/up.sh`, `dev/seed.sh`). The ones that need the stack are `#[ignore]`d, so a plain `cargo test` lists them as ignored; `dev/test.sh` runs them, and CI starts the stack and runs them all.
- **`rustpress-compat`** crawls a reference WordPress and an in-process RustPress side by side and compares status, headers and bodies of every URL. Its reports are in `compat/reports/`, and the accepted differences in `compat/known.toml`.
- **`dev/quickstart-test.sh`** walks through the Docker quick start of the README with the image CI builds.
- **`dev/wp-diff.sh`** lists the PHP that changed between two WordPress releases and the RustPress files that port it, found through the doc comments.
