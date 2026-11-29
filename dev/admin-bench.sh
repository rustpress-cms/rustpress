#!/usr/bin/env bash
# Times the administration and the block editor's REST requests of one site: signs in, then takes the median of five
# requests per address (after one to warm up). Run it once against the reference and once against RustPress on the
# same database, one after the other, and compare the columns.
#
#   dev/admin-bench.sh http://localhost:8080 admin admin      # the reference of dev/up.sh and dev/seed.sh
#   dev/admin-bench.sh http://127.0.0.1:3001 admin admin      # RustPress with allow_writes on the same database
#
# The REST addresses use `?rest_route=`, which works without rewrite rules on both sides. Opening the edit screen
# of post 1 takes its edit lock, as in a browser.
set -euo pipefail
base=${1:?base URL}
user=${2:-admin}
pass=${3:-admin}
jar=$(mktemp)
trap 'rm -f "$jar"' EXIT

curl -s -o /dev/null -c "$jar" -b "wordpress_test_cookie=WP%20Cookie%20check" "$base/wp-login.php" \
    --data-urlencode "log=$user" --data-urlencode "pwd=$pass" --data-urlencode "testcookie=1" \
    --data-urlencode "redirect_to=$base/wp-admin/"
nonce=$(curl -s -b "$jar" "$base/wp-admin/admin-ajax.php?action=rest-nonce")
[ -n "$nonce" ] && [ "$nonce" != 0 ] || { echo "signing in as $user failed" >&2; exit 1; }

paths=(
    /wp-admin/
    "/wp-admin/post.php?post=1&action=edit"
    /wp-admin/site-editor.php
    /wp-admin/edit.php
    "/wp-admin/edit.php?post_type=page"
    /wp-admin/upload.php
    /wp-admin/edit-comments.php
    /wp-admin/users.php
    /wp-admin/options-general.php
    "/?rest_route=/wp/v2/types&context=view"
    "/?rest_route=/wp/v2/settings"
    "/?rest_route=/wp/v2/posts/1&context=edit"
    "/?rest_route=/wp/v2/users/me&context=edit"
    "/?rest_route=/wp/v2/block-patterns/patterns"
    "/?rest_route=/wp/v2/block-patterns/categories"
    "/?rest_route=/wp/v2/templates&context=edit&post_type=post"
    "/?rest_route=/wp/v2/block-renderer/core/archives&context=edit"
)
get() { curl -s -o /dev/null -b "$jar" -H "X-WP-Nonce: $nonce" -w "$1" "$base$2"; }
printf "%-62s %6s %8s\n" "$base" status median
for path in "${paths[@]}"; do
    get "" "$path"
    median=$(for _ in 1 2 3 4 5; do get "%{time_total}\n" "$path"; done | sort -n | sed -n 3p)
    printf "%-62s %6s %5.0f ms\n" "$path" "$(get "%{http_code}" "$path")" "$(awk "BEGIN { print $median * 1000 }")"
done
