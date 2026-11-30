# Compatibility report: twentytwentyfive

As of: 2026-11-30 12:42 UTC · Reference: WordPress 7.1.5 · Theme: `twentytwentyfive`

**833 URLs compared: 571 identical, 13 with known differences, 249 with unexpected differences.**

| Kind | URLs | identical | known | unexpected | Median RustPress | Median WordPress |
|---|---:|---:|---:|---:|---:|---:|
| HTML pages | 464 | 239 | 1 | 224 | 11 ms | 209 ms |
| Feeds | 114 | 104 | 2 | 8 | 5 ms | 173 ms |
| Sitemaps | 10 | 9 | 1 | 0 | 1 ms | 93 ms |
| REST-API | 225 | 215 | 2 | 8 | 4 ms | 81 ms |
| Files | 11 | 0 | 2 | 9 | 2 ms | 2 ms |
| Other | 9 | 4 | 5 | 0 | 4 ms | 208 ms |

## Unexpected differences

### `/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
133670 instead of 133863 bytes, first difference at 58481:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?s=` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
127687 instead of 127880 bytes, first difference at 59447:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?s=test` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
144882 instead of 145075 bytes, first difference at 58405:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/page/2/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
116847 instead of 116985 bytes, first difference at 98590:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/page/9999/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/gibt-es-nicht/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/buecher/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/buecher/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/buecher/buch-1/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/kalender/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/termine/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/termine/gibt-es-nicht/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/genre/roman/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/genre/roman/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/genre/gibt-es-nicht/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/secret/geheimnis/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?secret=geheimnis` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
134145 instead of 134338 bytes, first difference at 58888:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?post_type=secret` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
134145 instead of 134338 bytes, first difference at 58888:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?genre=krimi` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
134030 instead of 134223 bytes, first difference at 58793:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?p=274` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?p=279` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/test-logo/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/film/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?pagename=film` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?attachment=film` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/hello-world/gebaude-ausen/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/video-und-co/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/akkordeon/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/reiter/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/news/embed/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?s=a%20b` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?s=test&paged=2` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
128069 instead of 128207 bytes, first difference at 99755:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/search/test/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
144773 instead of 144966 bytes, first difference at 58276:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/search/test/page/2/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
128099 instead of 128237 bytes, first difference at 99755:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/search/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/feed/rdf/` (Feeds)

- **bytes**

```text
123644 instead of 123837 bytes, first difference at 53608:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/atom/` (HTML pages)

- **bytes**

```text
128671 instead of 128864 bytes, first difference at 54985:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/rdf/` (HTML pages)

- **bytes**

```text
123607 instead of 123800 bytes, first difference at 53571:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/?feed=atom` (Feeds)

- **bytes**

```text
128913 instead of 129106 bytes, first difference at 55227:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/?feed=rdf` (Feeds)

- **bytes**

