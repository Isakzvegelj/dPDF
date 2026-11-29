#!/usr/bin/env python3
"""Generated retained-link and catalog-attachment refusals; not general PDF compatibility acceptance."""
import argparse
import hashlib
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile


def module(name, filename):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(filename))
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--pdfium', type=Path, required=True)
    parser.add_argument('--qpdf', type=Path, required=True)
    args = parser.parse_args()
    binary, pdfium, qpdf = (str(path.resolve()) for path in (args.binary, args.pdfium, args.qpdf))
    corpus = module('metadata_corpus', 'reproduce-page-metadata.py')
    sample = module('sample', 'make-sample.py')
    refused = {('named-link', 'merge'), ('named-link', 'extract'), ('direct-link', 'extract'),
               ('attachment', 'merge'), ('attachment', 'extract'),
               ('associated-file', 'merge'), ('associated-file', 'extract')}
    roman, decimal = {'/S': '/r', '/St': 1}, {'/S': '/D', '/St': 10}
    retained_labels = {'replace': [(0, roman), (1, decimal)], 'insert': [(0, roman), (2, decimal)],
                       'merge': [(1, roman), (2, decimal)], 'extract': [(0, roman)],
                       'reorder': [(0, decimal), (1, roman)]}
    with tempfile.TemporaryDirectory(prefix='dpdf-page-compatibility-') as directory:
        root = Path(directory)
        clean = root / 'clean.pdf'
        clean.write_bytes(sample.make_pdf(1))
        clean_hash = corpus.digest(clean)
        env = dict(os.environ, DPDF_PDFIUM_LIBRARY=pdfium, DPDF_QPDF_BINARY=qpdf,
                   DPDF_DATA_DIR=str(root / 'data'), DPDF_CONFIG_DIR=str(root / 'config'))
        for kind in ('named-link', 'direct-link', 'annotation', 'labels', 'form', 'attachment', 'associated-file', 'xfa'):
            path = root / (kind + '.pdf')
            path.write_bytes(corpus.fixture(sample, kind))
            source_hash = corpus.digest(path)
            subprocess.run([qpdf, '--check', str(path)], capture_output=True, check=True, timeout=30)
            for operation, selected in (('replace', '2'), ('insert', '2'), ('merge', ''),
                                        ('extract', '1'), ('reorder', '2,1')):
                destination = root / 'existing-output.pdf'
                destination.write_bytes(sample.make_pdf(1))
                previous = corpus.digest(destination)
                primary = clean if operation == 'merge' else path
                additional = [path] if operation == 'merge' else [clean] if operation in ('replace', 'insert') else []
                result = subprocess.run([binary, '--assemble', operation, str(primary), str(destination),
                                         selected, '', *map(str, additional)],
                                        env=env, capture_output=True, timeout=90)
                assert corpus.digest(path) == source_hash and corpus.digest(clean) == clean_hash, 'Source changed'
                if kind == 'xfa' or (kind, operation) in refused:
                    assert result.returncode != 0 and b'cannot preserve' in result.stderr, 'Missing clear compatibility refusal'
                    if kind == 'xfa':
                        assert b'cannot preserve XFA' in result.stderr
                    assert corpus.digest(destination) == previous, 'Refused edit replaced existing output'
                    print(f'PASS: clear {kind}/{operation} refusal preserves sources/output', flush=True)
                    continue
                if result.returncode:
                    raise RuntimeError(result.stderr.decode(errors='replace'))
                subprocess.run([qpdf, '--check', str(destination)], capture_output=True, check=True, timeout=30)
                metadata = corpus.inspect(qpdf, destination)
                assert metadata['pages'] == {'replace': 2, 'insert': 3, 'merge': 3, 'extract': 1, 'reorder': 2}[operation]
                assert all(link['target_is_output_page'] for link in metadata['links']), 'Published unresolved page link'
                if kind in ('named-link', 'direct-link'):
                    assert len(metadata['links']) == 1
                    target_page = {'replace': 2, 'insert': 3, 'merge': 3, 'reorder': 1}[operation]
                    assert metadata['links'][0]['target_page'] == target_page
                retained_page = 2 if operation in ('merge', 'reorder') else 1
                if kind == 'annotation':
                    assert metadata['annotations'] == ['/Text']
                    assert metadata['notes'] == [{'page': retained_page, 'contents': 'u:Generated review note',
                                                   'rect': [0, 0, 50, 50]}]
                if kind == 'form':
                    assert metadata['form_fields'] == 1 and metadata['annotations'] == ['/Widget']
                    assert metadata['field_values'] == [{'pageposfrom1': retained_page, 'fullname': 'GeneratedField',
                                                          'fieldtype': '/Tx', 'value': 'u:GeneratedValue'}]
                if kind == 'labels':
                    for index, label in retained_labels[operation]:
                        actual = metadata['page_labels'][index]
                        if actual is not None:
                            actual = {'/St': 1, **actual}
                        assert actual == label, 'Retained label changed'
                if kind == 'attachment':
                    assert metadata['attachments'] == ['fixture.txt']
                    payload = subprocess.check_output([qpdf, '--show-attachment=fixture.txt', str(destination)], timeout=30)
                    assert payload == b'hello', 'Attachment content changed'
                if kind == 'associated-file':
                    assert not metadata['attachments']
                    assert metadata['associated_files'] == [{
                        'filename': 'u:fixture.dat', 'relationship': '/Data',
                        'sha256': hashlib.sha256(b'hello\x00\xff').hexdigest(),
                    }]
                print(f'PASS: generated {kind}/{operation} supported path preserves checked metadata', flush=True)

        labeled = root / 'labels.pdf'
        relabeled = root / 'ordinary number after replacement.pdf'
        subprocess.run([binary, '--assemble', 'replace', str(clean), str(relabeled), '1', '2', str(labeled)],
                       env=env, capture_output=True, check=True, timeout=90)
        ordinary = corpus.inspect(qpdf, relabeled)['page_labels'][0]
        assert ordinary is None or {'/St': 1, **ordinary} == {'/S': '/D', '/St': 1}, ordinary
        print('PASS: replacement source labels do not change the primary document’s default page number', flush=True)

        associated = root / 'associated-file.pdf'
        sentinel = root / 'existing-output.pdf'
        sentinel.write_bytes(sample.make_pdf(1))
        before = {path: corpus.digest(path) for path in (clean, associated, sentinel)}
        for operation in ('replace', 'insert'):
            result = subprocess.run([binary, '--assemble', operation, str(clean), str(sentinel), '1', '1',
                                     str(associated)], env=env, capture_output=True, timeout=90)
            assert result.returncode != 0 and b'associated files' in result.stderr, result.stderr
            assert all(corpus.digest(path) == digest for path, digest in before.items())
            print(f'PASS: secondary catalog associated file refuses {operation} and preserves existing output', flush=True)

        primary, secondary, destination = (root / name for name in ('primary-names.pdf', 'secondary-names.pdf', 'target.pdf'))
        primary.write_bytes(corpus.fixture(sample, 'named-link'))
        secondary.write_bytes(corpus.fixture(sample, 'named-link'))
        destination.write_bytes(sample.make_pdf(1))
        before = {path: corpus.digest(path) for path in (primary, secondary, destination)}
        result = subprocess.run([binary, '--assemble', 'merge', str(primary), str(destination), '', '', str(secondary)],
                                env=env, capture_output=True, timeout=90)
        assert result.returncode != 0 and b'Named page link requires its source catalog' in result.stderr, (
            'A secondary link reused a name from the primary catalog')
        assert all(corpus.digest(path) == digest for path, digest in before.items()), 'Refused merge changed an input/output'
        print('PASS: a same-name destination in the primary catalog cannot redirect a secondary page link', flush=True)


if __name__ == '__main__':
    main()
