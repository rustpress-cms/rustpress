#!/usr/bin/env python3
"""Makes the golden files of `wp_kses_post()` and `wp_kses()`: inputs and what the reference WordPress answers, for
crates/rustpress-core/tests/kses_golden.rs (the post cases, with 1500 random ones), the block content of the pattern
directory (crates/rustpress-rest/src/kses_block_golden.json) and plugin descriptions
(crates/rustpress-core/src/plugin_kses_golden.json).

    python dev/kses-post-golden.py

Needs the reference container (see dev/kses-golden.py)."""
import importlib.util
import json
import os
import random

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('kg', os.path.join(HERE, 'kses-golden.py'))
kg = importlib.util.module_from_spec(spec)
spec.loader.exec_module(kg)

CASES = kg.CASES + [
    '<p class="x" id="i" style="color:red;behavior:url(x.htc)">p</p>',
    '<p style="background-image:url(javascript:alert(1))">p</p>',
    '<p style="background-image:url(\'https://example.org/a.png\');margin:0">p</p>',
    '<p style="width:calc(100% - 10px);color:expression(alert(1))">p</p>',
    '<p style="--my-var:var(--x);background:linear-gradient(red,blue)">p</p>',
    '<p style="color:red /* x */">p</p>',
    '<img src="https://example.org/a.png" alt="a" loading="lazy" width="10" height="10" onerror="alert(1)">',
    '<img/src=x/onerror=alert(1)>',
    '<img src=x onerror\n=alert(1)>',
    '<img src=x onerror =alert(1)>',
    '<a href=" javascript:alert(1)">x</a>',
    '<a href="&#106;avascript:alert(1)">x</a>',
    '<a href="java&#9;script:alert(1)">x</a>',
    '<a href="https://example.org/" download>d</a>',
    '<a href="https://example.org/" download="file.txt">d</a>',
    '<a href="https://example.org/" target="_blank" rel="noopener" data-id="5" data-x.y="1" DATA-Z="2" aria-label="l" role="button" tabindex="0">a</a>',
    '<svg onload="alert(1)"><circle r="1"/></svg>',
    '<math><mi>x</mi><annotation encoding="x">y</annotation></math>',
    '<details open ontoggle="alert(1)"><summary>s</summary>d</details>',
    '<form action="https://evil.example/"><input name="a"><button formaction="javascript:alert(1)">b</button></form>',
    '<object data="https://example.org/f.pdf" type="application/pdf"></object>',
    '<object data="https://example.org/f.swf" type="application/x-shockwave-flash"></object>',
    '<video src="https://example.org/v.mp4" controls autoplay muted playsinline poster="https://example.org/p.png"></video>',
    '<audio src="https://example.org/a.mp3" controls loop></audio>',
    '<iframe src="https://example.org/"></iframe>',
    '<table><thead><tr><th scope="col">h</th></tr></thead><tbody><tr><td colspan="2">d</td></tr></tbody></table>',
    '<figure class="wp-block-image"><img src="https://example.org/a.png"><figcaption>c</figcaption></figure>',
    '<h2 class="wp-block-heading" id="x">h</h2><ul class="wp-block-list"><li>a</li></ul>',
    '<div class="wp-block-group" style="padding:10px"><p>x</p></div>',
    '<span style="font-size:12px;text-decoration:underline">s</span>',
    '<time datetime="2020-01-01">t</time> <mark>m</mark> <kbd>k</kbd> <sub>1</sub><sup>2</sup>',
    '<textarea name="t">x</textarea><label for="i">l</label><meter value="1">m</meter><progress value="1">p</progress>',
    '<area shape="rect" coords="0,0,1,1" href="https://example.org/" alt="a"><map name="m"></map>',
    '<p hidden dir="rtl" lang="de" xml:lang="de" title="t">p</p>',
    '<ins datetime="2020-01-01" cite="https://example.org/">i</ins> <del datetime="2020-01-01">d</del>',
    '<font color="red" face="x" size="1">f</font> <big>b</big> <tt>t</tt>',
    '<search><input></search> <dialog open>d</dialog> <menu><li>x</li></menu>',
    '<a href="https://example.org/" style="color:red" onclick="x" onmouseover=y class="c">a</a>',
    '<!-- wp:paragraph --><p class="wp-block-paragraph">x</p><!-- /wp:paragraph -->',
    'İİ<b>Turkish</b>',
]


