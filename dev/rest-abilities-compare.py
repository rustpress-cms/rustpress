#!/usr/bin/env python3
"""Compares `wp-abilities/v1` (WordPress 7.2: the abilities, their categories and running them) of the reference
(:8080) and RustPress (:3001) for visitors, an administrator, an editor and a subscriber: status and the JSON as text.

    python3 dev/rest-abilities-compare.py [-v] [filter]

Needs the users rpadmin, rpeditor and rpsub (password rustpress-dev) in the reference; delete them afterwards."""
import importlib.util, os, sys, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('rc', os.path.join(HERE, 'rest_compare.py'))
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)

A = '/wp-abilities/v1'
RUN = A + '/abilities/core/'
CASES = [
    ('GET', A + '/abilities', None),
    ('GET', A + '/abilities?context=edit', None),
    ('GET', A + '/abilities?context=embed', None),
    ('GET', A + '/abilities?has_required_capabilities=true', None),
    ('GET', A + '/abilities?has_required_capabilities=1&category=site', None),
    ('GET', A + '/abilities?category=content', None),
    ('GET', A + '/abilities?namespace=core&per_page=2&page=2', None),
    ('GET', A + '/abilities?per_page=4', None),
    ('GET', A + '/abilities/core/content-query', None),
    ('GET', A + '/abilities/core/users-query?context=edit', None),
    ('GET', A + '/abilities/core/settings-get', None),
    ('GET', A + '/abilities/core/nope', None),
    ('GET', A + '/categories', None),
    ('GET', A + '/categories/content', None),
    ('GET', A + '/categories/nope', None),
    # The abilities of 6.9.
    ('GET', RUN + 'get-site-info/run', None),
    ('GET', RUN + 'get-site-info/run?input[fields][]=name&input[fields][]=url', None),
    ('GET', RUN + 'get-site-info/run?input[fields]=name,version', None),
    ('GET', RUN + 'get-site-info/run?input[fields][]=bogus', None),
    ('GET', RUN + 'get-site-info/run?input[other]=1', None),
    ('GET', RUN + 'get-site-info/run?_fields=name', None),
    ('POST', RUN + 'get-site-info/run', '{"input":{"fields":["name"]}}'),
    ('GET', RUN + 'get-user-info/run', None),
    ('GET', RUN + 'get-user-info/run?input[fields][]=roles&input[fields][]=locale', None),
    ('GET', RUN + 'get-environment-info/run?input[fields][]=wp_version', None),
    # core/settings-get
    ('GET', RUN + 'settings-get/run', None),
    ('GET', RUN + 'settings-get/run?input[group]=reading', None),
    ('GET', RUN + 'settings-get/run?input[group]=discussion&input[fields][]=default_ping_status&input[fields][]=title', None),
    ('GET', RUN + 'settings-get/run?input[fields]=title,url', None),
    ('GET', RUN + 'settings-get/run?input[group]=bogus', None),
    ('GET', RUN + 'settings-get/run?input[fields][]=title&input[fields][]=title', None),
    ('GET', RUN + 'settings-get/run?input[nope]=1', None),
    ('GET', RUN + 'settings-get/run?input=x', None),
    # core/users-query
    ('GET', RUN + 'users-query/run', None),
    ('GET', RUN + 'users-query/run?input[fields][]=username&input[fields][]=email&input[fields][]=roles&input[fields][]=registered', None),
    ('GET', RUN + 'users-query/run?input[fields][]=registered.gmt&input[fields][]=locale&input[fields][]=first_name&input[fields][]=description&input[fields][]=url&input[fields][]=nickname&input[fields][]=last_name', None),
    ('GET', RUN + 'users-query/run?input[where][ids][]=1&input[where][ids][]=2', None),
    ('GET', RUN + 'users-query/run?input[where][ids]=1,2,3', None),
    ('GET', RUN + 'users-query/run?input[where][slugs][]=admin', None),
    ('GET', RUN + 'users-query/run?input[where][usernames][]=redakteur', None),
    ('GET', RUN + 'users-query/run?input[where][roles][]=editor', None),
    ('GET', RUN + 'users-query/run?input[where][roles][]=nope', None),
    ('GET', RUN + 'users-query/run?input[where][has_published_posts]=true', None),
    ('GET', RUN + 'users-query/run?input[where][has_published_posts][]=page', None),
    ('GET', RUN + 'users-query/run?input[where][has_published_posts][]=book', None),
    ('GET', RUN + 'users-query/run?input[pagination][per_page]=1&input[pagination][page]=2', None),
    ('GET', RUN + 'users-query/run?input[pagination][per_page]=1&input[pagination][page]=99', None),
    ('GET', RUN + 'users-query/run?input[pagination][per_page]=0', None),
    ('GET', RUN + 'users-query/run?input[pagination][per_page]=101', None),
    ('GET', RUN + 'users-query/run?input[where][ids][]=0', None),
    ('GET', RUN + 'users-query/run?input[where][ids][]=abc', None),
    ('GET', RUN + 'users-query/run?input[where]=x', None),
    ('GET', RUN + 'users-query/run?input[fields][]=bogus', None),
    ('POST', RUN + 'users-query/run', '{"input":{"where":{"ids":[1,1]}}}'),
    ('POST', RUN + 'users-query/run', '{"input":{"where":{"ids":["1",1]}}}'),
    # core/content-query
    ('GET', RUN + 'content-query/run', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post', None),
    ('GET', RUN + 'content-query/run?input[where][type]=page&input[pagination][per_page]=3&input[pagination][page]=2', None),
    ('GET', RUN + 'content-query/run?input[where][type]=book', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[fields][]=title&input[fields][]=excerpt&input[fields][]=content&input[fields][]=author&input[fields][]=link&input[fields][]=modified&input[fields][]=date&input[pagination][per_page]=5', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][ids][]=19&input[fields][]=title&input[fields][]=excerpt&input[fields][]=content', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][ids][]=18&input[where][ids][]=205&input[where][ids][]=206&input[where][ids][]=204&input[where][ids][]=1', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][status][]=private', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][status][]=draft&input[where][status][]=publish&input[pagination][per_page]=3', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][status][]=nope', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][slugs][]=Entwurf&input[where][slugs][]=privat&input[where][slugs][]=hello-world', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][author][slug]=admin&input[pagination][per_page]=2', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][author][slug]=redakteur', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][author][id]=2', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][author][id]=1&input[where][author][slug]=redakteur', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[where][parent]=0', None),
    ('GET', RUN + 'content-query/run?input[where][type]=page&input[where][parent]=20&input[fields][]=parent&input[fields][]=title.raw&input[fields][]=author.name', None),
    ('GET', RUN + 'content-query/run?input[where][type]=page&input[where][ids][]=3&input[fields][]=content&input[fields][]=excerpt', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[pagination][page]=99', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[pagination][per_page]=101', None),
    ('GET', RUN + 'content-query/run?input[where][type]=post&input[fields][]=bogus', None),
    ('POST', RUN + 'content-query/run', '{"input":{"where":{"type":"post","ids":[205,18],"author":{"id":1}},"fields":["id","date.gmt","modified.site","author.slug"]}}'),
    ('POST', RUN + 'content-query/run', '{"input":{"where":{"type":"post","author":{}}}}'),
    ('POST', RUN + 'content-query/run', '{"input":{"where":{"type":"post","slugs":["  "]}}}'),
    ('POST', RUN + 'content-query/run', '{"input":{"where":{"type":"page","status":["future"]},"fields":["title"]}}'),
]


