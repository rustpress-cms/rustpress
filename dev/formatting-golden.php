<?php
/**
 * Makes crates/rustpress-core/tests/data/formatting.json: inputs and what the reference WordPress answers to its
 * formatting functions (`wptexturize()`, `wpautop()`, `sanitize_title()`, `esc_html()`, `wp_text_diff()`, ...), for
 * crates/rustpress-core/tests/formatting_golden.rs, which needs no database.
 *
 *     dev/php.sh dev/formatting-golden.php > crates/rustpress-core/tests/data/formatting.json
 *
 * The inputs are the cases below and the content of the patterns of the active theme (Twenty Twenty-Five on the
 * reference). The site language must be English, as on the reference.
 */

$cases = array(
	'',
	' ',
	'plain text',
	'Tom & Jerry',
	'Tom &amp; Jerry &amp;amp; &#038; &#38; &hellip; &nbsp; &copy;',
	'a < b and c > d, 1<2 and 3 >4',
	'"Quoted" and \'single\' quotes',
	'"Hello," she said. \'It\'s "fine".\'',
	'It\'s the 80\'s, \'90s and the 2000s.',
	'Rock \'n\' roll, \'tis the season, ma\'am, y\'all',
	'5\'10" tall, 3\' wide, 12" long',
	'He said "she said \'they said "nested"\'"',
	'(\'paren\') ["bracket"] {"brace"}',
	'"quote at end"',
	'a -- b --- c - d -- e',
	'1--2 a---b x-y 2010-2020',
	'Wait... what?.. ...and....',
	'(c) (r) (tm) 2x4 1x 10 x 20 3x3x3',
	'&quot;entity quotes&quot; and &#039;apostrophe&#039;',
	'<p>"Quoted" in a paragraph</p>',
	'<a href="http://example.com/?a=1&b=2" title="It\'s a \'title\'">"link" -- text</a>',
	'<code>"not" -- texturized</code> but "this" -- is',
	'<pre>"pre" -- block\n  indented\n\nline</pre> "after"',
	'<kbd>"kbd"</kbd> <style>a{content:"x"}</style> <script>var a = "b" -- c;</script> <tt>"tt"</tt>',
	'<!-- "comment" -- here --> "text"',
	'[gallery ids="1,2"] "shortcode" [caption]"inner"[/caption]',
	'[[escaped "shortcode"]] and [not a shortcode',
	'<img src="a.jpg" alt="It\'s "big"" />',
	'"<b>bold quote</b>"',
	'Line one\nLine two',
	"Line one\r\nLine two\r\n\r\nParagraph two",
	"First paragraph.\n\nSecond paragraph.\n\n\n\nThird after many blank lines.",
	"Text\n<div>block</div>\nmore text",
	"<div>\nInside a div\n\nTwo paragraphs\n</div>",
	"<ul>\n<li>One</li>\n<li>Two\n\nWith a break</li>\n</ul>",
	"<ol><li>a</li><li>b</li></ol>",
	"<table>\n<tr><td>cell\nline</td></tr>\n</table>",
	"<blockquote>Quote\n\nMore</blockquote>",
	"<blockquote><p>Already</p></blockquote>",
	"<h2>Heading</h2>\nText after heading\n<h3>Another</h3>",
	"<pre>keep\n\nnewlines</pre>\n\nafter pre",
	"<p>existing paragraph</p>\n\n<p>another</p>",
	"Text with <br> break and <br /> other\nnewline",
	"<hr>\n<hr />\ntext",
	"<select><option>a</option>\n<option>b</option></select>",
	"<figure><img src=\"x.jpg\"><figcaption>cap</figcaption></figure>\ntext",
	"<object><param name=\"a\" value=\"b\"></object>\n\ntext",
	"<textarea>keep\n\nthis</textarea>",
	"<!-- wp:paragraph -->\n<p>Block paragraph</p>\n<!-- /wp:paragraph -->",
	"<!-- more -->\nafter more\n<!--nextpage-->\npage two",
	"<div class=\"x\">a</div><div>b</div>\n\n\nc",
	"text <span>inline\n\nspan</span> end",
	"<p>open paragraph\n\nanother",
	"[caption id=\"a\"]<img src=\"x\">Caption text[/caption]\n\n[video src=\"v.mp4\"]",
	"<p>[gallery]</p>\n<p>[embed]http://example.com/[/embed]</p>",
	"WordPress wordpress Wordpress WORDPRESS ( Wordpress ) >Wordpress< \"Wordpress\"",
	"Café naïve über Ärger Ölung straße ÆØÅ æøå Łódź Ñandú ĳ œ",
	"Ελληνικά Русский 日本語 العربية עברית",
	"Emoji 😀 and ❤️ and 🇩🇪",
	"Hello World!",
	"  Leading and trailing spaces  ",
	"Multiple   spaces\tand\ttabs",
	"slash/and\\backslash",
	"100% sure, 50 % off, %20 encoded %C3%A9 %zz",
	"dots.in.title and under_scores and dash-es",
	"Title with <b>tags</b> and <script>alert(1)</script>",
	"&lt;escaped&gt; &amp;lt; &#60;numeric&#62;",
	"A — em dash – en dash … ellipsis “curly” ‘single’",
	"x&nbsp;y&#160;z",
	"price: $10, 20€, £5, ¥100",
	"email@example.com and http://example.com/path?x=1&y=2#frag",
	"javascript:alert(1)",
	"http://example.com/a b?c=d e",
	"//example.com/protocol-relative",
	"/relative/path/",
	"?only=query",
	"#only-fragment",
	"mailto:someone@example.com?subject=Hi there",
	"HTTPS://EXAMPLE.COM/UPPER",
	"ftp://example.com/file",
	"example.com/no-scheme",
	"http://[::1]:8080/ipv6",
	"http://example.com/<script>",
	"http://example.com/'quoted'\"double\"",
	"http://example.com/%7Euser/~tilde",
	"data:text/html;base64,PHNjcmlwdD4=",
	"a\x00b",
	"control\x07chars\x1b",
	"tab\tsep\tvalues",
	"one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty twenty-one twenty-two twenty-three twenty-four twenty-five twenty-six twenty-seven twenty-eight twenty-nine thirty thirty-one thirty-two thirty-three thirty-four thirty-five thirty-six thirty-seven thirty-eight thirty-nine forty forty-one forty-two forty-three forty-four forty-five forty-six forty-seven forty-eight forty-nine fifty fifty-one fifty-two fifty-three fifty-four fifty-five fifty-six fifty-seven",
	"<p>Words <b>with</b> markup</p> <!-- comment --> and <script>no()</script> more words here",
	"class-name valid_class Another-Class 1number -dash _under ünï spaces in class",
	"</script><script>alert('x')</script>",
	"'single' \"double\" <tag> &amp; \\ / \n newline \r return",
	"onclick=\"alert(1)\" style='x'",
	"<a href='x'>unclosed",
	"<b><i>misnested</b></i>",
	"<<double>> <> < >",
	"1 < 2 > 0 && true || false",
	"&#x27;hex&#x27; &#X41; &#65; &#0; &#xD800; &#99999999;",
	"&unknown; &amp &AMP; &Auml; &auml;",
	"Ünïcödé Tïtlé",
	"Doppel--Bindestrich  und   Leerzeichen",
	"Mr. & Mrs. Smith's \"Guide\"",
	"<em>emphasis</em> & <strong>strong</strong>",
	"three\n\n\nnewlines\n\n\n",
	'&apos; &lsquo; &euro; &hearts; &frac12; &sup2; &there4;',
	'http://example.com/[brackets]?q=[1]#[f]',
	'//example.com/[x]',
	'/path/[x]',
	'http://user:pass@example.com:8080/p?q#f',
	'feed:http://example.com/feed/',
	'feed:feed:feed:javascript:x',
	'irc6://example.com',
	'skype:someone',
	'%0D%0Aheader-injection',
	'http://example.com/%0d%0a%0D%0A',
	'mailto:a@b.c%0D%0Ax',
	'index.php?x=1',
	'wp-login.php',
	'a:80',
	'example.com:8080/path',
	'http://example.com:99999/',
	'http://[::1]/',
	'http:///path',
);

