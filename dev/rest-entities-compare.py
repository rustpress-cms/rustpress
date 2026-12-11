#!/usr/bin/env python3
"""Compares `wp/v2/entity-fields` and `wp/v2/entity-actions` (WordPress 7.2) of the reference (:8080) and RustPress
(:3001) for visitors, an administrator, an editor and a subscriber: status, headers that count and the JSON as text.

    python3 dev/rest-entities-compare.py [-v]

Needs the users rpadmin, rpeditor and rpsub (password rustpress-dev) in the reference; delete them afterwards."""
import importlib.util, json, os, sys, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('rc', os.path.join(HERE, 'rest_compare.py'))
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)

ENTITIES = [
    ('postType', 'post'), ('postType', 'page'), ('postType', 'attachment'), ('postType', 'nav_menu_item'),
    ('postType', 'wp_block'), ('postType', 'wp_template'), ('postType', 'wp_template_part'),
    ('postType', 'wp_global_styles'), ('postType', 'wp_navigation'), ('postType', 'wp_font_family'),
    ('postType', 'wp_font_face'), ('postType', 'book'), ('postType', 'event'), ('postType', 'nope'),
    ('postType', 'revision'), ('taxonomy', 'category'), ('taxonomy', 'post_tag'), ('taxonomy', 'nav_menu'),
    ('taxonomy', 'wp_pattern_category'), ('taxonomy', 'post_format'), ('taxonomy', 'genre'), ('root', 'site'),
    ('root', 'other'), ('foo', 'bar'),
]
EXTRA = ['?kind=&name=post', '?name=post', '', '?kind[]=a&name=b', '?kind=postType&name=']


def anonymous(port, path):
    try:
        with urllib.request.urlopen(f'http://127.0.0.1:{port}/wp-json{path}') as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


def main():
    verbose = '-v' in sys.argv
    paths = []
    for route in ('entity-fields', 'entity-actions'):
        paths += [f'/wp/v2/{route}?kind={k}&name={n}' for k, n in ENTITIES]
        paths += [f'/wp/v2/{route}{q}' for q in EXTRA]
    same = total = 0
    for user in (None, 'rpadmin', 'rpeditor', 'rpsub'):
        rc._sessions.clear()
        if user:
            os.environ['RP_USER'] = user
        for path in paths:
            if user:
                answers = [rc.call(p, 'GET', path, None) for p in (8080, 3001)]
                answers = [(s, b) for s, _, b in answers]
            else:
                answers = [anonymous(p, path) for p in (8080, 3001)]
            (s1, b1), (s2, b2) = answers
            b1 = b1.replace('localhost:8080', 'localhost:PORT')
            b2 = b2.replace('localhost:3001', 'localhost:PORT')
            total += 1
            if s1 == s2 and b1 == b2:
                same += 1
                continue
            print(f'DIFF {user or "visitor"} {path}: {s1} vs {s2}')
            if verbose:
                print('  ref:', b1[:800])
                print('  rp: ', b2[:800])
    print(f'{same}/{total} equal')


main()
