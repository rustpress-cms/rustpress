#!/usr/bin/env bash
# A post with embeds whose oEmbed answers are already in WordPress's cache (`_oembed_<md5>` post meta), for the
# reference WordPress: embed blocks (YouTube, an embedded WordPress post), URLs on their own line, `[embed]` with and
# without a size, a provider WordPress does not know (`{{unknown}}`), the YouTube and video handlers. The cached HTML is
# made up; every answer is in the cache, so neither WordPress nor RustPress asks a provider.
# Idempotent through the `rustpress_seeded_embeds` option.
set -euo pipefail
cd "$(dirname "$0")"
wp() { ./wp.sh "$@"; }

if wp option get rustpress_seeded_embeds >/dev/null 2>&1; then
  exit 0
fi

wp eval-file - <<'PHP'
<?php
$yt      = 'https://www.youtube.com/watch?v=dQw4w9WgXcQ';
$vimeo   = 'https://vimeo.com/76979871';
$wpurl   = 'https://wordpress.org/news/2024/04/dolphin/';
$unknown = 'https://example.org/unbekannt';
$content = "<!-- wp:paragraph -->\n<p>Vor den Einbettungen.</p>\n<!-- /wp:paragraph -->\n\n"
	. "<!-- wp:embed {\"url\":\"$yt\",\"type\":\"video\",\"providerNameSlug\":\"youtube\",\"responsive\":true,\"className\":\"wp-embed-aspect-16-9 wp-has-aspect-ratio\"} -->\n<figure class=\"wp-block-embed is-type-video is-provider-youtube wp-block-embed-youtube wp-embed-aspect-16-9 wp-has-aspect-ratio\"><div class=\"wp-block-embed__wrapper\">\n$yt\n</div></figure>\n<!-- /wp:embed -->\n\n"
	. "<!-- wp:embed {\"url\":\"$wpurl\",\"type\":\"wp-embed\",\"providerNameSlug\":\"wordpress-org\"} -->\n<figure class=\"wp-block-embed is-type-wp-embed is-provider-wordpress-org wp-block-embed-wordpress-org\"><div class=\"wp-block-embed__wrapper\">\n$wpurl\n</div></figure>\n<!-- /wp:embed -->\n\n"
	. "<!-- wp:paragraph -->\n<p>$vimeo</p>\n<!-- /wp:paragraph -->\n\n"
	. "<!-- wp:paragraph -->\n<p>$unknown</p>\n<!-- /wp:paragraph -->\n\n"
	. "<!-- wp:shortcode -->\n[embed]{$vimeo}[/embed]\n<!-- /wp:shortcode -->\n\n"
	. "<!-- wp:shortcode -->\n[embed width=\"400\" height=\"300\"]{$vimeo}[/embed]\n<!-- /wp:shortcode -->\n\n"
	. "<!-- wp:shortcode -->\n[embed]{$unknown}[/embed]\n<!-- /wp:shortcode -->\n\n"
	. "<!-- wp:paragraph -->\n<p>https://www.youtube.com/embed/dQw4w9WgXcQ</p>\n<!-- /wp:paragraph -->\n\n"
	. "<!-- wp:paragraph -->\n<p>https://example.com/media/clip.mp4</p>\n<!-- /wp:paragraph -->\n\n"
	. "<!-- wp:paragraph -->\n<p>Ein Link $vimeo im Text bleibt Text.</p>\n<!-- /wp:paragraph -->";
$id = wp_insert_post(
	array(
		'post_title'   => 'Eingebettet',
		'post_name'    => 'eingebettet',
		'post_status'  => 'publish',
		'post_author'  => 1,
		'post_content' => wp_slash( $content ),
	),
	true
);
if ( is_wp_error( $id ) ) {
	fwrite( STDERR, $id->get_error_message() . "\n" );
	exit( 1 );
}
// The cache key is the one `WP_Embed::shortcode()` computes with the active theme's content width.
$cache = array(
	array( $yt, array(), '<iframe title="Ein Video" width="500" height="281" src="https://www.youtube.com/embed/dQw4w9WgXcQ?feature=oembed" frameborder="0" allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen></iframe>' ),
	array( 'https://youtube.com/watch?v=dQw4w9WgXcQ', array(), '<iframe title="Aus der Embed-Adresse" width="500" height="281" src="https://www.youtube.com/embed/dQw4w9WgXcQ?feature=oembed" frameborder="0" allowfullscreen></iframe>' ),
	array( $vimeo, array(), '<iframe src="https://player.vimeo.com/video/76979871?dnt=1&amp;app_id=122963" width="500" height="281" frameborder="0" allow="autoplay; fullscreen; picture-in-picture; clipboard-write; encrypted-media; web-share" title="Ein Vimeo-Video"></iframe>' ),
	array( $vimeo, array( 'width' => '400', 'height' => '300' ), '<iframe src="https://player.vimeo.com/video/76979871?dnt=1&amp;app_id=122963" width="400" height="225" frameborder="0" title="Ein Vimeo-Video (400)"></iframe>' ),
	array( $unknown, array(), '{{unknown}}' ),
	array( $wpurl, array(), '<blockquote class="wp-embedded-content" data-secret="AbCdEf1234"><a href="https://wordpress.org/news/2024/04/dolphin/">WordPress 6.5 &#8220;Regina&#8221;</a></blockquote><iframe class="wp-embedded-content" sandbox="allow-scripts" security="restricted" style="position: absolute; visibility: hidden;" title="&#8220;WordPress 6.5&#8221; &#8212; WordPress News" src="https://wordpress.org/news/2024/04/dolphin/embed/#?secret=AbCdEf1234" data-secret="AbCdEf1234" width="500" height="282" frameborder="0" marginwidth="0" marginheight="0" scrolling="no"></iframe>' ),
);
foreach ( $cache as $entry ) {
	$attr   = wp_parse_args( $entry[1], wp_embed_defaults( $entry[0] ) );
	$suffix = md5( $entry[0] . serialize( $attr ) );
	add_post_meta( $id, '_oembed_' . $suffix, wp_slash( $entry[2] ) );
	if ( '{{unknown}}' !== $entry[2] ) {
		add_post_meta( $id, '_oembed_time_' . $suffix, time() );
	}
}
PHP

wp option update rustpress_seeded_embeds 1 >/dev/null
echo "embeds seeded"
