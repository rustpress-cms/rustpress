# Troubleshooting

Start with `rustpress check`. With the same configuration as the server (the `RUSTPRESS_*` variables or the TOML file), it reads the WordPress files, the database, the active theme and the plugins, scans the content for shortcodes, blocks and embeds that would not show, and says what runs and what does not. It changes nothing.

For more detail in the server's log, set `RUST_LOG=debug` (or `RUST_LOG=rustpress_server=debug` for the server alone). Under CGI, the details go to the web server's error log and to `rustpress-error.log` next to the program.

## The server does not start

| Message | What to do |
|---|---|
| `rustpress: no database configured: set database_url or RUSTPRESS_DATABASE_URL, or DB_NAME in a wp-config.php (...)` | Set `RUSTPRESS_DATABASE_URL` (`mysql://user:password@host:3306/database`), or point `RUSTPRESS_WP_ROOT` at the folder whose `wp-config.php` defines the database. |
| `rustpress: database error: ... Access denied for user ...` | The user or password is wrong. Characters such as `@`, `:` or `/` in the password must be percent-encoded in the URL; `wp-config.php` values are read as they are. |
| `rustpress: database error: ... Connection refused` (or a timeout) | The database is not running or not reachable at that host and port. With Compose the container waits for MariaDB's health check and restarts until it is up. |
| `rustpress: cannot listen on 127.0.0.1:3000: ...` | Another program uses the port. Set `RUSTPRESS_LISTEN` (or `PORT` in Compose's `.env`). |
| `rustpress: unknown command or option: ...` | The server takes no options. `rustpress --help` lists the commands. |

An empty database is not an error: RustPress serves the installer (`wp-admin/install.php`), and `wp-admin/setup-config.php` when there is no `wp-config.php` yet.

## The website

**Every page answers "This theme is not supported" (status 503).** The active theme is a classic PHP theme without a port. Block themes run as they are. Twenty Seventeen, Twenty Twenty and Twenty Twenty-One are ported. Choose another theme under Appearance › Themes, or ask for a port with a [port request](https://github.com/rustpress-cms/rustpress/issues/new?template=port-request.yml). Feeds, the REST API, the sign-in and the administration keep working.

**Every request redirects to another address.** Like WordPress, RustPress sends requests for another host to the address stored in the `home` and `siteurl` options. To run a copy of a site somewhere else, set `WP_HOME` (Compose's `.env`), `RUSTPRESS_WP_HOME`/`RUSTPRESS_WP_SITEURL`, `wp_home`/`wp_siteurl` in the TOML file, or define `WP_HOME` and `WP_SITEURL` in `wp-config.php`. RustPress reads literal values of these constants, not PHP expressions. Links written into the content keep the old address, as in WordPress.

**Pages have no styles, or `/wp-includes/` and `/wp-content/` files are missing.** `RUSTPRESS_WP_ROOT` must be the WordPress folder with `wp-includes/` and `wp-content/`. RustPress serves the static files from there and reads `block.json`, the themes and the translations. `rustpress check` reports which WordPress release those files are. They should be the release RustPress follows (WordPress 7.1.5).

**Something a plugin adds is missing.** PHP plugins never run. A plugin with a native module takes over while it is active; any other plugin is ignored. `rustpress check` lists which active plugins have a module.

**A change made outside RustPress shows up late.** RustPress keeps the options, the theme and the translations in memory and reads them again once they are older than `reload_secs` (60 seconds by default). This affects changes made with WP-CLI, phpMyAdmin or a WordPress running on the same database; changes made in RustPress's own administration count at once. Restart the server, or set `reload_secs = 1` to read them on every request (slower, meant for development).

## Signing in and the administration

**`/wp-login.php` and `/wp-admin/` answer 404, and forms answer "RustPress is read-only" (405).** Writing is off, which is the default: the database session is read-only and the administration is closed. Set `RUSTPRESS_ALLOW_WRITES=1` (`allow_writes = true`). Contact forms of Contact Form 7 and WPForms Lite work either way, since they only send e-mail.

**Cookies from the old WordPress do not work, or everyone is signed out.** Cookies and nonces are made from the keys and salts of `wp-config.php` (`RUSTPRESS_WP_CONFIG` names another file), as in WordPress. Point RustPress at the same `wp-config.php` and sessions carry over. A site without keys in its configuration gets keys made up and stored in the database, as WordPress does. Changing the keys signs everyone out.

**Uploads fail.** The server's user must be able to write `wp-content/uploads`. The Compose file runs RustPress as user 33, the owner the WordPress images give their files. The largest upload is 64 MiB unless `RUSTPRESS_MAX_UPLOAD_SIZE` (bytes) says otherwise. A reverse proxy in front may have its own limit.

## E-mail

Without `RUSTPRESS_SMTP_URL`, mail goes to the host's `sendmail` as PHP's `mail()` sends it. On a host without `sendmail` it fails, as `wp_mail()` does there. `RUSTPRESS_SENDMAIL` names another program, and `off` sends nothing. With WP Mail SMTP active, its SMTP settings are used.

## Shared hosting (CGI)

**The page says "RustPress could not start. The error log of the web server has the details."** The message is in `rustpress-error.log` next to the program in `cgi-bin/`, and in the web server's error log.

**A file was changed but the page still shows the old one.** RustPress keeps the theme and WordPress files it reads in `cgi-bin/rustpress-cache.bin` and reads a changed file again. If something still looks stale, delete the cache file; the next request writes it again.

**Scheduled posts are not published.** The first request after their time publishes them, as WordPress's `wp-cron` does. That needs `allow_writes`, and `DISABLE_WP_CRON` must not be defined in `wp-config.php`.

**Back to WordPress.** RustPress takes over the site through `.htaccess`. Restore the `.htaccess` that WordPress had, and WordPress serves the site again. The database and the files stay as they are.

## Still stuck?

Open an [issue](https://github.com/rustpress-cms/rustpress/issues). Include the output of `rustpress check`, the version from `rustpress --version` and the lines of the log around the error. Leave out passwords and addresses you do not want to share.
