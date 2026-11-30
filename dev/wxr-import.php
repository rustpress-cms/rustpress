<?php
/**
 * Imports a WXR file with the WordPress Importer plugin (installed in wp-content/plugins), without fetching the
 * attachments: `php -r` loads WordPress as an administrator and then this file, with the WXR path as the last argument. See the
 * Theme Unit Test run in compat/reports/README.md.
 */
require_once ABSPATH . 'wp-admin/includes/admin.php';
define( 'WP_LOAD_IMPORTERS', true );
require_once WP_PLUGIN_DIR . '/wordpress-importer/wordpress-importer.php';
wp_set_current_user( 1 );
$importer = new WP_Import();
$importer->fetch_attachments = false;
ob_start();
$importer->import( end( $argv ) );
$out = ob_get_clean();
echo strip_tags( substr( $out, -400 ) ), "\n";
