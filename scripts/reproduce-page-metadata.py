#!/usr/bin/env python3
"""Record generated page-assembly metadata behavior, separately from structural validity.

Baseline observations only; this does not qualify metadata preservation or a viewer.
Supply the commit of a source-verified executable and retain its identity receipt.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def fixture(sample, kind):
    catalog, annotations, extra = b'', [b'', b''], []
    if kind == 'named-link':
        catalog = b'/Names << /Dests << /Names [(target) [4 0 R /Fit]] >> >>'
        annotations[0] = b'/Annots [7 0 R]'
        extra = [b'<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /Dest (target) >>']
    elif kind == 'direct-link':
        annotations[0] = b'/Annots [7 0 R]'
        extra = [b'<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /Dest [4 0 R /Fit] >>']
    elif kind == 'annotation':
        annotations[0] = b'/Annots [7 0 R]'
        extra = [b'<< /Type /Annot /Subtype /Text /Rect [0 0 50 50] /Contents (Generated review note) >>']
    elif kind == 'labels':
        catalog = b'/PageLabels << /Nums [0 << /S /r >> 1 << /S /D /St 10 >>] >>'
    elif kind == 'form':
        catalog = b'/AcroForm << /Fields [7 0 R] /NeedAppearances true >>'
        annotations[0] = b'/Annots [7 0 R]'
        extra = [b'<< /Type /Annot /Subtype /Widget /FT /Tx /T (GeneratedField) '
                 b'/V (GeneratedValue) /Rect [0 0 50 50] /P 3 0 R >>']
    elif kind == 'xfa':
        catalog = b'/AcroForm 7 0 R'
        packet = (b'<xdp:xdp xmlns:xdp="http://ns.adobe.com/xdp/">'
                  b'<xfa:datasets xmlns:xfa="http://www.xfa.org/schema/xfa-data/1.0/">'
                  b'<xfa:data><generated>fixture</generated></xfa:data></xfa:datasets></xdp:xdp>')
        extra = [b'<< /Fields [] /XFA 8 0 R >>',
                 b'<< /Length ' + str(len(packet)).encode() + b' >>\nstream\n' + packet + b'\nendstream']
    elif kind == 'attachment':
        catalog = b'/Names << /EmbeddedFiles << /Names [(fixture.txt) 7 0 R] >> >>'
        extra = [b'<< /Type /Filespec /F (fixture.txt) /UF (fixture.txt) /EF << /F 8 0 R >> >>',
                 b'<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream']
    elif kind == 'associated-file':
        catalog = b'/Version /2.0 /AF 9 0 R'
        extra = [
            b'<< /Type /Filespec /F (fixture.dat) /UF (fixture.dat) /AFRelationship /Data /EF << /F 8 0 R >> >>',
            b'<< /Type /EmbeddedFile /Subtype /application#2Foctet-stream /Length 7 >>\nstream\nhello\x00\xff\nendstream',
            b'[7 0 R]',
        ]
    else:
        raise ValueError('Unknown generated feature')
    objects = [b'<< /Type /Catalog /Pages 2 0 R ' + catalog + b' >>',
               b'<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>']
    for index in range(2):
        objects.append(b'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] '
                       b'/Resources << >> /Contents ' + str(5 + index).encode() +
                       b' 0 R ' + annotations[index] + b' >>')
    objects += [b'<< /Length 0 >>\nstream\nendstream'] * 2
    return sample.write_pdf(objects + extra)


def inspect(qpdf, path):
    result = subprocess.run([qpdf, '--json', '--json-stream-data=none', str(path)],
                            check=True, capture_output=True, timeout=30)
    data = json.loads(result.stdout)
    objects = data['qpdf'][1]

    def resolve(value):
        for _ in range(16):
            if isinstance(value, str) and 'obj:' + value in objects:
                value = objects['obj:' + value].get('value', {})
            else:
                return value
        raise ValueError('Generated graph exceeded reference-depth limit')

    catalog = resolve(objects['trailer']['value']['/Root'])
    pages = [page['object'] for page in data['pages']]
    names = resolve(catalog.get('/Names', {}))
    destinations = resolve(names.get('/Dests', {})).get('/Names', [])
    named = dict(zip(destinations[::2], destinations[1::2]))
    links, annotations, notes = [], [], []
    for index, page in enumerate(data['pages'], 1):
        for annotation in resolve(resolve(page['object']).get('/Annots', [])):
            record = resolve(annotation)
            annotations.append(record.get('/Subtype'))
            if record.get('/Subtype') == '/Text':
                notes.append({'page': index, 'contents': record.get('/Contents'), 'rect': record.get('/Rect')})
            if record.get('/Subtype') != '/Link':
                continue
            target = resolve(record.get('/Dest', record.get('/A', {})))
            if isinstance(target, str):
                target = named.get(target)
            if isinstance(target, dict):
                target = resolve(target.get('/D'))
            valid = isinstance(target, list) and bool(target) and target[0] in pages
            links.append({'target_is_output_page': bool(valid),
                          'target_page': pages.index(target[0]) + 1 if valid else None})
    fields = data.get('acroform', {}).get('fields', [])
    associated = []
    for reference in resolve(catalog.get('/AF', [])):
        filespec = resolve(reference)
        stream = resolve(filespec['/EF'])['/F']
        number, generation, _ = stream.split()
        payload = subprocess.check_output(
            [qpdf, f'--show-object={number},{generation}', '--filtered-stream-data', str(path)], timeout=30)
        associated.append({'filename': resolve(filespec['/UF']),
                           'relationship': resolve(filespec['/AFRelationship']),
                           'sha256': hashlib.sha256(payload).hexdigest()})
    return {'pages': len(pages), 'links': links, 'annotations': annotations, 'notes': notes,
            'labels': data.get('pagelabels'), 'page_labels': [page.get('label') for page in data['pages']],
            'form_fields': len(fields), 'field_values': [
                {key: field[key] for key in ('pageposfrom1', 'fullname', 'fieldtype', 'value')} for field in fields],
            'attachments': sorted(data.get('attachments', {})), 'associated_files': associated,
            'named_destination_count': len(named),
            'xfa': '/XFA' in resolve(catalog.get('/AcroForm', {}))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--pdfium', type=Path, required=True)
    parser.add_argument('--qpdf', type=Path, required=True)
    parser.add_argument('--source-commit', required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    binary, pdfium, qpdf = (path.resolve() for path in (args.binary, args.pdfium, args.qpdf))
    qpdf_command = str(qpdf)
    spec = importlib.util.spec_from_file_location('sample', Path(__file__).with_name('make-sample.py'))
    sample = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sample)
    report = {'scope': 'generated_page_metadata_baseline_only',
              'recorded_at': datetime.now(timezone.utc).isoformat(),
              'source_sha': args.source_commit, 'binary_sha256': digest(binary),
              'pdfium_sha256': digest(pdfium), 'qpdf_sha256': digest(qpdf), 'cases': []}
    with tempfile.TemporaryDirectory(prefix='dpdf-metadata-baseline-') as folder:
        root = Path(folder)
        clean = root / 'clean.pdf'
        clean.write_bytes(sample.make_pdf(1))
        clean_digest = digest(clean)
        env = dict(os.environ, DPDF_PDFIUM_LIBRARY=str(pdfium), DPDF_QPDF_BINARY=qpdf_command,
                   DPDF_DATA_DIR=str(root / 'data'), DPDF_CONFIG_DIR=str(root / 'config'))
        for kind in ('named-link', 'direct-link', 'annotation', 'labels', 'form', 'attachment', 'associated-file', 'xfa'):
            path = root / (kind + '.pdf')
            path.write_bytes(fixture(sample, kind))
            before, original = inspect(qpdf_command, path), digest(path)
            checked = subprocess.run([qpdf_command, '--check', str(path)], capture_output=True, timeout=30)
            if checked.returncode:
                raise RuntimeError(f'Generated {kind} fixture failed structural validation')
            for operation, pages in (('replace', '2'), ('insert', '2'), ('merge', ''),
                                     ('extract', '1'), ('reorder', '2,1')):
                destination = root / 'out.pdf'
                destination.write_bytes(sample.make_pdf(1))
                output_before = digest(destination)
                if operation == 'merge':
                    primary, extra = clean, [path]
                else:
                    primary, extra = path, [clean] if operation in ('replace', 'insert') else []
                result = subprocess.run([str(binary), '--assemble', operation, str(primary),
                                         str(destination), pages, '', *map(str, extra)],
                                        env=env, capture_output=True, timeout=60)
                preserved = digest(path) == original and digest(clean) == clean_digest
                assert preserved, 'Page assembly altered a generated source'
                case = {'feature': kind, 'operation': operation, 'input': before,
                        'exit_code': result.returncode, 'source_preserved': preserved}
                if result.returncode == 0:
                    case['output'] = inspect(qpdf_command, destination)
                    case['qpdf_check_exit'] = subprocess.run(
                        [qpdf_command, '--check', str(destination)], capture_output=True, timeout=30).returncode
                else:
                    assert digest(destination) == output_before, 'Failed assembly replaced output'
                    case.update(error=result.stderr.decode(errors='replace').replace(str(root), '<fixture>').strip(),
                                destination_preserved=True)
                report['cases'].append(case)
    report['status'] = 'BASELINE_RECORDED_NOT_FEATURE_ACCEPTANCE'
    args.output.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    for case in report['cases']:
        print(case['feature'], case['operation'], case.get('output', case.get('error')))


if __name__ == '__main__':
    main()