```text
123832 instead of 124025 bytes, first difference at 53796:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/page/0/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
133723 instead of 133916 bytes, first difference at 58534:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/page/-1/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/page/abc/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?paged=0` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
133750 instead of 133943 bytes, first difference at 58561:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?paged=2` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
116847 instead of 116985 bytes, first difference at 98590:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?paged=abc` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
133764 instead of 133957 bytes, first difference at 58575:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?m=202610` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?m=20261024` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?cat=1,2` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
124101 instead of 124294 bytes, first difference at 56941:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?cat=-1` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
137146 instead of 137339 bytes, first difference at 57693:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?tag=alpha` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?tag=alpha,beta` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?tag=alpha+beta` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?author=999` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?author_name=admin` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
132314 instead of 132507 bytes, first difference at 57073:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/?w=10` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?year=2026&monthnum=10` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?year=2026&monthnum=10&day=24` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?attachment_id=30` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/?p=30` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/alpha,beta/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/alpha+beta/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/author/admin/feed/` (Feeds)

- **bytes**

```text
126350 instead of 126543 bytes, first difference at 54196:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/author/admin/feed/atom/` (Feeds)

- **bytes**

```text
128899 instead of 129092 bytes, first difference at 55213:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/hello%2Dworld/` (HTML pages)

- **status**: RustPress 404 instead of 301
- **header:location**: RustPress (missing) instead of `/2026/11/30/hello-world/`
- **header:link**: RustPress `</wp-json/>; rel="https://api.w.org/"` instead of (missing)

### `/readme.html` (HTML pages)

- **header:content-type**: RustPress `text/html` instead of `text/html; charset=UTF-8`
- **header:etag**: RustPress `"1cef-655f417169100"` instead of (missing)
- **header:last-modified**: RustPress `Mon, 06 Jul 2026 16:51:48 GMT` instead of (missing)

### `/license.txt` (HTML pages)

- **header:content-type**: RustPress `text/plain` instead of `text/plain; charset=UTF-8`
- **header:etag**: RustPress `"4dbf-6474860f2b480"` instead of (missing)
- **header:last-modified**: RustPress `Thu, 01 Jan 2026 00:07:30 GMT` instead of (missing)

### `/wp-json/wp/v2/posts?per_page=2&page=3` (REST-API)

- **bytes**

```text
58574 instead of 58779 bytes, first difference at 8056:
RustPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-26\"><a href=\"http:\/\/localhost:3100\/category\/foo-a\/\">Foo A<\/a>\n<\/li>\n\t<li class=\"cat-it…
WordPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-67\"><a href=\"http:\/\/localhost:3100\/category\/foo-parent\/foo-a-foo-parent\/\">Foo A<\/a>\n<\/li…
```


### `/wp-json/wp/v2/posts?orderby=title&order=asc` (REST-API)

- **bytes**

```text
128565 instead of 128710 bytes, first difference at 56055:
RustPress: …items)\">link<\/a>\n<a href=\"http:\/\/localhost:3100\/tag\/markup-2\/\" class=\"tag-cloud-link tag-link-119 tag-link-position-22\" style=\"font-size: 16.555555…
WordPress: …items)\">link<\/a>\n<a href=\"http:\/\/localhost:3100\/tag\/love\/\" class=\"tag-cloud-link tag-link-118 tag-link-position-22\" style=\"font-size: 8pt;\" aria-l…
```


### `/wp-json/wp/v2/posts?_envelope` (REST-API)

- **bytes**

```text
145603 instead of 145808 bytes, first difference at 60829:
RustPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-26\"><a href=\"http:\/\/localhost:3100\/category\/foo-a\/\">Foo A<\/a>\n<\/li>\n\t<li class=\"cat-it…
WordPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-67\"><a href=\"http:\/\/localhost:3100\/category\/foo-parent\/foo-a-foo-parent\/\">Foo A<\/a>\n<\/li…
```


### `/wp-json/wp/v2/posts?_jsonp=cb` (REST-API)

- **bytes**

```text
145439 instead of 145644 bytes, first difference at 60830:
RustPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-26\"><a href=\"http:\/\/localhost:3100\/category\/foo-a\/\">Foo A<\/a>\n<\/li>\n\t<li class=\"cat-it…
WordPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-67\"><a href=\"http:\/\/localhost:3100\/category\/foo-parent\/foo-a-foo-parent\/\">Foo A<\/a>\n<\/li…
```


### `/feed/` (Feeds)

- **bytes**

```text
126164 instead of 126357 bytes, first difference at 54010:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/feed/atom/` (Feeds)

- **bytes**

```text
128713 instead of 128906 bytes, first difference at 55027:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/?feed=rss2` (Feeds)

- **bytes**

```text
126406 instead of 126599 bytes, first difference at 54252:
RustPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a>⏎</li>⏎	<li class="cat-item cat-item-67…
WordPress: …y/fatuity/">fatuity</a>⏎</li>⏎	<li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a>⏎</li>⏎	<li class…
```


### `/wp-json/wp/v2/posts` (REST-API)

- **bytes**

```text
145157 instead of 145362 bytes, first difference at 60549:
RustPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-26\"><a href=\"http:\/\/localhost:3100\/category\/foo-a\/\">Foo A<\/a>\n<\/li>\n\t<li class=\"cat-it…
WordPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-67\"><a href=\"http:\/\/localhost:3100\/category\/foo-parent\/foo-a-foo-parent\/\">Foo A<\/a>\n<\/li…
```


### `/2026/11/30/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2026/11/30/hello-world/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2023/01/13/text-category-blocks/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2023/01/13/media-category-blocks/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2023/01/13/design-category-blocks/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2023/01/13/widgets-block-category/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
63666 instead of 63859 bytes, first difference at 12370:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/2023/01/13/theme-block-category/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2023/01/16/wp-6-1-spacing-presets/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2023/01/16/wp-6-1-font-size-scale/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2012/01/03/template-comments/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/01/block-category-common/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/01/blocks-formatting/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/01/blocks-layout-elements/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/01/blocks-embeds/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/01/blocks-widgets/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
47939 instead of 48077 bytes, first difference at 31503:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/2018/11/02/column-blocks/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/03/block-cover/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/03/block-button/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/01/block-quotes/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/03/block-gallery/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/2018/11/03/block-image/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/6-1/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
117648 instead of 117841 bytes, first difference at 55807:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/category/6-1/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/aciform/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/antiquarianism/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/arrangement/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/asmodeus/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/block/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
135283 instead of 135476 bytes, first difference at 56027:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/category/block/page/2/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
109137 instead of 109275 bytes, first difference at 94502:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/category/broder/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/buying/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/cat-a/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/cat-b/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/cat-c/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/championship/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/chastening/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/clerkship/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/disinclination/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/disinfection/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/dispatch/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/echappee/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/edge-case-2/` (HTML pages)

- **body**

```text
18406 instead of 18406 bytes, first difference at 9012:
RustPress: …enphagy category-equipollent category-fatuity category-foo-a category-foo-a-foo-parent category-foo-parent category-gaberlunzie category-grandchild-category cat…
WordPress: …enphagy category-equipollent category-fatuity category-foo-a-foo-parent category-foo-a category-foo-parent category-gaberlunzie category-grandchild-category cat…
```


### `/category/edge-case-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/enphagy/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/equipollent/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/fatuity/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/foo-a/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/foo-parent/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/gaberlunzie/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/illtempered/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/insubordination/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/lender/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/markup/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/media-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/monosyllable/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/packthread/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/palter/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/papilionaceous/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent-category/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/personable/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/post-formats/page/2/` (HTML pages)

- **body**

```text
19788 instead of 19788 bytes, first difference at 13597:
RustPress: …enphagy category-equipollent category-fatuity category-foo-a category-foo-a-foo-parent category-foo-parent category-gaberlunzie category-grandchild-category cat…
WordPress: …enphagy category-equipollent category-fatuity category-foo-a-foo-parent category-foo-a category-foo-parent category-gaberlunzie category-grandchild-category cat…
```


### `/category/propylaeum/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/pustule/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/quartern/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/scholarship/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/selfconvicted/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/showshoe/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/sloyd/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/aciform/sub/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/sublunary/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/tamtam/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/template-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/unpublished/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/weakhearted/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/ween/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/wellhead/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/wellintentioned/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/whetstone/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/years/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent/child-1/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent/child-1/child-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent-category/child-category-01/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent-category/child-category-02/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent-category/child-category-03/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent-category/child-category-04/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent-category/child-category-05/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/foo-parent/foo-a-foo-parent/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/category/parent-category/child-category-03/grandchild-category/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/8bit/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/alignment-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/articles/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/aside/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/audio/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/captions-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/categories/` (HTML pages)

- **body**

```text
12617 instead of 12617 bytes, first difference at 5557:
RustPress: …enphagy category-equipollent category-fatuity category-foo-a category-foo-a-foo-parent category-foo-parent category-gaberlunzie category-grandchild-category cat…
WordPress: …enphagy category-equipollent category-fatuity category-foo-a-foo-parent category-foo-a category-foo-parent category-gaberlunzie category-grandchild-category cat…
```


### `/tag/categories/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/chat/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/codex/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/comments-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/css/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/dowork/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/edge-case/` (HTML pages)

- **body**

```text
21294 instead of 21294 bytes, first difference at 11900:
RustPress: …enphagy category-equipollent category-fatuity category-foo-a category-foo-a-foo-parent category-foo-parent category-gaberlunzie category-grandchild-category cat…
WordPress: …enphagy category-equipollent category-fatuity category-foo-a-foo-parent category-foo-a category-foo-parent category-gaberlunzie category-grandchild-category cat…
```


### `/tag/edge-case/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/embeds-2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/embeds-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/excerpt-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/fail/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/featured-image/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/formatting-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/ftw/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/fun/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/gallery/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/gallery/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/html/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/image/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/jetpack-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/layout/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/link/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/lists-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/love/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/markup-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/media/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/mothership/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/mustread/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/nailedit/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/pagination/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/password-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/pictures/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/pingbacks-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/post/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/quote/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/read-more/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/readability/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/shortcode/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/standard-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/status/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/sticky-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/success/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/swagger/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/tags/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
56705 instead of 56898 bytes, first difference at 12133:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/tag/tags/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/tiled/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/title/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/trackbacks-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/twitter-2/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/unseen/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/video/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/video/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/videopress/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/wordpress/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/wordpress-tv/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/sample/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
55114 instead of 55307 bytes, first difference at 12050:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/tag/sample/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/test-tag/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
55116 instead of 55309 bytes, first difference at 12052:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/tag/test-tag/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/content/` (HTML pages)

- **head-ids**: missing: ["wp-block-image-css", "wp-block-rss-inline-css"], extra: ["wp-block-image-inline-css"]
- **body**

```text
120967 instead of 121105 bytes, first difference at 106957:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <link id=wp-block-image-css>
- **head**: missing: <style id=wp-block-rss-inline-css>
- **head**: extra: <style id=wp-block-image-inline-css>

