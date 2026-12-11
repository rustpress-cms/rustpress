<?php
/**
 * Makes crates/rustpress-blocks/tests/data/blocks.json: block documents with what the reference WordPress makes of them
 * with `parse_blocks()` and `serialize_blocks()`, and block style objects with the answers of
 * `wp_style_engine_get_styles()`, for crates/rustpress-blocks/tests/blocks_golden.rs, which needs no database.
 *
 *     dev/php.sh dev/blocks-golden.php > crates/rustpress-blocks/tests/data/blocks.json
 *
 * The documents are the cases below, the templates and template parts of the installed themes and the patterns of the
 * active theme; the style objects are the cases below and every `style` attribute found in those documents.
 */

$documents = array(
	'',
	'plain text, no blocks',
	'<!-- wp:paragraph --><p>One</p><!-- /wp:paragraph -->',
	"<!-- wp:paragraph -->\n<p>Two</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:separator /-->",
	'<!-- wp:core/paragraph {"align":"center"} --><p>namespaced</p><!-- /wp:core/paragraph -->',
	'<!-- wp:my-plugin/block {"a":1,"b":[1,2,{"c":null}],"d":{"e":"f"},"g":true,"h":1.5,"i":""} /-->',
	'<!-- wp:group {"layout":{"type":"constrained"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>in</p><!-- /wp:paragraph --><!-- wp:group --><div><!-- wp:heading --><h2>deep</h2><!-- /wp:heading --></div><!-- /wp:group --></div><!-- /wp:group -->',
	'before <!-- wp:paragraph --><p>x</p><!-- /wp:paragraph --> between <!-- wp:spacer /--> after',
	'<!-- wp:paragraph {"content":"<strong>escaped</strong> & "quoted" --"} /-->',
	'<!-- wp:paragraph {"broken": } --><p>bad json</p><!-- /wp:paragraph -->',
	'<!-- wp:paragraph --><p>unclosed',
	'<!-- /wp:paragraph -->stray closer',
	'<!-- wp:a --><!-- wp:b --><!-- /wp:a --><!-- /wp:b -->',
	'<!-- wp:a --><!-- wp:b -->text',
	'lead<!-- wp:a -->y<!-- wp:b -->x',
	'<!-- /wp:a /-->',
	'<!-- /wp:a {"x":1} /--><!-- wp:b {"y":2} --!><!-- wp:c -->x<!-- /wp:c -->',
	'<!-- wp:a --><!-- wp:b /--><!-- wp:c',
	'<!----><!-- wp:a /-->',
	'<!-- wp:Upper/Case --><p>x</p><!-- /wp:Upper/Case -->',
	'<!-- wp:1abc /--><!-- wp:abc-1/def_2 /-->',
	'<!--wp:paragraph--><p>no spaces</p><!--/wp:paragraph-->',
	'<!-- wp:paragraph   {"x":1}   --><p>many spaces</p><!-- /wp:paragraph   -->',
	"<!-- wp:paragraph\n{\"x\":1}\n--><p>newlines</p><!-- /wp:paragraph -->",
	'<!-- not a block --><p>html comment</p><!-- /not -->',
	'<!-- wp:html --><script>if (a < b && c --> d) {}</script><!-- /wp:html -->',
	'<!-- wp:paragraph {"a":"}"} --><p>brace in string</p><!-- /wp:paragraph -->',
	'<!-- wp:paragraph {"a":"-->"} --><p>arrow in string</p><!-- /wp:paragraph -->',
	'<!-- wp:list --><ul><!-- wp:list-item --><li>One</li><!-- /wp:list-item --><!-- wp:list-item --><li>Two<!-- wp:list --><ul><!-- wp:list-item --><li>Nested</li><!-- /wp:list-item --></ul><!-- /wp:list --></li><!-- /wp:list-item --></ul><!-- /wp:list -->',
	'<!-- wp:columns --><div class="wp-block-columns"><!-- wp:column {"width":"33.33%"} --><div class="wp-block-column"></div><!-- /wp:column --><!-- wp:column {"width":"66.66%"} --><div class="wp-block-column"><!-- wp:image {"id":1,"sizeSlug":"large"} --><figure class="wp-block-image size-large"><img src="x.jpg" alt="" class="wp-image-1"/></figure><!-- /wp:image --></div><!-- /wp:column --></div><!-- /wp:columns -->',
	'<!-- wp:block {"ref":12,"content":{"heading":{"content":"Override"}}} /-->',
	'<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"k"}}}}} --><p></p><!-- /wp:paragraph -->',
	'<!-- wp:paragraph {"x":"ünïcödé ✓ 😀","y":"ü😀"} --><p>ü</p><!-- /wp:paragraph -->',
	'<!-- wp:paragraph {"n":-0,"m":1e3,"o":12345678901234567890,"p":0.1} /-->',
	"\n\n<!-- wp:paragraph -->\n<p>leading newlines</p>\n<!-- /wp:paragraph -->\n\n",
	'<!-- wp:freeform --><p>classic</p><!-- /wp:freeform -->',
	'<!-- wp:paragraph {} --><p>empty attrs</p><!-- /wp:paragraph -->',
	'<!-- wp:paragraph [] --><p>array attrs</p><!-- /wp:paragraph -->',
	'<!-- wp:paragraph {"a":[]} /--><!-- wp:paragraph {"a":{}} /-->',
);

$theme_root = get_theme_root();
foreach ( glob( $theme_root . '/*/{templates,parts}/*.html', GLOB_BRACE ) as $file ) {
	$documents[] = file_get_contents( $file );
}
foreach ( WP_Block_Patterns_Registry::get_instance()->get_all_registered() as $pattern ) {
	$documents[] = $pattern['content'];
}

