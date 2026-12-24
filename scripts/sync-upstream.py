#!/usr/bin/env python3
"""Reporte dans frontend/ les changements client du dépôt principal PeerVox.

Fusion à trois, fichier par fichier : base = commit noté dans frontend/UPSTREAM,
« theirs » = la référence demandée (défaut : upstream/main). Les renommages
propres au client sont appliqués aux deux versions amont avant la fusion, pour
qu'ils ne produisent pas de conflit.

    git remote add upstream git@github.com:PeerVox/PeerVox.git   # une fois
    git fetch upstream
    python3 scripts/sync-upstream.py [--dry-run] [REF]

Les conflits restent dans les fichiers avec les marqueurs habituels. Rien n'est
committé.
"""
import os
import re
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MARKER = os.path.join(ROOT, 'frontend', 'UPSTREAM')
PREFIXES = {'packages/web/': 'frontend/', 'packages/shared/': 'frontend/shared/'}
# Générés ou propres au client : à reporter à la main.
MANUAL = {'frontend/package.json', 'frontend/shared/package.json'}

RENAMES = [
    (r'@backspace/', '@peervox/'),
    (r'BackspaceApiClient', 'PeerVoxApiClient'),
    (r'BackspaceElectronAPI', 'PeerVoxElectronAPI'),
    (r'BackspaceMark', 'PeerVoxMark'),
    (r'MobileBackspaceScreen', 'MobilePeerVoxScreen'),
    (r'isBackspaceDeepLink', 'isPeerVoxDeepLink'),
    (r'\b(window|w)(\??)\.backspace\b(?![-.]?(test|example|com|thelasky))', r'\1\2.peervox'),
    (r"Window\['backspace'\]", "Window['peervox']"),
    (r'backspace://(window-maximized|notification-click|keybind-action|session-restored|'
     r'session-restore-unavailable|session-ready|session-event)', r'peervox://\1'),
]


def git(*args, check=True):
    return subprocess.run(['git', '-C', ROOT, *args], capture_output=True, check=check)


def blob(rev, path):
    result = git('show', f'{rev}:{path}', check=False)
    if result.returncode:
        return None
    try:
        text = result.stdout.decode('utf-8')
    except UnicodeDecodeError:
        return result.stdout
    for pattern, replacement in RENAMES:
        text = re.sub(pattern, replacement, text)
    return text.encode('utf-8')


def local(path):
    full = os.path.join(ROOT, path)
    if not os.path.isfile(full):
        return None
    with open(full, 'rb') as handle:
        return handle.read()


def merge(ours, base, theirs):
    with tempfile.TemporaryDirectory() as tmp:
        names = []
        for name, content in (('client', ours), ('base', base), ('amont', theirs)):
            names.append(os.path.join(tmp, name))
            with open(names[-1], 'wb') as handle:
                handle.write(content)
        result = subprocess.run(
            ['git', 'merge-file', '-p', '-L', 'client', '-L', 'base', '-L', 'amont', *names],
            capture_output=True,
        )
        if result.returncode < 0 or result.returncode > 127:
            return ours, False  # fichier binaire : on garde le nôtre
        return result.stdout, result.returncode == 0


def main():
    args = [a for a in sys.argv[1:] if a != '--dry-run']
    dry_run = '--dry-run' in sys.argv
    ref = args[0] if args else 'upstream/main'
    with open(MARKER) as handle:
        base_rev = handle.read().split()[0]
    target = git('rev-parse', f'{ref}^{{commit}}').stdout.decode().strip()
    changed = git('diff', '--name-only', '--no-renames', base_rev, target,
                  '--', *PREFIXES).stdout.decode().splitlines()

    report = {}
    for source in changed:
        prefix = next(p for p in PREFIXES if source.startswith(p))
        path = PREFIXES[prefix] + source[len(prefix):].replace('BackspaceMark', 'PeerVoxMark')
        ours, base, theirs = local(path), blob(base_rev, source), blob(target, source)
        write = None
        if ours == theirs:
            status = 'déjà à jour'
        elif path in MANUAL:
            status = 'à reporter à la main'
        elif ours == base:
            status, write = ('supprimé' if theirs is None else 'repris'), (theirs,)
        elif theirs is None:
            status = 'conflit : supprimé en amont, modifié chez nous'
        elif ours is None:
            status = 'conflit : modifié en amont, absent chez nous'
        else:
            content, clean = merge(ours, base or b'', theirs)
            status, write = ('fusionné' if clean else 'conflit : marqueurs à résoudre'), (content,)
        report.setdefault(status, []).append(path)
        if write and not dry_run:
            full = os.path.join(ROOT, path)
            if write[0] is None:
                os.remove(full)
            else:
                os.makedirs(os.path.dirname(full), exist_ok=True)
                with open(full, 'wb') as handle:
                    handle.write(write[0])

    for status, paths in sorted(report.items()):
        print(f'{status} : {len(paths)}')
        if status.startswith(('conflit', 'à reporter')):
            for path in paths:
                print(f'    {path}')
    if not dry_run:
        with open(MARKER, 'w') as handle:
            handle.write(f'{target}\n')


if __name__ == '__main__':
    main()
