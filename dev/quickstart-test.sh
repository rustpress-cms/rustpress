#!/usr/bin/env bash
# Walks through the quick start of the README with Docker Compose, the way a new user would, and checks each step:
#
#   1. a new site: `docker compose up -d` from an empty folder, then the installer in the browser (install.php);
#   2. an existing site: its database dump imported into a fresh database before the first start;
#   3. the same site at another address with WP_HOME in .env.
#
# The image under test is RUSTPRESS_IMAGE (default: the one compose.yaml names). CI builds it from the checkout
# first; locally, `docker compose build` or `docker build -t rustpress:local .` does the same.
#
#   RUSTPRESS_IMAGE=rustpress:local dev/quickstart-test.sh
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
port=${PORT:-3000}
work=$(mktemp -d)
project=rustpress-quickstart-$$
compose() { docker compose -p "$project" --project-directory "$work" -f "$work/compose.yaml" "$@"; }
cleanup() {
    status=$?
    if [ "$status" -ne 0 ]; then
        echo "--- logs" >&2
        compose logs --no-color --tail 50 >&2 || true
    fi
    compose --profile tools down -v --remove-orphans >/dev/null 2>&1 || true
    # The WordPress files belong to uid 33 of the containers.
    docker run --rm -v "$work:/w" alpine:3.22 rm -rf /w/wordpress >/dev/null 2>&1 || true
    rm -rf "$work"
    exit "$status"
}
trap cleanup EXIT
fail() {
    echo "FAIL: $*" >&2
    exit 1
}
step() { echo "== $*"; }

# Waits until RustPress answers at all (any status), for at most two minutes.
wait_for_site() {
    for _ in $(seq 120); do
        if curl -so /dev/null "http://127.0.0.1:$port/wp-includes/css/dashicons.min.css"; then
            return 0
        fi
        sleep 1
    done
    fail "RustPress does not answer on port $port"
}

# The files a user copies into an empty folder.
cp "$repo/compose.yaml" "$repo/.env.example" "$work/"
cp "$work/.env.example" "$work/.env"
sed -i "s/^DB_PASSWORD=.*/DB_PASSWORD=quickstart-$$/; s/^PORT=.*/PORT=$port/; s|^SITE_URL=.*|SITE_URL=http://localhost:$port|" "$work/.env"
if [ -n "${RUSTPRESS_IMAGE:-}" ]; then
    echo "RUSTPRESS_IMAGE=$RUSTPRESS_IMAGE" >>"$work/.env"
fi

step "new site: docker compose up -d"
compose up -d --quiet-pull
wait_for_site
test -f "$work/wordpress/wp-includes/version.php" || fail "the WordPress files were not copied"
wp_version=$(sed -n "s/^\$wp_version = '\(.*\)';/\1/p" "$work/wordpress/wp-includes/version.php")
[ "$wp_version" = "$(tr -d '[:space:]' <"$repo/WORDPRESS_VERSION")" ] ||
    fail "the WordPress image brings $wp_version, RustPress follows $(cat "$repo/WORDPRESS_VERSION")"

step "the front page sends the browser to the installer"
location=$(curl -s -o /dev/null -w '%{redirect_url}' "http://localhost:$port/")
[ "$location" = "http://localhost:$port/wp-admin/install.php" ] || fail "redirect to '$location'"
curl -sf "http://localhost:$port/wp-admin/install.php" | grep -q 'name="weblog_title"' || fail "no installer form"

step "the installer creates the site"
curl -sf "http://localhost:$port/wp-admin/install.php?step=2" \
    --data-urlencode "weblog_title=Quick Start Site" \
    --data-urlencode "user_name=admin" \
    --data-urlencode "admin_password=Quick-start-1234" \
    --data-urlencode "admin_password2=Quick-start-1234" \
    --data-urlencode "admin_email=admin@example.com" \
    --data-urlencode "blog_public=1" \
    --data-urlencode "language=" |
    grep -q '<h1>Success!</h1>' || fail "install.php did not report success"

step "the new site answers"
home=$(curl -sf "http://localhost:$port/") || fail "the front page fails"
grep -q '<title>Quick Start Site</title>' <<<"$home" || fail "no title on the front page"
grep -q 'Hello world!' <<<"$home" || fail "no first post on the front page"
curl -sf "http://localhost:$port/feed/" | grep -q '<title>Quick Start Site</title>' || fail "no feed"
curl -sf "http://localhost:$port/wp-json/" | grep -q '"name":"Quick Start Site"' || fail "no REST index"

step "signing in"
jar="$work/cookies.txt"
curl -sf -c "$jar" -b "wordpress_test_cookie=WP%20Cookie%20check" -o /dev/null "http://localhost:$port/wp-login.php" \
    --data-urlencode "log=admin" --data-urlencode "pwd=Quick-start-1234" --data-urlencode "testcookie=1" \
    --data-urlencode "redirect_to=http://localhost:$port/wp-admin/" || fail "wp-login.php fails"
dashboard=$(curl -s -b "$jar" -w '\n%{http_code} %{redirect_url}' "http://localhost:$port/wp-admin/")
grep -q 'id="wpadminbar"' <<<"$dashboard" || fail "the dashboard does not open: $(tail -1 <<<"$dashboard")"

step "existing site: the dump goes into a fresh database"
compose exec -T db sh -c 'mariadb-dump -uwordpress -p"$MARIADB_PASSWORD" wordpress' >"$work/dump.sql"
grep -q 'Quick Start Site' "$work/dump.sql" || fail "the dump has no site"
compose down -v
compose up -d --wait db
compose exec -T db sh -c 'mariadb -uwordpress -p"$MARIADB_PASSWORD" wordpress' <"$work/dump.sql"
compose up -d
wait_for_site
curl -sf "http://localhost:$port/" | grep -q '<title>Quick Start Site</title>' || fail "the imported site does not answer"

step "the same site at another address (WP_HOME)"
echo "WP_HOME=http://127.0.0.1:$port" >>"$work/.env"
compose up -d
wait_for_site
home=$(curl -sf "http://127.0.0.1:$port/") || fail "the front page fails at the other address"
grep -q "href=\"http://127.0.0.1:$port/feed/\"" <<<"$home" || fail "links do not use WP_HOME"
if grep -q "http://localhost:$port/feed/" <<<"$home"; then fail "links still use the stored address"; fi

echo "quick start: all steps passed"