/** A parsed block as JSON shows it; `attrs` and its empty arrays stay objects only where they are not empty. */
function rustpress_golden_block( $block ) {
	return array(
		'blockName'    => $block['blockName'],
		'attrs'        => (object) $block['attrs'],
		'innerBlocks'  => array_map( 'rustpress_golden_block', $block['innerBlocks'] ),
		'innerHTML'    => $block['innerHTML'],
		'innerContent' => $block['innerContent'],
	);
}

$styles = array(
	array(),
	array( 'color' => array( 'text' => '#ff0000' ) ),
	array( 'color' => array( 'text' => 'var:preset|color|primary', 'background' => 'var:preset|color|base', 'gradient' => 'var:preset|gradient|vivid' ) ),
	array( 'color' => array( 'gradient' => 'linear-gradient(135deg,rgb(1,2,3) 0%,rgb(4,5,6) 100%)' ) ),
	array( 'spacing' => array( 'padding' => '10px', 'margin' => array( 'top' => '1em', 'bottom' => 'var:preset|spacing|40' ) ) ),
	array( 'spacing' => array( 'padding' => array( 'top' => '0', 'right' => '2px', 'bottom' => 'var:preset|spacing|x-large', 'left' => 'calc(1px + 2px)' ), 'blockGap' => '20px' ) ),
	array( 'typography' => array( 'fontSize' => '18px', 'lineHeight' => '1.5', 'fontWeight' => '700', 'fontStyle' => 'italic', 'textTransform' => 'uppercase', 'textDecoration' => 'underline', 'letterSpacing' => '1px', 'fontFamily' => 'var:preset|font-family|body', 'writingMode' => 'vertical-rl', 'textColumns' => '2' ) ),
	array( 'typography' => array( 'fontSize' => 'var:preset|font-size|large' ) ),
	array( 'border' => array( 'radius' => '5px', 'width' => '1px', 'style' => 'solid', 'color' => '#000' ) ),
	array( 'border' => array( 'radius' => array( 'topLeft' => '1px', 'topRight' => '2px', 'bottomLeft' => '3px', 'bottomRight' => '4px' ) ) ),
	array( 'border' => array( 'top' => array( 'width' => '1px', 'color' => 'var:preset|color|contrast', 'style' => 'dashed' ), 'bottom' => array( 'width' => '0' ) ) ),
	array( 'border' => array( 'color' => 'var:preset|color|accent-1' ) ),
	array( 'dimensions' => array( 'minHeight' => '50vh', 'aspectRatio' => '16/9' ) ),
	array( 'shadow' => 'var:preset|shadow|natural' ),
	array( 'shadow' => '6px 6px 9px rgba(0, 0, 0, 0.2)' ),
	array( 'background' => array( 'backgroundImage' => array( 'url' => 'http://example.com/a b.jpg', 'id' => 3 ), 'backgroundSize' => 'cover', 'backgroundPosition' => '50% 50%', 'backgroundRepeat' => 'no-repeat', 'backgroundAttachment' => 'fixed' ) ),
	array( 'background' => array( 'backgroundImage' => "url('http://example.com/x.jpg')" ) ),
	array( 'elements' => array( 'link' => array( 'color' => array( 'text' => 'red' ) ) ), 'color' => array( 'text' => 'blue' ) ),
	array( 'color' => array( 'text' => 'var(--wp--preset--color--primary)' ) ),
	array( 'color' => array( 'text' => '' ), 'spacing' => array( 'padding' => array() ) ),
	array( 'color' => array( 'text' => array( 'nested' => 'x' ) ) ),
	array( 'position' => array( 'type' => 'sticky', 'top' => '0px' ) ),
	array( 'layout' => array( 'selfStretch' => 'fixed', 'flexSize' => '200px' ) ),
	array( 'typography' => array( 'fontSize' => 'clamp(1rem, 2vw, 3rem)' ), 'spacing' => array( 'margin' => 'var:preset|spacing|50' ) ),
);

/** Every `style` attribute of the blocks of a document, depth first. */
function rustpress_golden_styles( $blocks, &$found ) {
	foreach ( $blocks as $block ) {
		if ( isset( $block['attrs']['style'] ) && is_array( $block['attrs']['style'] ) ) {
			$found[] = $block['attrs']['style'];
		}
		rustpress_golden_styles( $block['innerBlocks'], $found );
	}
}

$out = array(
	'wordpress' => $GLOBALS['wp_version'],
	'documents' => array(),
	'styles'    => array(),
);

$found = array();
foreach ( $documents as $document ) {
	$blocks              = parse_blocks( $document );
	$out['documents'][] = array(
		'in'        => $document,
		'parse'     => array_map( 'rustpress_golden_block', $blocks ),
		'serialize' => serialize_blocks( $blocks ),
	);
	rustpress_golden_styles( $blocks, $found );
}

$seen = array();
foreach ( array_merge( $styles, $found ) as $style ) {
	$key = json_encode( $style );
	if ( isset( $seen[ $key ] ) ) {
		continue;
	}
	$seen[ $key ] = true;
	$case         = array( 'in' => (object) $style );
	foreach ( array( false, true ) as $convert ) {
		$result = wp_style_engine_get_styles( $style, array( 'convert_vars_to_classnames' => $convert ) );
		$case[ $convert ? 'classnames' : 'inline' ] = array(
			'css'          => isset( $result['css'] ) ? $result['css'] : '',
			'classnames'   => isset( $result['classnames'] ) ? $result['classnames'] : '',
			'declarations' => isset( $result['declarations'] ) ? array_map( null, array_keys( $result['declarations'] ), array_values( $result['declarations'] ) ) : array(),
		);
	}
	$out['styles'][] = $case;
}

// One line: the parsed documents repeat their HTML, and indenting them would double the file.
echo json_encode( $out, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE ), "\n";