### `/tag/content/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/columns/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/tag/columns/page/2/` (HTML pages)

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />

### `/author/admin/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
131963 instead of 132156 bytes, first difference at 56742:
RustPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-26"><a href="http://localhost:3100/category/foo-a/">Foo A</a></li><li class="cat-item cat-item-67"><…
WordPress: …gory/fatuity/">fatuity</a></li><li class="cat-item cat-item-67"><a href="http://localhost:3100/category/foo-parent/foo-a-foo-parent/">Foo A</a></li><li class="c…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/author/admin/page/2/` (HTML pages)

- **head-ids**: missing: ["wp-block-rss-inline-css"], extra: []
- **body**

```text
116931 instead of 117069 bytes, first difference at 98596:
RustPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/markup-2/" class="tag-cloud-link tag-link-119 tag-link-position-22" style="font-size: 16.55555555555…
WordPress: …"link (2 items)">link</a><a href="http://localhost:3100/tag/love/" class="tag-cloud-link tag-link-118 tag-link-position-22" style="font-size: 8pt;" aria-label="…
```

- **head**: missing: <link rel='dns-prefetch' href='//localhost' />
- **head**: missing: <style id=wp-block-rss-inline-css>

### `/wp-json/wp/v2/posts/34` (REST-API)

- **bytes**