$urls = array(
	'', 'http://example.com', 'http://example.com/', 'https://user:pass@example.com:8080/path/to?x=1&y=2#frag',
	'//example.com/path', '/relative/path?q#f', 'relative/path', '?query', '#fragment', 'mailto:me@example.com',
	'tel:+491234', 'urn:isbn:123', 'file:///c:/dir/file.txt', 'file:///etc/passwd', 'a.com:80', 'a.com:80/x',
	'a.com:123456', 'host:', ':80', ':', 'http:', 'http://', 'http:///x', 'http://[::1]:8080/x', 'http://[::1]/',
	'http://[gallery]x[y]/z', 'http://example.com:65536/', 'http://example.com:0/', 'http://example.com:/',
	'http://example.com:8a/', 'http://user@example.com', 'http://us:er:pa@ss@host/', 'x:y:z', 'a/b:c',
	'http://example.com?q=1:2', 'ex ample:80', 'http://exa mple.com/', "http://example.com/\x01ctl", 'C:\\path',
	'javascript:alert(1)', 'data:text/html,hi', 'http://ex.com#a?b', 'http://ex.com?a#b?c', '//', '///', '/',
	'placeholder:', 'http://(&#039;paren&#039;)%20[bracket]%20brace',
);


/** Turns a JSON-unsafe binary string into valid UTF-8 the same way for both sides: only valid UTF-8 is kept. */
$cases = array_values( array_filter( $cases, function ( $s ) {
	return false !== json_encode( $s );
} ) );

