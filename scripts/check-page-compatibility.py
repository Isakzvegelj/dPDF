#!/usr/bin/env python3
"""Generated retained-link and catalog-attachment refusals; not general PDF compatibility acceptance."""
import argparse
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
    refused = {('named-link', 'replace'), ('named-link', 'merge'), ('named-link', 'extract'),
               ('direct-link', 'replace'), ('direct-link', 'extract'),
               ('attachment', 'merge'), ('attachment', 'extract')}
    with tempfile.TemporaryDirectory(prefix='dpdf-page-compatibility-') as directory:
        root = Path(directory)
        clean = root / 'clean.pdf'
        clean.write_bytes(sample.make_pdf(1))
        clean_hash = corpus.digest(clean)
        env = dict(os.environ, DPDF_PDFIUM_LIBRARY=pdfium, DPDF_QPDF_BINARY=qpdf,
                   DPDF_DATA_DIR=str(root / 'data'), DPDF_CONFIG_DIR=str(root / 'config'))
        for kind in ('named-link', 'direct-link', 'annotation', 'labels', 'form', 'attachment'):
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
                if (kind, operation) in refused:
                    assert result.returncode != 0 and b'cannot preserve' in result.stderr, 'Missing clear compatibility refusal'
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
                    assert metadata['links'][0]['target_page'] == (1 if operation == 'reorder' else 3)
                if kind == 'annotation':
                    assert metadata['annotations'] == ['/Text']
                if kind == 'form':
                    assert metadata['form_fields'] == 1 and metadata['annotations'] == ['/Widget']
                if kind == 'labels':
                    assert metadata['labels'], 'Lost generated page labels'
                if kind == 'attachment':
                    assert metadata['attachments'] == ['fixture.txt']
                    payload = subprocess.check_output([qpdf, '--show-attachment=fixture.txt', str(destination)], timeout=30)
                    assert payload == b'hello', 'Attachment content changed'
                print(f'PASS: generated {kind}/{operation} supported path preserves checked metadata', flush=True)


if __name__ == '__main__':
    main()
