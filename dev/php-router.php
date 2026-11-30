<?php
/**
 * Router for `php -S`: serves the files that exist and hands every other address (pretty permalinks, `wp-sitemap.xml`)
 * to WordPress, as the rewrite rules of a web server would. Used for comparisons against a WordPress outside the
 * reference stack, such as the Theme Unit Test run (compat/reports/README.md):
 *
 *     php -S 127.0.0.1:3100 dev/php-router.php   # from the WordPress directory
 */
$path = parse_url( $_SERVER['REQUEST_URI'], PHP_URL_PATH );
$file = $_SERVER['DOCUMENT_ROOT'] . $path;
if ( $path !== '/' && is_file( $file ) ) {
	if ( substr( $file, -4 ) === '.php' ) {
		chdir( dirname( $file ) );
		require $file;
		return true;
	}
	return false;
}
$_SERVER['SCRIPT_NAME'] = '/index.php';
require $_SERVER['DOCUMENT_ROOT'] . '/index.php';
