#!/usr/bin/env bash
# Writes crates/rustpress-rest/src/entity_definitions.json: the field and action definitions WordPress ships in
# wp-includes/build/scripts/core-fields and core-actions (`wp_register_core_field_collections()`,
# `register_core_entity_actions()`), read from the reference with the messages left untranslated:
# `__( 'x' )` becomes {"__": "x"} and `_x( 'x', 'c' )` becomes {"_x": ["x", "c"]}, which RustPress translates per site.
# The `format` field lists the post formats of the theme; RustPress builds its `elements` itself.
#
#   dev/gen-entity-definitions.sh
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
script=$(mktemp --suffix .php); trap 'rm -f "$script"' EXIT
cat > "$script" <<'PHP'
<?php
// No WordPress here: the definitions only call the translation functions and, for `format`, two more.
function __( $text, $domain = 'default' ) { return array( '__' => $text ); }
function _x( $text, $context, $domain = 'default' ) { return array( '_x' => array( $text, $context ) ); }
function get_post_format_strings() { return array( 'standard' => 'Standard' ); }
function get_theme_support( $feature ) { return false; }
$base = '/var/www/html/wp-includes/build/scripts';
$req  = static function ( $file ) { return require $file; };
$out  = array( 'collections' => array(), 'fields' => array(), 'actions' => array() );
foreach ( glob( "$base/core-fields/*", GLOB_ONLYDIR ) as $dir ) {
	$slug = basename( $dir );
	if ( is_file( "$dir/index.php" ) ) {
		$out['collections'][ $slug ] = $req( "$dir/index.php" );
	}
	$files = glob( "$dir/*/field.php" );
	sort( $files, SORT_STRING );
	$fields = array();
	foreach ( $files as $file ) {
		$fields[] = array_merge( array( 'id' => basename( dirname( $file ) ) ), $req( $file ) );
	}
	$out['fields'][ $slug ] = $fields;
}
foreach ( glob( "$base/core-actions/*/*/action.php" ) as $file ) {
	$key                    = basename( dirname( dirname( $file ) ) ) . '/' . basename( dirname( $file ) );
	$out['actions'][ $key ] = array_merge( array( 'id' => basename( dirname( $file ) ) ), $req( $file ) );
}
echo json_encode( $out, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE );
PHP
podman cp "$script" rustpress-wp:/tmp/rustpress-entity-definitions.php
podman exec rustpress-wp php /tmp/rustpress-entity-definitions.php > "$repo/crates/rustpress-rest/src/entity_definitions.json"
podman exec rustpress-wp rm -f /tmp/rustpress-entity-definitions.php
echo >> "$repo/crates/rustpress-rest/src/entity_definitions.json"