$patterns = array();
foreach ( WP_Block_Patterns_Registry::get_instance()->get_all_registered() as $pattern ) {
	$patterns[] = $pattern['content'];
}

$out = array(
	'wordpress' => $GLOBALS['wp_version'],
	'cases'     => array(),
	'content'   => array(),
	'text_diff' => array(),
	'parse_url' => array(),
);

foreach ( $urls as $u ) {
	$out['parse_url'][] = array(
		'in'          => $u,
		'parse_url'   => parse_url( $u ),
		'wp_parse_url' => wp_parse_url( $u ),
	);
}

foreach ( $cases as $s ) {
	$out['cases'][] = array(
		'in'                 => $s,
		'wptexturize'        => wptexturize( $s ),
		'wpautop'            => wpautop( $s ),
		'convert_chars'      => convert_chars( $s ),
		'capital_P_dangit'   => capital_P_dangit( $s ),
		'shortcode_unautop'  => shortcode_unautop( $s ),
		'wp_strip_all_tags'  => wp_strip_all_tags( $s ),
		'strip_tags'         => strip_tags( $s ),
		'esc_html'           => esc_html( $s ),
		'esc_attr'           => esc_attr( $s ),
		'esc_url'            => esc_url( $s ),
		'esc_url_raw'        => esc_url_raw( $s ),
		'esc_js'             => esc_js( $s ),
		'ent2ncr'            => ent2ncr( $s ),
		'sanitize_html_class' => sanitize_html_class( $s ),
		'sanitize_title_with_dashes' => sanitize_title_with_dashes( $s, '', 'save' ),
		'sanitize_title'     => sanitize_title( $s ),
		'remove_accents'     => remove_accents( $s ),
		'wp_trim_words'      => wp_trim_words( $s, 10, '&hellip;' ),
	);
}

foreach ( $patterns as $s ) {
	$out['content'][] = array(
		'in'          => $s,
		'wptexturize' => wptexturize( $s ),
		'wpautop'     => wpautop( $s ),
	);
}

// `wp_text_diff()` of random line edits; mt_srand() makes them the same on every run.
mt_srand( 1 );
$vocab = explode( ' ', 'the quick brown fox jumps over lazy dog hello world <b>bold</b> & ampersand "quote" it\'s café naïve ünï 123 foo_bar ,.; apple banana cherry 0 1 1e3 1000' );
$line  = function () use ( $vocab ) {
	$words = array();
	for ( $i = mt_rand( 0, 9 ); $i > 0; $i-- ) {
		$words[] = $vocab[ mt_rand( 0, count( $vocab ) - 1 ) ];
	}
	return implode( ' ', $words );
};
for ( $n = 0; $n < 80; $n++ ) {
	$left = array();
	for ( $i = mt_rand( 0, 14 ); $i > 0; $i-- ) {
		$left[] = $line();
	}
	$right = $left;
	for ( $i = mt_rand( 0, 6 ); $i > 0; $i-- ) {
		$r = mt_rand( 0, 99 );
		if ( $r < 30 && $right ) {
			array_splice( $right, mt_rand( 0, count( $right ) - 1 ), 1 );
		} elseif ( $r < 60 ) {
			array_splice( $right, mt_rand( 0, count( $right ) ), 0, array( $line() ) );
		} elseif ( $right ) {
			$right[ mt_rand( 0, count( $right ) - 1 ) ] = $line();
		}
		if ( mt_rand( 0, 9 ) === 0 && $right ) {
			$right[] = $right[ mt_rand( 0, count( $right ) - 1 ) ];
		}
	}
	$left  = implode( "\n", $left );
	$right = implode( "\n", $right );
	$out['text_diff'][] = array(
		'left'  => $left,
		'right' => $right,
		'out'   => (string) wp_text_diff(
			$left,
			$right,
			array(
				'show_split_view' => true,
				'title_left'      => 'Removed',
				'title_right'     => 'Added',
			)
		),
	);
}

echo json_encode( $out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE ), "\n";
