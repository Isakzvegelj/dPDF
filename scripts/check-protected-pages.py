#!/usr/bin/env python3
"""Generated native-window secondary-password preparation and lifecycle checks.

Uses a private X display or an explicitly approved Windows fixture desktop.
Secrets are generated fixture values in memory/private stdin, never argv/reports.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile


def module(name, filename):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(filename))
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--pdfium', type=Path, required=True)
    parser.add_argument('--qpdf', type=Path, required=True)
    parser.add_argument('--xvfb', default='Xvfb')
    args = parser.parse_args()
    binary, pdfium, qpdf = (str(path.resolve()) for path in (args.binary, args.pdfium, args.qpdf))
    sample, private = module('sample', 'make-sample.py'), module('private', 'private-display.py')
    metadata = module('metadata', 'reproduce-page-metadata.py')
    with tempfile.TemporaryDirectory(prefix='dpdf-protected-pages-') as directory:
        root = Path(directory)
        primary, plain, mutation = (root / name for name in ('primary.pdf', 'secondary.pdf', 'mutation.pdf'))
        primary.write_bytes(sample.make_pdf(10, title='PRIMARY'))
        plain.write_bytes(sample.make_pdf(1, title='AUTHENTICATED SECONDARY'))
        mutation.write_bytes(sample.make_pdf(3, title='MUTATED PATH MUST NOT BE USED'))
        password = '  Žig čšž "$` ' + secrets.token_urlsafe(20) + '  '
        owner = secrets.token_urlsafe(24)

        def run(command, **kwargs):
            return subprocess.run(command, capture_output=True, check=True, timeout=60, **kwargs)

        def encrypted(name, bits=256, user=password, source=plain):
            path = root / name
            job = root / 'private-job.json'
            # Create private mode before any fixture credential is written.
            fd = os.open(job, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
            with os.fdopen(fd, 'w', encoding='utf-8') as stream:
                json.dump({'inputFile': str(source), 'outputFile': str(path), 'encrypt': {
                    'userPassword': user, 'ownerPassword': owner,
                    f'{bits}bit': {'useAes': 'y'} if bits == 128 else {}}}, stream)
            try:
                run([qpdf, '--job-json-file=' + str(job)])
            finally:
                job.unlink()
            return path

        locked = encrypted('protected.pdf')
        second = encrypted('second.pdf')
        different_password = secrets.token_urlsafe(32)
        different = encrypted('different.pdf', user=different_password)
        credentials = [password, different_password, owner]
        legacy = encrypted('aes128.pdf', bits=128)
        empty = encrypted('empty-password.pdf', user='')
        named = root / 'named-link.pdf'
        named.write_bytes(metadata.fixture(sample, 'named-link'))
        protected_named = encrypted('protected-named-link.pdf', source=named)
        oversized = root / 'over-budget.pdf'
        with oversized.open('wb') as stream:
            stream.write(b'%PDF-1.7\n')
            stream.truncate(256 * 1024 * 1024 + 1)
        with private.display(root, args.xvfb) as display_env:
            def streams(path, *, secret=None, mode='--raw-stream-data'):
                command, kwargs = [qpdf], {}
                if secret is not None:
                    command.append('--password-file=-')
                    kwargs['input'] = secret.encode() + b'\n'
                pages = json.loads(run([*command, '--json', '--json-key=pages', str(path)], **kwargs).stdout)['pages']
                return [[run([*command, '--show-object=' + ','.join(ref.split()[:2]),
                              mode, str(path)], **kwargs).stdout for ref in page['contents']]
                        for page in pages]

            original_streams = streams(primary)
            secondary_streams = {}
            decoded_plain = streams(plain, mode='--filtered-stream-data')
            for path, secret in ((locked, password), (second, password), (different, different_password),
                                 (legacy, password), (empty, '')):
                # Creating the encrypted fixture may compress streams. Read the
                # actual selected bytes with qpdf, and also check their decoded content.
                secondary_streams[path] = streams(path, secret=secret)
                assert streams(path, secret=secret, mode='--filtered-stream-data') == decoded_plain
            cases = [('replace', 'unlock', [locked], 1, 10),
                     ('insert', 'unlock', [locked], 1, 11),
                     ('merge', 'unlock', [locked, second], 2, 12),
                     ('merge', 'unlock', [locked, different], 2, 12),
                     ('merge', 'unlock', [legacy], 1, 11),
                     ('merge', 'unlock', [empty], 0, 11),
                     ('merge', 'cancel-first', [locked], 1, None),
                     ('merge', 'cancel-later', [locked, second], 2, None),
                     ('merge', 'close', [locked], 1, None),
                     ('merge', 'shutdown', [locked], 1, None),
                     ('merge', 'queue', [locked], 1, 11),
                     ('merge', 'stale', [locked], 1, 11),
                     ('merge', 'budget', [oversized], 0, None),
                     ('merge', 'destination-alias', [locked], 1, None),
                     ('merge', 'compatibility', [protected_named], 1, None),
                     ('merge', 'alias', [locked], 1, 11)]
            for index, (operation, mode, inputs, prompts, expected_pages) in enumerate(cases):
                case = root / f'case-{index}'
                case.mkdir()
                destination = case / 'existing-destination.pdf'
                destination.write_bytes(sample.make_pdf(2, title='EXISTING OUTPUT'))
                previous = digest(destination)
                sources = {path: digest(path) for path in (primary, plain, *inputs)}
                env = dict(display_env, DPDF_PDFIUM_LIBRARY=pdfium, DPDF_QPDF_BINARY=qpdf,
                           DPDF_DATA_DIR=str(case / 'data'), DPDF_CONFIG_DIR=str(case / 'config'),
                           DPDF_SMOKE_PROTECTED_PAGES=mode, DPDF_SMOKE_PAGE_OPERATION=operation,
                           DPDF_SMOKE_PAGE_INPUTS=json.dumps(list(map(str, inputs))),
                           DPDF_SMOKE_PAGE_DESTINATION=str(destination), DPDF_SMOKE_PAGE_PASSWORD=password,
                           DPDF_SMOKE_PAGE_PASSWORDS=json.dumps([different_password if path == different else password for path in inputs]),
                           DPDF_SMOKE_PAGE_PROMPTS=str(prompts), DPDF_SMOKE_PAGE_MUTATION=str(mutation),
                           DPDF_SMOKE_PAGE_QUEUED=str(second))
                result = subprocess.run([binary, '--smoke-ui', str(primary)], env=env,
                                        capture_output=True, timeout=90)
                transcript = result.stdout + result.stderr
                assert all(value.encode() not in transcript for value in credentials), 'Credential in diagnostics'
                if result.returncode:
                    raise RuntimeError(transcript.decode('utf-8', errors='replace'))
                expected_message = ('metadata refused after authentication' if mode == 'compatibility' else
                                    'destination alias refused' if mode == 'destination-alias' else
                                    'snapshot budget refused' if mode == 'budget' else
                                    'shutdown while awaiting' if mode == 'shutdown' else
                                    'whole operation cancelled' if expected_pages is None else
                                    'authenticated snapshots, wrong retry and publication verified')
                assert expected_message.encode() in transcript, 'Native diagnostic did not complete its assertions'
                for path, before in sources.items():
                    assert digest(path) == (digest(mutation) if mode == 'alias' and path == locked else before), 'Source changed unexpectedly'
                if expected_pages is None:
                    expected_digest = sources[inputs[0]] if mode == 'destination-alias' else previous
                    assert digest(destination) == expected_digest, 'Cancelled/refused operation replaced output'
                else:
                    run([qpdf, '--check', str(destination)])
                    assert int(run([qpdf, '--show-npages', str(destination)]).stdout) == expected_pages
                    assert subprocess.run([qpdf, '--is-encrypted', str(destination)], capture_output=True, timeout=30).returncode == 2
                    actual = streams(destination)
                    untouched = 9 if operation == 'replace' else 10
                    expected_secondary = [page for path in inputs for page in secondary_streams[path]]
                    assert actual[:untouched] == original_streams[:untouched], 'Untouched primary stream changed'
                    assert actual[untouched:] == expected_secondary, 'Authenticated secondary stream changed'
                for folder in (case / 'data', case / 'config'):
                    for path in folder.rglob('*'):
                        if path.is_file():
                            data = path.read_bytes()
                            assert all(value.encode() not in data for value in credentials), 'Credential persisted in fixture state'
                print(f'PASS: protected secondary {operation}/{mode}, prompts={prompts}, original/destination safety', flush=True)


if __name__ == '__main__':
    main()