# Block content as the pattern directory gets it (crates/rustpress-rest/src/directory.rs).
BLOCK_CASES = [
    "<!-- wp:image {\"id\":5,\"sizeSlug\":\"large\"} -->\n<figure class=\"wp-block-image size-large\"><img src=\"https://s.w.org/a.jpg\" alt=\"\"  /></figure>\n<!-- /wp:image -->",
    "<!-- wp:paragraph {\"placeholder\":\"<b>x</b><script>y</script>\"} -->\n<p onclick=\"z\">Hi &amp; <script>alert(1)</script> there <br  /></p>\n<!-- /wp:paragraph -->",
    "<!-- wp:spacer {\"height\":\"50px\"}  /-->\n<!-- wp:separator --->\n<hr class=\"wp-block-separator\"/>\n<!-- /wp:separator -->",
    "<!-- wp:template-part {\"slug\":\"header\",\"tagName\":\"script\"} /--><!-- wp:template-part {\"slug\":\"f\",\"tagName\":\"footer\"} /-->",
    "<!-- wp:group {\"style\":{\"spacing\":{\"padding\":\"var:preset|spacing|50\"}},\"<i>k</i>\":\"v\",\"z\":1} -->\n<div class=\"wp-block-group\" style=\"padding: 1px\"><!-- wp:heading -->\n<h2 class=\"wp-block-heading\">A &nbsp; B &#8217; &foo;</h2>\n<!-- /wp:heading --></div>\n<!-- /wp:group -->",
    "<p>a < b and c > d</p><iframe src=\"x\"></iframe><input type=\"text\"  />",
    '<!-- wp:group {"tagName":"main","style":{"spacing":{"padding":"1rem"}}} -->\n<main class="wp-block-group" style="padding:1rem"><!-- wp:heading -->\n<h2 class="wp-block-heading">T</h2>\n<!-- /wp:heading --></main>\n<!-- /wp:group -->',
    '<!-- wp:template-part {"slug":"header","tagName":"script"} /-->\n<!-- wp:template-part {"slug":"footer","tagName":"footer"} /-->',
    '<!-- wp:post-terms {"term":"category","style":{"typography":{"textTransform":"uppercase"}}} /-->',
    '<!-- wp:cover {"url":"https://s.w.org/c.jpg","dimRatio":50,"overlayColor":"black","isUserOverlayColor":true,"minHeight":400,"customGradient":"linear-gradient(135deg,rgb(0,0,0) 0%,rgb(255,255,255) 100%)","layout":{"type":"constrained"}} -->\n<div class="wp-block-cover" style="min-height:400px"><span aria-hidden="true" class="wp-block-cover__background has-black-background-color has-background-dim"></span><img class="wp-block-cover__image-background" alt="" src="https://s.w.org/c.jpg" data-object-fit="cover"/><div class="wp-block-cover__inner-container"><!-- wp:paragraph {"align":"center"} -->\n<p class="has-text-align-center">--&gt; x</p>\n<!-- /wp:paragraph --></div></div>\n<!-- /wp:cover -->',
    '<!-- wp:buttons -->\n<div class="wp-block-buttons"><!-- wp:button {"className":"is-style-outline"} -->\n<div class="wp-block-button is-style-outline"><a class="wp-block-button__link wp-element-button" href="https://wordpress.org/">Go</a></div>\n<!-- /wp:button --></div>\n<!-- /wp:buttons -->',
    '<!-- wp:html -->\n<svg viewBox="0 0 10 10"><path d="M0 0h10v10z"/></svg><script>x()</script>\n<!-- /wp:html -->',
    '<!-- wp:list -->\n<ul class="wp-block-list"><!-- wp:list-item -->\n<li>a</li>\n<!-- /wp:list-item --></ul>\n<!-- /wp:list --><!-- wp:separator /--><!--  wp:spacer   {"height":"20px"}   /-->',
]