def anonymous(port, method, path, body):
    data = body.encode() if body else None
    request = urllib.request.Request(f'http://127.0.0.1:{port}/wp-json{path}', data=data, method=method,
                                     headers={'Content-Type': 'application/json'})
    try:
        with urllib.request.urlopen(request) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


def main():
    verbose = '-v' in sys.argv
    only = [a for a in sys.argv[1:] if not a.startswith('-')]
    cases = [c for c in CASES if not only or any(o in c[1] for o in only)]
    same = total = 0
    for user in (None, 'rpadmin', 'rpeditor', 'rpsub'):
        rc._sessions.clear()
        if user:
            os.environ['RP_USER'] = user
        for method, path, body in cases:
            if user:
                answers = [rc.call(p, method, path, body) for p in (8080, 3001)]
                answers = [(s, b) for s, _, b in answers]
            else:
                answers = [anonymous(p, method, path, body) for p in (8080, 3001)]
            (s1, b1), (s2, b2) = answers
            b1 = b1.replace('localhost:8080', 'localhost:PORT').replace('localhost:3001', 'localhost:PORT')
            b2 = b2.replace('localhost:3001', 'localhost:PORT').replace('localhost:8080', 'localhost:PORT')
            total += 1
            if s1 == s2 and b1 == b2:
                same += 1
                continue
            print(f'DIFF {user or "visitor"} {method} {path} {body or ""}: {s1} vs {s2}')
            if verbose:
                at = next((i for i, (x, y) in enumerate(zip(b1, b2)) if x != y), min(len(b1), len(b2)))
                print('  ref:', b1[max(0, at - 150):at + 300])
                print('  rp: ', b2[max(0, at - 150):at + 300])
    print(f'{same}/{total} equal')


main()