```text
51352 instead of 51557 bytes, first difference at 8055:
RustPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-26\"><a href=\"http:\/\/localhost:3100\/category\/foo-a\/\">Foo A<\/a>\n<\/li>\n\t<li class=\"cat-it…
WordPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-67\"><a href=\"http:\/\/localhost:3100\/category\/foo-parent\/foo-a-foo-parent\/\">Foo A<\/a>\n<\/li…
```


### `/wp-json/wp/v2/posts/1782` (REST-API)

- **bytes**

```text
35351 instead of 35496 bytes, first difference at 29102:
RustPress: …items)\">link<\/a>\n<a href=\"http:\/\/localhost:3100\/tag\/markup-2\/\" class=\"tag-cloud-link tag-link-119 tag-link-position-22\" style=\"font-size: 16.555555…
WordPress: …items)\">link<\/a>\n<a href=\"http:\/\/localhost:3100\/tag\/love\/\" class=\"tag-cloud-link tag-link-118 tag-link-position-22\" style=\"font-size: 8pt;\" aria-l…
```


### `/wp-json/wp/v2/posts?_embed&per_page=10` (REST-API)

- **bytes**

```text
168473 instead of 168678 bytes, first difference at 70293:
RustPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-26\"><a href=\"http:\/\/localhost:3100\/category\/foo-a\/\">Foo A<\/a>\n<\/li>\n\t<li class=\"cat-it…
WordPress: …y\/\">fatuity<\/a>\n<\/li>\n\t<li class=\"cat-item cat-item-67\"><a href=\"http:\/\/localhost:3100\/category\/foo-parent\/foo-a-foo-parent\/\">Foo A<\/a>\n<\/li…
```