# The tags of plugin descriptions (`_get_plugin_data_markup_translate()`), crates/rustpress-core/src/plugins.rs.
PLUGIN_CASES = [
    'Used by millions, <strong>Akismet</strong> is quite possibly the best way in the world to <a href="https://x.test/?a=1&b=2" target="_blank">protect</a> your blog & you.',
    'This is not just a plugin, it symbolizes the hope &amp; enthusiasm of an entire generation summed up in two words sung most famously by Louis Armstrong: <cite>Hello, Dolly</cite>. When activated you will randomly see a lyric from <cite>Hello, Dolly</cite>.',
    'Import <em>posts</em>, pages, <script>x()</script>comments < 5 and <abbr title="Really Simple" onclick="y">RSS</abbr> <a href=javascript:alert(1)>bad</a>',
    '<a href="https://wordpress.org/plugins/" title=\'It&#039;s\'>A &copy; B &nbsp; C &foo; D</a>',
]

# Random markup from pieces that reach every branch of `wp_sanitize_html_kses()`; the seed keeps it the same.
FUZZ_ATOMS = [
    '<', '>', '/', '!', '-', '--', '"', "'", '=', '&', '&amp;', '&#', '&#x', 'x', 'p', 'a', 'b', 'br', 'pre', 'svg',
    'math', 'script', 'style', 'textarea', 'title', 'template', 'col', 'iframe', 'xmp', 'noscript', ' ', '\n', '\r',
    '\t', 'href', 'class', 'style', 'src', 'download', 'data-x', 'javascript:', 'http://x/', '?', 'wp:', '<!--',
    '-->', '--!>', '{', '}', '"a"', ':', '1', ';', 'amp', 'lt', '#x41', '[CDATA[', ']]', '</', '\x00', 'é', '<b>',
    '</b>', '<p>', '<a href="', '<!-- wp:p ', '<!-- /wp:p -->', '/-->', '<svg>', '</svg>', '<mi>', '<template>',
    '<col>', '<table>', '<object ', 'type="application/pdf"', 'color:red', 'behavior:x', '\\"', '<?', '<!DOCTYPE',
    '&middot', '&#0;', '&#128;', '&#00065;', '&#X4a;',
]


def fuzz_cases(count):
    rng = random.Random(72)
    return [''.join(rng.choice(FUZZ_ATOMS) for _ in range(rng.randint(1, 40))) for _ in range(count)]


def main():
    root = os.path.dirname(HERE)
    post = '<?php\n$cases = json_decode(file_get_contents("/tmp/kses-post-cases.json"), true);\n$out = array();\nforeach ($cases as $c) { $out[] = array("in" => $c, "out" => wp_kses_post($c)); }\necho json_encode($out, JSON_UNESCAPED_UNICODE|JSON_UNESCAPED_SLASHES);\n'
    data = json.loads(kg.run_php(post, 'kses-post-cases.json', CASES + fuzz_cases(1500)))
    kg.write_golden(os.path.join(root, 'crates', 'rustpress-core', 'tests', 'data', 'kses_post_cases.json'), data)

    data = json.loads(kg.run_php(post, 'kses-post-cases.json', BLOCK_CASES))
    data = [{'input': c['in'], 'expected': c['out']} for c in data]
    kg.write_golden(os.path.join(root, 'crates', 'rustpress-rest', 'src', 'kses_block_golden.json'), data)

    plugin = '<?php\n$cases = json_decode(file_get_contents("/tmp/kses-plugin-cases.json"), true);\n$tags = array("abbr" => array("title" => true), "acronym" => array("title" => true), "code" => true, "em" => true, "strong" => true, "a" => array("href" => true, "title" => true));\n$out = array();\nforeach ($cases as $c) { $out[] = array("input" => $c, "expected" => wp_kses($c, $tags)); }\necho json_encode($out, JSON_UNESCAPED_UNICODE|JSON_UNESCAPED_SLASHES);\n'
    data = json.loads(kg.run_php(plugin, 'kses-plugin-cases.json', PLUGIN_CASES))
    kg.write_golden(os.path.join(root, 'crates', 'rustpress-core', 'src', 'plugin_kses_golden.json'), data)


if __name__ == '__main__':
    main()
