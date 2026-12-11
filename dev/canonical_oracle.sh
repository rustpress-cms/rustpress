#!/usr/bin/env bash
# Linux twin of dev/canonical_oracle.ps1: regenerates crates/rustpress-core/tests/fixtures/canonical_expected.tsv
# from the reference WordPress (see canonical_oracle.php.tpl). Needs the reference stack (dev/up.sh).
set -euo pipefail
cd "$(dirname "$0")"
fixtures=../crates/rustpress-core/tests/fixtures
tmp=$(mktemp --suffix=.php); trap 'rm -f "$tmp"' EXIT
python3 - "$fixtures/canonical_urls.txt" canonical_oracle.php.tpl "$tmp" <<'PY'
import sys
urls = [u for u in open(sys.argv[1], encoding='utf-8').read().split('\n') if u.strip('\r')]
items = ",\n".join("'" + u.rstrip('\r').replace('\\', '\\\\').replace("'", "\\'") + "'" for u in urls)
tpl = open(sys.argv[2], encoding='utf-8').read()
open(sys.argv[3], 'w', encoding='utf-8', newline='').write(tpl.replace('@@URLS@@', items))
PY
# Sitemaps, robots.txt and the favicon are answered by WordPress before (or instead of) redirect_canonical() in a
# real request, so ask the live site for those.
./php.sh "$tmp" | grep $'\t' | while IFS=$'\t' read -r url target; do
  if [[ $url =~ sitemap|robots|favicon ]]; then
    head=$(curl -s -o /dev/null -D - "http://localhost:8080$url" | tr -d '\r')
    status=$(head -n1 <<<"$head" | awk '{print $2}')
    location=$(grep -i '^Location:' <<<"$head" | head -n1 | sed 's#^[Ll]ocation:[[:space:]]*http://localhost:8080##' || true)
    target=''
    [[ $status == 301 && -n $location ]] && target=$location
  fi
  printf '%s\t%s\n' "$url" "$target"
done > "$fixtures/canonical_expected.tsv"
echo "wrote $(wc -l < "$fixtures/canonical_expected.tsv") rows"