### `/wp-includes/js/dist/script-modules/interactivity/index.min.js?ver=6a43cba92ed701f32cd9` (Files)

- **header:content-type**: RustPress `text/javascript` instead of `application/javascript`
- **header:etag**: RustPress `"a760-65ee7e2b17180"` instead of (missing)
- **header:last-modified**: RustPress `Wed, 28 Oct 2026 15:04:54 GMT` instead of (missing)

### `/wp-includes/js/dist/script-modules/block-library/navigation/view.min.js?ver=1bf28ded04f9f188bdcb` (Files)

- **header:content-type**: RustPress `text/javascript` instead of `application/javascript`
- **header:etag**: RustPress `"bd9-657bf24152700"` instead of (missing)
- **header:last-modified**: RustPress `Wed, 29 Jul 2026 12:31:56 GMT` instead of (missing)

### `/wp-includes/js/comment-reply.min.js?ver=7.1.5` (Files)

- **header:content-type**: RustPress `text/javascript` instead of `application/javascript`
- **header:etag**: RustPress `"b86-65464b1294a80"` instead of (missing)
- **header:last-modified**: RustPress `Tue, 16 Jun 2026 20:21:46 GMT` instead of (missing)

### `/wp-includes/blocks/navigation/style.min.css?ver=7.1.5` (Files)

- **header:content-type**: RustPress `text/css` instead of `text/css; charset=UTF-8`
- **header:etag**: RustPress `"5128-6556ea697e580"` instead of (missing)
- **header:last-modified**: RustPress `Tue, 30 Jun 2026 01:39:50 GMT` instead of (missing)

### `/wp-includes/blocks/social-links/style.min.css?ver=7.1.5` (Files)

- **header:content-type**: RustPress `text/css` instead of `text/css; charset=UTF-8`
- **header:etag**: RustPress `"2df2-647b5f0457380"` instead of (missing)
- **header:last-modified**: RustPress `Tue, 06 Jan 2026 10:50:06 GMT` instead of (missing)

### `/wp-includes/blocks/image/style.min.css?ver=7.1.5` (Files)

- **header:content-type**: RustPress `text/css` instead of `text/css; charset=UTF-8`
- **header:etag**: RustPress `"226b-6556ea697e580"` instead of (missing)
- **header:last-modified**: RustPress `Tue, 30 Jun 2026 01:39:50 GMT` instead of (missing)

### `/wp-includes/blocks/gallery/style.min.css?ver=7.1.5` (Files)

- **header:content-type**: RustPress `text/css` instead of `text/css; charset=UTF-8`
- **header:etag**: RustPress `"3f98-6556ea697e580"` instead of (missing)
- **header:last-modified**: RustPress `Tue, 30 Jun 2026 01:39:50 GMT` instead of (missing)

### `/wp-includes/blocks/cover/style.min.css?ver=7.1.5` (Files)

- **header:content-type**: RustPress `text/css` instead of `text/css; charset=UTF-8`
- **header:etag**: RustPress `"4f5c-6556ea697e580"` instead of (missing)
- **header:last-modified**: RustPress `Tue, 30 Jun 2026 01:39:50 GMT` instead of (missing)

### `/wp-includes/css/dist/block-library/common.min.css?ver=7.1.5` (Files)

- **header:content-type**: RustPress `text/css` instead of `text/css; charset=UTF-8`
- **header:etag**: RustPress `"106b-6556ea697e580"` instead of (missing)
- **header:last-modified**: RustPress `Tue, 30 Jun 2026 01:39:50 GMT` instead of (missing)

