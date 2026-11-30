# What RustPress does not do (yet)

RustPress answers like WordPress 7.1.5 for what it supports, down to the byte. This page lists what it does not support, so you can decide before you switch. `rustpress check` tells you which of these apply to a given site. The full list of open items is in [PLAN.md](../PLAN.md), and every accepted difference is recorded with its reason in [compat/known.toml](../compat/known.toml) and PLAN.md.

## No PHP

RustPress has no PHP interpreter and never will. Everything that WordPress does in PHP is ported to Rust and checked against a real WordPress. That means:

- **PHP plugins do not run.** A plugin with a native module (listed in the [README](../README.md#will-it-run-my-site)) is rebuilt in Rust and takes over while the plugin is active. Any other active plugin is ignored, and whatever it adds to the site is missing. Page builders (Elementor, Divi, WPBakery) and WooCommerce are not supported.
- **Classic PHP themes do not run**, except the ported Twenty Seventeen, Twenty Twenty and Twenty Twenty-One. Their pages answer with a notice (status 503) instead of an empty page, and the administration shows the same warning.
- **Block themes run as they are**, but from their `functions.php` only literal calls such as `register_block_style()` or `wp_enqueue_style()` with fixed arguments are read. A theme whose `functions.php` does more gets a small port; Ollie, Extendable and Bluehost Blueprint have one.
- **PHP snippets** (WPCode and others) do not run. Snippets of HTML, CSS and JavaScript do.
- **The parts of modules marked "Not rebuilt"** in [HISTORY.md](../HISTORY.md) are missing. For example, the administration of Redirection, Site Kit's dashboard and the WPForms form builder are not ported; the website parts of these plugins are.

## No outgoing connections

RustPress makes no requests to other servers, with one exception: the plugin directory of RustPress downloads the release of a plugin that a native module follows from WordPress.org and checks its SHA-256. Because of this:

- No update checks, no theme or plugin directory of WordPress.org, no `credits.php` from api.wordpress.org.
- No remote oEmbed: embeds of YouTube, Vimeo and other providers are not fetched. RustPress serves the answers WordPress stored in its oEmbed cache (post meta `_oembed_*` and `oembed_cache` posts), so a site that ran on WordPress keeps the embeds its pages showed there; an embed WordPress never rendered shows as its address, as in WordPress when the provider does not answer. `rustpress check` counts the embeds without a stored answer.
- No services that call out: Akismet, reCAPTCHA, hCaptcha and Turnstile, Stripe in Contact Form 7, the web API mailers of WP Mail SMTP (SMTP works).
- No `core/rss` block and no RSS widget content.
- The Site Health tests that need a loopback or the network report their own environment.

## Not built yet

- **Multisite.**
- **Saving in the Customizer.** Its page and the preview work; publishing changes does not.
- **A language per request** (the user's own language in the administration, Polylang, WPML). The site has one language, and every language with a WordPress language pack works, including right-to-left ones.
- **Caching of rendered pages.** Pages are rendered on each request (fast enough not to need a page cache plugin, which RustPress makes unnecessary).
- **Small visible differences in the administration**, listed in PLAN.md: the menu fallback `wp_page_menu()` for a menu location whose menu is gone, the delete form of `users.php`, and a few more.

## Different on purpose

- **Read-only by default.** Without `allow_writes` the database session is read-only and the administration is closed. This is safer for a site that only needs to be served.
- **Branding.** The administration, the sign-in and the toolbar say RustPress where they name the software. `branding = false` shows WordPress' texts and logo.
- **No PHP-specific environment.** The Site Health information and the server details describe RustPress, not PHP.

## Ask for what you need

Open a [port request](https://github.com/rustpress-cms/rustpress/issues/new?template=port-request.yml) for a plugin or theme, or port it yourself with [porting-a-plugin.md](porting-a-plugin.md). The plugins people ask for most are ported first.
