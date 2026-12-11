#!/usr/bin/env python3
"""Makes the golden file of the comment filters: inputs and what the reference WordPress answers to
`apply_filters( 'pre_comment_content', ... )` (kses for a visitor, `rel="ugc"`), for
crates/rustpress-core/tests/kses_golden.rs.

    python dev/kses-golden.py

Needs the reference container: on Windows in WSL (podman), on Linux `podman` on the PATH (dev/ci/podman stands in
for it on Docker). `run_php()` is shared with dev/kses-post-golden.py."""
import json
import os
import subprocess
import sys

CASES = [
    'plain text',
    'Tom & Jerry',
    'a < b and c > d',
    '<b>bold</b> <i>italic</i> <strong>x</strong> <em>y</em> <u>underline</u>',
    '<a href="http://example.com/">link</a>',
    "<a href='http://example.com/' title='Titel'>link</a>",
    '<a href=http://example.com/>unquoted</a>',
    '<a href="javascript:alert(1)">js</a>',
    '<a href="JaVaScRiPt:alert(1)">js</a>',
    '<a href="java&#x09;script:alert(1)">tab</a>',
    '<a href="&#106;avascript:alert(1)">entity</a>',
    '<a href="jav&#x61;script:alert(1)">hex</a>',
    '<a href=" javascript:alert(1)">space</a>',
    '<a href="data:text/html;base64,PHNjcmlwdD4=">data</a>',
    '<a href="mailto:me@example.com">mail</a>',
    '<a href="tel:+491234">tel</a>',
    '<a href="/relative/path?x=1&y=2">rel</a>',
    '<a href="#anchor">anchor</a>',
    '<a href="http://localhost:8080/page/">internal</a>',
    '<a href="http://example.com/" rel="friend">has rel</a>',
    '<a href="http://example.com/" onclick="alert(1)" class="c" style="color:red">attrs</a>',
    '<a href="http://example.com/" title="a &amp; b &lt; c &quot;q&quot;">entities in title</a>',
    '<a href="http://example.com/?a=1&b=2&amp;c=3">amp</a>',
    '<a href>empty</a>',
    '<a href="">empty value</a>',
    '<a HREF="http://example.com/" TITLE="x">upper</a>',
    '<A href="http://example.com/">Upper tag</A>',
    '<a href="http://example.com/" href="http://evil.example/">duplicate</a>',
    '<a title="no href">t</a>',
    '<abbr title="x">y</abbr> <acronym title="z">w</acronym> <cite>c</cite> <code>code</code> <q cite="http://q.example/">q</q>',
    '<blockquote cite="http://b.example/">quote</blockquote>',
    '<del datetime="2020-01-01">old</del> <s>s</s> <strike>st</strike>',
    '<br> <br/> <br />',
    '<img src="http://example.com/a.png" alt="a">',
    '<script>alert(1)</script>',
    '<script src="http://evil.example/x.js"></script>',
    '<style>body{display:none}</style>',
    '<iframe src="http://example.com/"></iframe>',
    '<div class="x">div</div> <p>para</p> <span>span</span> <span class="wp-note-mention user-5 other">m</span>',
    '<h1>head</h1> <ul><li>item</li></ul>',
    '<!-- a comment --> text',
    '<!-- <script>x</script> -->',
    '<!--a--b-->',
    '</b>stray close',
    '<b>unclosed',
    '<b onmouseover=alert(1)>x',
    '<b/onmouseover=alert(1)>x</b>',
    '<a/href="http://example.com/">slash</a>',
    '<a href="http://example.com/"onclick="x">nospace</a>',
    '<a href="http://example.com/\'>quote</a>',
    '<a href="foo>bar">gt in value</a>',
    '<a href=\'foo\'>sq</a>',
    '< b>space</b>',
    '<b >trailing space</b >',
    '<<b>>double</b>',
    '&nbsp;&copy;&amp;&lt;&gt;&quot;&apos;&hellip;&notanentity;&#65;&#x41;&#0;&#xD800;&#128;',
    '&#38; &#x26; &#060; &#x3c;',
    '&amp;amp; &amp',
    'line1\nline2\r\nline3',
    "null\x00byte and \x01 control",
    '\\"escaped quotes\\" <a href=\\"http://example.com/\\">x</a>',
    'ünïcödé <b>bold</b> 日本語 😀',
    '<a href="http://example.com/日本語?q=é">unicode url</a>',
    '<a href="http://example.com/" title="é &eacute; &#233;">ent</a>',
    '<q cite="javascript:x">q</q>',
    '<blockquote cite="  http://x.example/  ">q</blockquote>',
    '<a href="feed:javascript:alert(1)">feed</a>',
    '<a href="feed:feed:feed:feed:http://x.example/">feeds</a>',
    '<a href="http://example.com" title=\'a"b\'>mixed quotes</a>',
    '<a href="http://example.com" title="a\'b">apos</a>',
    '<a href="http://example.com" data-x="1" aria-label="l">data</a>',
    '<a href=http://example.com/a&b>unquoted amp</a>',
    '<a href="http://example.com/&#x3a;">colon</a>',
    '<a href="&colon;javascript">colon name</a>',
    '<a href="javascript&colon;alert(1)">colon name 2</a>',
    '<a href="javascript&#58;alert(1)">colon dec</a>',
    '<a href="javascript&#x3a;alert(1)">colon hex</a>',
    '<a href="http://example.com" title=>missing value</a>',
    '<a href="http://example.com" =foo>weird</a>',
    '<a "x" href="http://example.com">quoted name</a>',
    '<b title="x">bold with attr</b>',
    '<em class="c" id="i">em</em>',
    'text with <b>nested <i>tags <a href="http://example.com/">here</a></i></b> end',
    '<a href="http://example.com/"><img src="x"></a>',
    '<a href="http://example.com/">a</a><a href="http://example.org/">b</a>',
    '<a   href="http://example.com/"   title="x"  >spaces</a>',
    '<a\nhref="http://example.com/"\ntitle="x">newlines</a>',
    '<a href="http://example.com/\n">newline in value</a>',
    '<a href="HTTP://EXAMPLE.COM/">upper scheme</a>',
    '<a href="ftp://example.com/f">ftp</a>',
    '<a href="irc://example.com/c">irc</a>',
    '<a href="ssh://example.com/">ssh</a>',
    '<a href="//example.com/x">protocol relative</a>',
    '<a href="http://example.com/?x=<script>">lt in value</a>',
    '<a href="http://example.com/" title="<b>x</b>">tags in title</a>',
    # WordPress 7.2 parses with the HTML API: PRE newlines, RCDATA and RAWTEXT, foreign content, block delimiters.
    '<pre>\nfoo</pre>',
    '<pre>\n\nfoo</pre>',
    '<pre>&#10;foo</pre>',
    '<pre><b>x</b>\nfoo</pre>',
    '<listing>\n\nx</listing>',
    '<textarea>\nfoo &amp; <b> bar\r\n</textarea>',
    '<title>a &amp b</title>',
    '<xmp><b>hi</b></xmp>',
    '<iframe src="http://x/">in</iframe>',
    '<style>a</style><script>if (a<b) x()</script>',
    '<svg><circle r="1"/></svg>',
    '<svg><circle r="1"/><p>x</svg>after',
    '<math><mi>x</mi></math>',
    '<svg><![CDATA[a<b]]></svg>',
    '<![CDATA[x]]>',
    '<?php echo 1; ?>',
    '<!DOCTYPE html>x',
    '</ x>',
    '</#x>',
    '<a title="a &amp b &ampx &lt; &#65; &#x41; &#X41; &#x0041; &#0065 &#xffff; &#xd800; &#0; &#;">x</a>',
    'text &amp &ampx &notin &notit; &#128; &#x80; &#xFFFD; &#65533; &#99999999; &#x110000;',
    '<a href="x" title=\'a"b\'>q</a>',
    '<a href=javascript:x title=a&amp;b>q</a>',
    '<img src="a.png" alt="" class="x" id="y" data-foo="1" style="color:red;behavior:x">',
    '<p style="">x</p>',
    '<p style>x</p>',
    '<a download>x</a>',
    '<a download="f.pdf">x</a>',
    '<object data="x.pdf" type="application/pdf"></object>',
    '<object type="application/pdf"><param name="x"></object>',
    '<div data-wp-bind--hidden="x" data-wp-context=\'{"a":1}\'>x</div>',
    '<!-- wp:paragraph --><p>x</p><!-- /wp:paragraph -->',
    '<!-- wp:core/group {"tagName":"main","a":"<b>x</b><script>y</script>"} --><div>x</div><!-- /wp:core/group -->',
    '<!-- wp:template-part {"slug":"header","tagName":"script"} /-->',
    '<!-- wp:template-part {"slug":"header","tagName":"header"} /-->',
    '<!-- wp:image {"id":5,"style":{},"x":{"0":"a"},"y":[1,2.5,1e30,-0]} /-->',
    '<!-- wp:foo {"a":"--><script>"} /-->',
    '<!--wp:foo-->',
    '<!-- wp:foo-->',
    '<!-- /wp:foo -->x',
    '<!-- wp:a --><!-- wp:b -->x',
    '<!-- x --!> y',
    '<!-- a --- b -->',
    '<!---->',
    '<!-->',
    '<!--->',
    '<!-- <b> -->',
    '<template><p>x</p></template>',
    '<table><template><col><script>x</script></template></table>',
    '<noscript><b>x</b></noscript>',
    '<plaintext><b>x</b>',
    '<frameset>x',
    '<br/>x</br><p/>',
    '<hr noshade>',
    '<input type=text>',
    '<b>unclosed',
    'a < b',
    'a <b',
    '<a href="x',
    '<span class="wp-note-mention user-5 other">m</span>',
    '<a href="http://localhost:8080/p" rel="nofollow">x</a>',
    'null\x00byte\x01 \x0b\x0c\x1f',
    '<p onclick="x" ONCLICK=y Title="T" title="dup">x</p>',
    '<p =foo>x</p>',
    '<p a"b="c">x</p>',
    '<p title="\r\nx\ry">x</p>',
    "<p title='[x]'>q</p>",
    '<a href="http://x/?a=1&b=2&amp;c">q</a>',
    '<a href="java&#x09;script:x">j</a>',
    '<A HREF="http://x/">u</A>',
    '<math><annotation-xml encoding="text/html"><p>x</p></annotation-xml></math>',
    '<svg><foreignObject><p>x</p></foreignObject></svg>',
    '<svg><desc>t</desc></svg>',
    '<math><mi><mglyph/></mi></math>',
    '<svg><font color="red">x</font></svg>',
    '<ul><li>a<li>b</ul>',
    '<!-- wp:list --><ul><li>a</li></ul><!-- /wp:list -->',
    '<script type="text/template"><b>x</b></script>',
    '<script type="text/javascript">a="</scripx"</script>',
    '<p>a</p>\r\n<p>b</p>\r',
    '<img src=x onerror=alert(1)//>',
    '<p title="&middot=x">q</p>',
    '<p title="&middot">q</p>',
    '<p title="x &middot">q</p>',
    '<p title="&amp;amp; &AMP &LT">q</p>',
    '&lt;b&gt; &#60;',
    '<details open><summary>s</summary>x</details>',
    '<video controls src="v.mp4"></video>',
]


