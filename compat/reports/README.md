# Compatibility reports

Each report is the output of one `rustpress-compat` run: a reference WordPress and an in-process RustPress
answer the same URLs from the same database, and the tool compares status, headers and bodies. Differences
that are understood and accepted are listed with their reason in [`../known.toml`](../known.toml); anything
else counts as unexpected.

| Reports | Reference | Run |
|---|---|---|
| `twentytwentyfive.md`, `twentytwentyfour.md`, `twentytwentythree.md` (a release build of the branch `wp-7.2`, against the reference as `dev/seed.sh` seeds it, as in CI) | WordPress 7.2 | 2026-12-11 |
| `twentytwentytwo.md` (a release build of `main` after 0.5.0; WordPress 7.2 no longer bundles the theme) | WordPress 7.1.5 | 2026-11-30 |
| `*-ar.md`, `*-de_DE.md`, `*-ja.md`, `*-ru_RU.md` (site languages) | WordPress 7.1.3 | 2026-10-25 |
| `twentytwentyfive-perma-*.md` (permalink structures), `twentytwentyfive-settings-*.md` (reading and discussion settings) | WordPress 7.1.3 | 2026-10-25 |
| `release-twentytwentyfive.md` (the release build) | WordPress 7.1.3 | 2026-10-24 |
| `twentytwentyone.md` (the classic theme Twenty Twenty-One 2.9, with `sidebars_widgets` as after the theme switch) | WordPress 7.1.4 | 2026-11-08 |
| `theme-unit-test.md` (Twenty Twenty-Five with the [Theme Unit Test](https://github.com/WPTT/theme-unit-test) data in a database of its own, see below) | WordPress 7.1.5 | 2026-11-30 |
| `extendable.md` (Extendable 2.2.0), `bluehost-blueprint.md` (Bluehost Blueprint 1.0.2): third-party block themes with their `functions.php` ported | WordPress 7.1.4 | 2026-11-09 |

The older runs are kept until they are repeated against the current release; they predate several fixes,
so a difference listed there may be gone. The median times are those of one local run of the reference
stack (`dev/up.sh`) and are no benchmark.

What the runs cover: everything the reference lists in its sitemaps and REST API, plus fixed probes such as
feeds, archives, search, 404 pages, redirects and the files of the front page. They run RustPress without
`allow_writes`, so sign-in and `wp-admin` are not part of them; those, the installer and the native plugin
modules are compared with their own scripts and golden tests in [`dev/`](../../dev).

To repeat a run:

```sh
dev/up.sh && dev/seed.sh
cargo run --release -p rustpress-compat -- --report compat/reports/twentytwentyfive.md
```

### Theme Unit Test

The [Theme Unit Test](https://github.com/WPTT/theme-unit-test) data of the theme review team (edge cases of titles,
markup, comments, pagination, post formats and blocks) runs against a WordPress of its own, so the seeded reference
stays as it is. The run of `theme-unit-test.md` used a WordPress 7.1.5 under `php -S` with a local MariaDB:

```sh
# A copy of the WordPress files with DB_NAME 'wp_tut' and WP_HOME/WP_SITEURL http://localhost:3100 in wp-config.php,
# the WordPress Importer plugin in wp-content/plugins, then wp_install() and permalinks /%year%/%monthnum%/%day%/%postname%/.
php -d memory_limit=1G -r '$_SERVER["HTTP_HOST"]="localhost:3100"; define("WP_ADMIN", true); require "wp-load.php"; require $argv[1];' \
    /path/to/rustpress/dev/wxr-import.php themeunittestdata.wordpress.xml
php -S 127.0.0.1:3100 /path/to/rustpress/dev/php-router.php
cargo run --release -p rustpress-compat -- --reference 127.0.0.1:3100 --host localhost:3100 \
    --db mysql://wordpress:wordpress@127.0.0.1/wp_tut --wp-root /path/to/that/wordpress --limit 2000 \
    --report compat/reports/theme-unit-test.md
```

The attachments are not imported (they would be downloaded). What this setup adds to the report and is not a
difference of RustPress: the `dns-prefetch` link of `php -S` (its `SERVER_NAME` is `127.0.0.1`), the headers of static
files that `php -S` serves itself, and the fixed probes of the seeded reference (`/buecher/`, `/termine/`, ...) that
have no content here.

