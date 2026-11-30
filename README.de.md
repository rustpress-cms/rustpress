# RustPress

[Website](https://rustpress-cms.github.io/rustpress/de/) · [English](README.md) · **Deutsch**

Ein WordPress-Ersatz in Rust: Bestehende WordPress-Seiten mit einem Block-Theme laufen **ohne PHP** und **ohne Konvertierung der Datenbank**. RustPress liest die vorhandene MySQL/MariaDB (`wp_*`-Schema) und das vorhandene `wp-content/` und liefert dieselben Antworten wie WordPress. Mit `allow_writes` laufen auch Anmeldung, Kommentare und die Verwaltung (`wp-admin`).

Unterstützt werden **Block-Themes** (`theme.json` + HTML-Templates; geprüft mit den Standard-Themes, Frost, Ollie, Extendable und Bluehost Blueprint, bei den letzten drei mit nachgebauter `functions.php`) und als Rust-Nachbau die klassischen Themes **Twenty Seventeen**, **Twenty Twenty** und **Twenty Twenty-One**. Andere klassische PHP-Themes und PHP-Plugins laufen bewusst nicht; wichtige Plugins werden als native Module nachgebaut, die übernehmen, solange das Plugin aktiv ist; seine Dateien bleiben in `wp-content/plugins`. Die Tabelle unten nennt sie. In der Verwaltung zeigt **Plugins › Plugin hinzufügen** genau diese Plugins und installiert oder aktualisiert mit einem Klick auf die Version, der das Modul folgt. Der aktuelle Stand und die Planung stehen in [PLAN.md](PLAN.md).

| Plugin | Version | Was das Modul übernimmt |
|---|---|---|
| **WP Date Remover** | 1.1.3 | blendet das Datum der Beiträge in den gewählten Kategorien aus, mit seiner Einstellungsseite |
| **SVG Support** | 2.6.1 | Webseite, Einstellungen und bereinigte SVG-Uploads |
| **Contact Form 7** | 6.2.4.1 | Formulare, Prüfung, Spam-Schutz und E-Mail auf der Webseite; Formularliste, Editor, Dashboard und Integrationsseite in der Verwaltung |
| **Yoast SEO** | 28.8 | der Kopf der Webseite (Titel, Meta-Beschreibung, Robots, Canonical, Open Graph, Twitter, Schema-Graph), XML-Sitemaps, Breadcrumbs, `robots.txt`, `yoast_head` in der REST-API und die Änderungen an den Feeds |
| **Redirection** | 5.10.1 | Weiterleitungen mit allen Bedingungen und Aktionen, eigene Kopfzeilen, die kanonische Domain, Zähler und die Protokolle von Weiterleitungen und 404-Seiten |
| **Advanced Custom Fields** | 6.8.10 | die in ACF angelegten Post-Typen und Taxonomien, das Feld `acf` der REST-API (roh oder mit `?acf_format=standard`), der Shortcode `[acf]`, Felder im Kommentarformular und in den Bearbeiten-Masken von Kommentaren, Beiträgen (Block- und klassischer Editor), Begriffen, Benutzern und Medien, Listen und Editoren der Feldgruppen, Post-Typen und Taxonomien, Export und Import |
| **Classic Editor** | 1.7.0 | die klassische Bearbeiten-Maske statt des Block-Editors, mit den Einstellungen und der Wahl je Benutzer und Beitrag |
| **WPForms Lite** | 2.0.4 | Formulare auf der Webseite, Prüfung, Spam-Schutz, Bestätigungen und die Benachrichtigungs-Mails in den Vorlagen des Plugins |
| **Site Kit by Google** | 1.191.0 | nur die Tags auf der Webseite: Analytics mit Consent Mode und Opt-out für angemeldete Benutzer, Website-Bestätigung; nicht das Dashboard |
| **Complianz – GDPR/CCPA Cookie Consent** | 7.5.6 | das Cookie-Banner mit seinen Einstellungen, die Statistik-Skripte, der Cookie-Blocker mit Platzhaltern, die öffentlichen REST-Routen, die Einwilligungs-Shortcodes, der Einwilligungsbereich und die erzeugte Cookie-Richtlinie jeder Region mit der Cookie-Liste |
| **WPCode Lite** | 2.4.1 | die globalen Skripte für Kopf, Body und Fuß und die seitenweiten Snippets mit ihren Bedingungen und dem Shortcode `[wpcode]`; PHP-Snippets laufen nicht |
| **Disable Comments** | 2.9.1 | Kommentare und Pings überall, je Inhaltstyp oder nach Regeln aus, auf der Webseite und in der REST-API |
| **WP Mail SMTP** | 4.10.4 | die E-Mails der Seite über den SMTP-Server aus den Einstellungen, mit deren Absender; nicht die Versanddienste per Web-API |

## Läuft meine Seite?

`rustpress check` mit der Konfiguration der Seite (dieselben `RUSTPRESS_*`-Variablen oder dieselbe TOML-Datei wie der Server) liest die WordPress-Dateien, das aktive Theme und die aktiven Plugins und sagt, was davon läuft. Danach durchsucht es die Inhalte nach Shortcodes und Blöcken, die ein aktives Plugin oder das Theme registriert und RustPress nicht darstellt, und nach Einbettungen ohne gespeicherte Antwort ihres Anbieters. Es ändert nichts.

```text
$ RUSTPRESS_DATABASE_URL=mysql://user:pass@localhost/wordpress RUSTPRESS_WP_ROOT=/var/www/html rustpress check
[ok  ] WordPress files 7.1.5: the release RustPress follows
[ok  ] Address: https://example.com (stored in the database; requests for another host are redirected there, define WP_HOME and WP_SITEURL to try the site elsewhere)
[ok  ] Theme twentytwentyfive: block theme, runs as it is
[ok  ] Plugin wordpress-seo/wp-seo.php 28.8: native module
[no  ] Plugin elementor/elementor.php 3.30.0: PHP plugin without a native module; RustPress ignores it
[note] Embeds: 2 embed(s) in 2 post(s) have no stored answer from their provider; RustPress shows the address as a link where WordPress would ask the provider (view these posts once in WordPress to fill the cache)
[ok  ] Content: 214 post(s), template(s) and pattern(s) scanned
```

Läuft das aktive Theme nicht, antwortet die Website statt mit einer leeren Seite mit einem Hinweis (Status 503), der das Theme nennt, und die Verwaltung zeigt dieselbe Warnung, bis ein anderes Theme gewählt ist. `rustpress --help` zeigt die Befehle, `rustpress --version` die Version und das WordPress-Release, dem sie folgt.

| Läuft | Läuft (noch) nicht |
|---|---|
| Block-Themes, auch Twenty Twenty-Two bis Twenty Twenty-Five, Frost, Ollie, Extendable und Bluehost Blueprint | Klassische PHP-Themes außer Twenty Seventeen, Twenty Twenty und Twenty Twenty-One (Astra, GeneratePress, Divi, Hello Elementor, …) |
| Twenty Seventeen, Twenty Twenty und Twenty Twenty-One (nativ nachgebaut) | Page-Builder (Elementor, Divi, WPBakery) und WooCommerce |
| Yoast SEO, Contact Form 7, WPForms Lite, Redirection, Advanced Custom Fields, Classic Editor, Complianz (Banner, Cookie-Blocker, Cookie-Richtlinie), Site Kit by Google (Website-Tags), WPCode (Skripte, kein PHP), Disable Comments (Website und REST-API), WP Mail SMTP (SMTP), SVG Support, WP Date Remover | Alle anderen PHP-Plugins: Sie werden ignoriert, was sie zur Seite beitragen, fehlt |
| Plugins, die RustPress überflüssig macht: Seiten-Caches, WP Mail SMTP | Multisite, das Speichern im Customizer (Seite und Vorschau funktionieren), PHP in der `functions.php` eines Block-Themes über einfache Registrierungen hinaus |
| Jede Sprache, für die WordPress ein Sprachpaket hat | Dienste mit ausgehendem HTTP (Akismet, reCAPTCHA, Update-Prüfung) |

Fehlt ein Plugin, hilft eine [Port-Anfrage](https://github.com/rustpress-cms/rustpress/issues/new?template=port-request.yml); wer selbst nachbauen will, findet die Anleitung in [docs/porting-a-plugin.md](docs/porting-a-plugin.md) (englisch). Was RustPress nicht kann, steht ausführlicher in [docs/limits.md](docs/limits.md), Hilfe bei Problemen in [docs/troubleshooting.md](docs/troubleshooting.md) (beide englisch).

## Was funktioniert

- Seiten, Beiträge, Archive, Suche, 404 mit dem Block-Theme der Seite, verglichen mit WordPress Body für Body (inklusive Bildern: Beitragsbild, Logo, Bild-Blöcke, Galerien, `srcset` und Lazy-Loading)
- Canonical-Redirects (`/beitrag` → `/beitrag/`, `?p=5` → Permalink, …)
- Feeds (RSS2, Atom, Kommentar-Feeds), Sitemaps, `robots.txt`
- REST-API `wp/v2` (Beiträge, Seiten, Medien, Kategorien, Schlagwörter, Benutzer, Kommentare), mit `allow_writes` auch schreibend
- Verwaltung (`wp-admin`): Anmeldung, Beiträge und Seiten mit dem Block-Editor, Medien, Kommentare, Benutzer, Einstellungen, Datenschutz, Export
- Installer wie WordPress (`setup-config.php`, `install.php`), lädt auf Wunsch die WordPress-Dateien herunter
- `rustpress check` prüft vorab, ob eine Seite läuft
- Shared Hosting als CGI-Programm (statisch gelinktes Binary, Konfiguration aus `wp-config.php`)
- E-Mail per SMTP (`RUSTPRESS_SMTP_URL`) oder wie PHPs `mail()` über `sendmail` des Hosts, auch für Kontaktformulare
- Statische Dateien aus `wp-content/` und `wp-includes/`
- Alle Sprachen, für die WordPress ein Sprachpaket hat (siehe [Sprachen](#sprachen))

## Geschwindigkeit

Gemessen am 2026-11-30 mit [`dev/bench.sh`](dev/bench.sh) und [`dev/admin-bench.sh`](dev/admin-bench.sh) auf einer Maschine (4 virtuelle Kerne, Intel Xeon 2,1 GHz, Linux): das Referenz-WordPress 7.1.5 im offiziellen Image `wordpress` (Apache, PHP 8.3, Opcache an, kein Seiten-Cache) und der Release-Build von RustPress, beide auf derselben MariaDB 11 mit der kleinen Testseite von `dev/seed.sh`. Auf einer anderen Maschine oder mit einer größeren Seite sehen die Zahlen anders aus; mit den Skripten lässt sich selbst messen.

| Adresse | WordPress, 1 Client | RustPress, 1 Client | WordPress, 8 Clients | RustPress, 8 Clients |
|---|---:|---:|---:|---:|
| `/` | 108 ms | 21 ms | 36 Anfr./s | 205 Anfr./s |
| ein Beitrag | 100 ms | 29 ms | 43 Anfr./s | 170 Anfr./s |
| eine Kategorie | 79 ms | 20 ms | 57 Anfr./s | 255 Anfr./s |
| `/feed/` | 79 ms | 16 ms | 56 Anfr./s | 274 Anfr./s |
| `/wp-json/wp/v2/posts` | 97 ms | 13 ms | 49 Anfr./s | 359 Anfr./s |

Als CGI-Programm (ein Prozess pro Anfrage, wie beim Shared Hosting) braucht eine Seite 45 bis 60 ms, davon etwa 22 ms für den Start. In der Verwaltung (Median aus fünf Anfragen, angemeldet) braucht das Dashboard 30 statt 115 ms, die Beitragsliste 34 statt 88 ms, der Block-Editor 131 statt 213 ms und die REST-Anfragen des Editors 6 bis 47 statt 19 bis 74 ms.

## Abgrenzung zu ähnlichen Projekten

Auch andere Projekte wollen WordPress-Seiten woanders hinbringen. Sie beantworten andere Fragen:

| Projekt | Ansatz | Nutzt die bestehende Datenbank und `wp-content/` | Wie die Kompatibilität geprüft wird |
|---|---|---|---|
| **RustPress** | WordPress-Kern, Block-Themes, drei klassische Themes und ausgewählte Plugins in Rust nachgebaut; kein PHP | ja, unverändert | Byte für Byte gegen ein echtes WordPress: Golden-Tests und `rustpress-compat`-Läufe; jede akzeptierte Abweichung steht mit Begründung in einer Liste |
| [WpDotNet](https://github.com/iolevel/wpdotnet-sdk) (PeachPie) | kompiliert das PHP von WordPress selbst nach .NET | ja; PHP-Plugins und -Themes laufen grundsätzlich | es ist der Code von WordPress |
| [LegacyToRustProject/RustPress](https://github.com/LegacyToRustProject/RustPress) (gleicher Name, anderes Projekt) | ein Rust-CMS auf den `wp_*`-Tabellen; Themes und Plugins per KI konvertiert | ja | „visuelle Parität“ mit WordPress, laut seiner README |
| [OxidePress](https://github.com/Vabian124/OxidePress) | ein Fork des Projekts darüber; führt PHP-Plugins in einem `php`-CLI-Prozess aus | ja | |
| [Daypress](https://github.com/Trooper-lab/Daypress) | ein Rust-CMS mit eigener SQLite-Datenbank und einem Teil der REST-API `wp/v2` | importiert einen WXR-Export | |
| [EmDash](https://github.com/emdash-cms/emdash) (Cloudflare) | ein TypeScript-CMS auf Astro | importiert einen WXR-Export; Blöcke werden zu Portable Text | |

Kurz: Wer jedes PHP-Plugin braucht, fährt mit WpDotNet WordPress selbst. Wer ein neues CMS will, importiert seine Inhalte in EmDash oder Daypress. RustPress ist dafür da, eine WordPress-Seite genau so zu behalten, wie sie ist, mit Datenbank und Dateien, und sie ohne PHP auszuliefern; was es unterstützt, antwortet bis aufs Byte wie WordPress, und was nicht, sagt `rustpress check` vor dem Umstieg. Die Angaben zu den anderen Projekten stammen von deren eigenen Seiten (November 2026).

## Starten

Jedes [Release](https://github.com/rustpress-cms/rustpress/releases) enthält fertige Builds: statische Linux-Binaries (x86_64, aarch64, armv7, armv6, i686), auch als `.deb`, `.rpm` und `.apk`, dazu macOS (Intel und Apple Silicon), Windows (x64, x86, ARM64) und FreeBSD. Das Container-Image ist `ghcr.io/rustpress-cms/rustpress` für amd64, arm64, arm/v7, arm/v6 und 386. Getestet wird in der CI auf x86_64-Linux, für Windows wird dort gebaut; die übrigen Ziele sind cross-kompiliert und ungetestet, Fehlerberichte dazu sind willkommen. Aus den Quellen:

```sh
cargo run --release -p rustpress-server
```

Konfiguration über eine TOML-Datei (`RUSTPRESS_CONFIG=pfad.toml`) und/oder Umgebungsvariablen, die Variablen gewinnen:

```toml
database_url = "mysql://wordpress:geheim@127.0.0.1:3306/wordpress"
table_prefix = "wp_"
wp_root      = "/var/www/html"   # enthält wp-content/ und wp-includes/
listen       = "127.0.0.1:3000"
reload_secs  = 60                # Optionen und Theme werden so oft neu gelesen
wp_home      = "http://localhost:3000"   # wie WP_HOME: die Adresse der Seite statt der gespeicherten
wp_siteurl   = "http://localhost:3000"   # wie WP_SITEURL
```

`RUSTPRESS_DATABASE_URL`, `RUSTPRESS_TABLE_PREFIX`, `RUSTPRESS_WP_ROOT`, `RUSTPRESS_LISTEN`, `RUSTPRESS_RELOAD_SECS`, `RUSTPRESS_WP_HOME`, `RUSTPRESS_WP_SITEURL` überschreiben die Datei. Ohne `wp_home`/`wp_siteurl` gelten die Konstanten `WP_HOME` und `WP_SITEURL` aus `wp-config.php`, wie bei WordPress. Ohne `allow_writes = true` (`RUSTPRESS_ALLOW_WRITES=1`) läuft die Datenbankverbindung in einer `READ ONLY`-Session, und Anmeldung und Verwaltung bleiben geschlossen; Kontaktformulare (Contact Form 7, WPForms Lite) lassen sich trotzdem absenden, sie verschicken nur E-Mails. TLS übernimmt ein vorgeschalteter Proxy. Verwaltung, Anmeldung und Werkzeugleiste zeigen RustPress statt WordPress (Name, Logo, Hilfe-Links); `branding = false` (`RUSTPRESS_BRANDING=0`) stellt die Texte von WordPress wieder her.

## Mit Docker betreiben

Das `Dockerfile` baut ein kleines Alpine-Image mit einem statisch gelinkten `rustpress`; `compose.yaml` startet es zusammen mit MariaDB. Aus einem leeren Ordner:

```sh
cp .env.example .env          # Passwort und Adresse eintragen
docker compose up -d          # legt ./wordpress mit den WordPress-Dateien an
```

Compose nimmt das veröffentlichte Image (`ghcr.io/rustpress-cms/rustpress:0.5`) und die Dateien von WordPress 7.1.5, dem Release, dem RustPress folgt; `docker compose build` baut das Image stattdessen aus dem Checkout. Danach die Seite im Browser öffnen und dem Installer folgen. Für eine bestehende Seite zeigt `WORDPRESS_DIR` in `.env` auf ihren WordPress-Ordner, und ihr Datenbank-Dump wird vor dem ersten Start eingespielt:

```sh
docker compose up -d db
docker compose exec -T db sh -c 'mariadb -uwordpress -p"$MARIADB_PASSWORD" wordpress' < dump.sql
docker compose up -d
```

Die Seite behält die Adresse aus dem Dump (`siteurl` und `home`) und leitet jede Anfrage dorthin um. Um eine Kopie unter einer anderen Adresse auszuprobieren, `WP_HOME` in `.env` setzen (oder wie bei WordPress `WP_HOME` und `WP_SITEURL` in `wp-config.php` definieren); RustPress liest feste Werte dieser Konstanten, keine Ausdrücke wie `'http://' . $_SERVER['HTTP_HOST']`. Links im Inhalt behalten die alte Adresse, wie bei WordPress.

`dev/quickstart-test.sh` geht diese Schritte durch (Installer, Import, `WP_HOME`) und prüft jeden; CI führt es bei jeder Änderung aus.

RustPress lauscht auf Port 3000; TLS übernimmt ein vorgeschalteter Proxy.

## Sprachen

RustPress kennt keine Sprache im Code. Texte, Monats- und Wochentagsnamen, Anführungszeichen, Zahlenformat, Textrichtung, Pluralregeln und Wortzählung kommen aus denselben Sprachpaketen wie bei WordPress (`wp-content/languages/<locale>.mo`, `languages/themes/<theme>-<locale>.mo`). Eine weitere Sprache braucht deshalb nur ihr Sprachpaket (zum Beispiel mit `wp language core install <locale>` oder aus translate.wordpress.org); die Sprache der Seite ist die Option `WPLANG`. Rechts-nach-links-Sprachen erhalten `dir="rtl"`, die Body-Klasse `rtl` und die `-rtl`-Stylesheets. Das Konzept steht in [PLAN.md](PLAN.md#lokalisierungskonzept).

## Entwickeln und testen

Wie am Projekt gearbeitet wird (WordPress als Orakel, Referenz-Stack, Golden-Tests, native Plugin-Module), steht für Mitwirkende und Coding-Agents in [AGENTS.md](AGENTS.md), [CONTRIBUTING.md](CONTRIBUTING.md), [docs/porting-a-plugin.md](docs/porting-a-plugin.md) und [docs/architecture.md](docs/architecture.md) (alle englisch). Sicherheitslücken bitte vertraulich melden, siehe [SECURITY.md](SECURITY.md).

Die Tests vergleichen RustPress mit einem echten WordPress. Dafür gibt es einen Referenz-Stack (rootless Podman in WSL2; MariaDB auf `:3306`, WordPress 7 mit Twenty Twenty-Five auf `:8080`):

```sh
dev/up.sh     # Container starten
dev/seed.sh   # Testinhalte anlegen
dev/test.sh   # cargo test --workspace, auch mit den Tests, die den Stack brauchen
```

Ein einfaches `cargo test --workspace` führt alles aus, was keinen Stack braucht, und meldet die Golden-Tests, die ihn brauchen, als ignoriert; `dev/test.sh` (unter Linux) oder `cargo test --workspace -- --include-ignored` führt sie aus. Unter Windows muss Cargo in PowerShell laufen (Git-Bash's `link.exe` verdeckt den MSVC-Linker).

### Kompatibilitätslauf

`rustpress-compat` vergleicht RustPress mit dem Referenz-WordPress über viele URLs auf einmal (feste Proben, alles, was die Sitemaps und die REST-API der Referenz auflisten, die Dateien der Startseite) und schreibt einen Markdown-Bericht. Verglichen werden Status, Header und je nach Art Body (HTML-Dokumente: Titel, Body-Klassen, jedes Element des Heads, Body, Footer, zuletzt Byte für Byte), Feeds, Sitemaps und REST-Antworten.

```sh
cargo run -p rustpress-compat -- --report compat/reports/twentytwentyfive.md
dev/compat.ps1                      # TT25, TT24 und TT23 nacheinander auf der Referenz aktivieren und vergleichen
cargo run -p rustpress-compat -- --dump /ueber-uns/   # beide Antworten nach compat/dump/ schreiben
```

Abweichungen, die verstanden und bewusst akzeptiert sind, stehen mit Begründung in `compat/known.toml`; nur andere Abweichungen lassen den Lauf fehlschlagen. Die Berichte liegen unter `compat/reports/`; [compat/reports/README.md](compat/reports/README.md) sagt, aus welchem Lauf welcher stammt. Anmeldung, Verwaltung, Installer und Plugin-Module prüfen eigene Golden-Tests und Skripte in `dev/`.

### Neuen WordPress-Versionen folgen

`WORDPRESS_VERSION` nennt die Version, der RustPress folgt; der Installer lädt sie herunter, und `dev/up.sh` hält das Referenz-WordPress auf ihr (automatische Updates aus). Ein täglicher Workflow eröffnet für jede neuere Version ein Issue mit dem geänderten PHP-Code, den RustPress-Dateien, die ihm folgen, und den Schritten für den Umstieg:

```sh
dev/wp-diff.sh 7.1.4 7.1.5    # derselbe Bericht lokal, dazu der vollständige PHP-Diff
dev/wp-bump.sh 7.1.5          # neue Version setzen und das Referenz-WordPress darauf bringen
```

## Crates

| Crate | Aufgabe |
|---|---|
| `rustpress-phpser` | PHP-`serialize`/`unserialize`, byte-genau |
| `rustpress-db` | Zugriff auf das WordPress-Schema (sqlx) |
| `rustpress-core` | Optionen, Rewrite-Regeln, Hauptabfrage, Template-Hierarchie, Canonical, Sitemaps |
| `rustpress-blocks` | Block-Parser und -Renderer, Block-Supports, Style-Engine |
| `rustpress-theme` | `theme.json`, Templates, Global Styles, Dokument und Feeds, Twenty Seventeen, Twenty Twenty, Twenty Twenty-One |
| `rustpress-content` | Schreiben von Beiträgen, Begriffen, Benutzern, Kommentaren und Uploads |
| `rustpress-auth` | Passwörter, Cookies, Sitzungen, Nonces und Berechtigungen |
| `rustpress-admin` | `wp-admin`, Anmeldung und Installer |
| `rustpress-rest` | REST-API |
| `rustpress-mail` | E-Mail |
| `rustpress-plugins` | native Module, die WordPress-Plugins ersetzen |
| `rustpress-server` | axum-Server und CGI-Modus |
| `rustpress-compat` | Vergleichslauf gegen ein echtes WordPress mit Bericht |

## Lizenz

RustPress steht unter der GNU General Public License, Version 2 oder (nach deiner Wahl) jeder späteren Version (GPL-2.0-or-later), siehe [LICENSE](LICENSE).

RustPress ist ein Nachbau von WordPress in Rust. Texte, Vorlagen, Daten und die Nachbauten von Twenty Seventeen, Twenty Twenty und Twenty Twenty-One stammen aus WordPress, © die WordPress-Mitwirkenden, ebenfalls unter GPLv2 oder später.

RustPress ist ein unabhängiges Projekt und steht in keiner Verbindung zur WordPress Foundation oder zu Automattic. WordPress ist eine eingetragene Marke der WordPress Foundation.