def run_php(php, name, data):
    """Runs `php` (with wp-load.php loaded) in the reference container after copying `data` as JSON to /tmp/`name`;
    returns what it prints."""
    here = os.path.dirname(os.path.abspath(__file__))
    tmp = os.environ.get('TEMP', '/tmp')
    os.makedirs(os.path.join(tmp, 'phpq'), exist_ok=True)
    php_path = os.path.join(tmp, 'phpq', 'snippet.php')
    data_path = os.path.join(tmp, 'phpq', name)
    open(php_path, 'w', encoding='utf-8', newline='\n').write(php)
    open(data_path, 'w', encoding='utf-8', newline='\n').write(json.dumps(data))
    if os.name == 'nt':
        win = lambda p: '/mnt/' + p[0].lower() + p[2:].replace('\\', '/')
        script = (
            f'podman cp {win(data_path)} rustpress-wp:/tmp/{name} && '
            f'bash {win(os.path.join(here, "php.sh"))} {win(php_path)}'
        )
        command = ['wsl.exe', '-d', 'Debian', '--', 'bash', '-c', script]
    else:
        script = f'podman cp {data_path} rustpress-wp:/tmp/{name} && bash {os.path.join(here, "php.sh")} {php_path}'
        command = ['bash', '-c', script]
    env = dict(os.environ, MSYS_NO_PATHCONV='1')
    result = subprocess.run(command, capture_output=True, text=True, encoding='utf-8', env=env)
    if result.returncode != 0:
        print(result.stderr)
        sys.exit(1)
    return result.stdout[result.stdout.index('['):]


def write_golden(path, data):
    """Writes a golden file (LF, UTF-8 unescaped)."""
    open(path, 'w', encoding='utf-8', newline='\n').write(json.dumps(data, ensure_ascii=False, indent=1))
    print(len(data), 'cases written to', path)


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    php = '<?php\n$cases = json_decode(file_get_contents("/tmp/kses-cases.json"), true);\n$out = array();\nforeach ($cases as $c) { $out[] = array("in" => $c, "out" => wp_unslash(apply_filters("pre_comment_content", wp_slash($c)))); }\necho json_encode($out, JSON_UNESCAPED_UNICODE|JSON_UNESCAPED_SLASHES);\n'
    data = json.loads(run_php(php, 'kses-cases.json', CASES))
    write_golden(os.path.join(root, 'crates', 'rustpress-core', 'tests', 'data', 'kses_cases.json'), data)


if __name__ == '__main__':
    main()