## Known differences

- **Behaviour of the reference's Apache and PHP (empty index.php, 403 for directories and dotfiles, an executed wp-config.php); RustPress only serves assets.**: `/wp-content/` (bytes), `/wp-includes/` (bytes), `/.htaccess` (head), `/wp-config.php` (status), `/wp-config.php` (header:cache-control), `/wp-config.php` (header:expires), `/wp-config.php` (header:link)
- **Pages with the same menu_order have no defined order in MariaDB.**: `/wp-json/wp/v2/pages?parent=0&orderby=menu_order` (bytes)
- **RustPress deliberately sends Cache-Control: public, max-age=86400 for static files; the reference's Apache sends none.**: `/wp-includes/js/dist/script-modules/interactivity/index.min.js?ver=6a43cba92ed701f32cd9` (header:cache-control), `/wp-includes/js/dist/script-modules/block-library/navigation/view.min.js?ver=1bf28ded04f9f188bdcb` (header:cache-control), `/wp-includes/js/comment-reply.min.js?ver=7.1.5` (header:cache-control), `/wp-includes/blocks/navigation/style.min.css?ver=7.1.5` (header:cache-control), `/wp-includes/blocks/social-links/style.min.css?ver=7.1.5` (header:cache-control), `/wp-includes/blocks/image/style.min.css?ver=7.1.5` (header:cache-control), `/wp-includes/blocks/gallery/style.min.css?ver=7.1.5` (header:cache-control), `/wp-includes/blocks/cover/style.min.css?ver=7.1.5` (header:cache-control), `/wp-includes/css/dist/block-library/common.min.css?ver=7.1.5` (header:cache-control)
- **The 404 page of a missing sitemap differs from WordPress only in whitespace in the head.**: `/wp-sitemap-posts-post-9999.xml` (bytes)
- **The compat run uses RustPress without allow_writes, so sign-in and wp-admin stay closed; XML-RPC and wp-cron.php do not exist. Sign-in and wp-admin are compared with their own scripts in dev/ (login-compare.sh, admin-compare.sh and others).**: `/wp-login.php` (status), `/wp-login.php` (header:link), `/wp-admin/` (status), `/wp-admin/` (header:cache-control), `/wp-admin/` (header:expires), `/xmlrpc.php` (status), `/xmlrpc.php` (header:content-type), `/xmlrpc.php` (header:cache-control), `/xmlrpc.php` (header:expires), `/xmlrpc.php` (header:link), `/xmlrpc.php` (header:allow), `/wp-cron.php` (status) … and 2 more
- **The reference's Apache sends no Cache-Control header for static files; RustPress deliberately sends public, max-age=86400.**: `/readme.html` (header:cache-control), `/license.txt` (header:cache-control)
- **The route index at /wp-json/ lists only the routes RustPress serves itself (a subset).**: `/wp-json/` (bytes)
- **The search results sort by title match and date only, and dev/seed_patterns.sh creates many pattern pages in the same second; their order is not defined in MariaDB and depends on the query plan.**: `/?s=test&feed=rss2` (bytes), `/search/test/feed/rss2/` (bytes)

Listed, but not seen in this run:

- `^/category/uncategorized/page/2/$` (body): Posts with exactly the same date (here gleich-a/gleich-b) have no defined order in MariaDB; it depends on the query plan and can differ between WordPress and RustPress.
- `^/(comments/feed/(atom/)?|[?]feed=comments-(rss2|atom))$` (bytes): The comment feeds sort by comment_date_gmt only (WP_Query's comment_feed_orderby), and the seed stores two comments in the same second; their order is not defined in MariaDB and depends on the query plan.
- `^/[?]rest_route=/$` (bytes): The route index lists only the routes RustPress serves itself (a subset).
- `^/(robots[.]txt|favicon[.]ico)$` (*): Without permalink rules WordPress does not know these files and redirects /robots.txt to /robots.txt/ (a quirk of plain permalinks); RustPress answers 404.
- `^/wp-content/uploads/` (*): The reference copy of the real site does not have its uploaded files (they stay with the site owner); without the file the two sides answer differently.
