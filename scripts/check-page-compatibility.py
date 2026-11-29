#!/usr/bin/env python3
"""Check generated page-edit metadata preservation and clear refusals."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile


def module(name, filename):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(filename))
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def layered_pdf(sample, hidden=6, alternate=False, rotation=0, cropped=False, unit=1, inherited_boxes=False):
    content = (b'q /OC /First BDC 0 0 1 rg 30 40 60 70 re f EMC '
               b'/OC /Second BDC 1 0 0 rg 150 40 60 70 re f EMC Q\n')
    alternate_config = ' /Configs [<< /Name (Alternate view) /OFF [5 0 R] >>]' if alternate else ''
    boxes = f'/MediaBox [0 0 300 200] /Rotate {rotation}'
    if cropped:
        boxes += ' /CropBox [10 10 280 190]'
    parent_boxes = boxes if inherited_boxes else ''
    page_boxes = '' if inherited_boxes else boxes
    page_boxes += f' /UserUnit {unit}'
    if cropped:
        page_boxes += ' /TrimBox [12 14 275 186]'
    return sample.write_pdf([
        b'<< /Type /Catalog /Pages 2 0 R /OCProperties 8 0 R >>',
        (f'<< /Type /Pages /Count 2 /Kids [3 0 R 7 0 R] {parent_boxes} '
         '/Resources << /Properties << /First 5 0 R /Second 6 0 R >> >> >>').encode(),
        f'<< /Type /Page /Parent 2 0 R {page_boxes} /Contents 4 0 R >>'.encode(),
        b'<< /Length %d >>\nstream\n%sendstream' % (len(content), content),
        b'<< /Type /OCG /Name (First layer) >>',
        b'<< /Type /OCG /Name (Second layer) >>',
        f'<< /Type /Page /Parent 2 0 R {page_boxes} /Contents 4 0 R >>'.encode(),
        (f'<< /OCGs [5 0 R 6 0 R] /D << /Order [5 0 R [6 0 R]] /OFF [{hidden} 0 R] '
         f'/Locked [{hidden} 0 R] /RBGroups [[5 0 R 6 0 R]] >>{alternate_config} >>').encode(),
    ])


def check_layers(binary, qpdf, env, root, sample, clean):
    layered, different, alternate, compressed = (root / name for name in (
        'layers.pdf', 'opposite layers.pdf', 'alternate layers.pdf', 'compressed layers.pdf'))
    layered.write_bytes(layered_pdf(sample))
    different.write_bytes(layered_pdf(sample, hidden=5))
    alternate.write_bytes(layered_pdf(sample, alternate=True))
    subprocess.run([qpdf, str(layered), '--object-streams=generate', str(compressed)],
                   capture_output=True, check=True, timeout=30)
    before = {path: path.read_bytes() for path in (layered, different, alternate, compressed, clean)}

    def verify(path, page, hidden):
        ppm = root / 'layer-frame.ppm'
        subprocess.run([binary, '--render-page', str(path), str(page), str(ppm), '300'],
                       env=env, capture_output=True, check=True, timeout=30)
        magic, dimensions, maximum, image = ppm.read_bytes().split(b'\n', 3)
        assert (magic, dimensions, maximum) == (b'P6', b'300 200', b'255')
        left, right = (tuple(image[(120 * 300 + x) * 3: (120 * 300 + x) * 3 + 3]) for x in (50, 170))
        white = (255, 255, 255)
        assert (left, right) == ((white, (255, 0, 0)) if hidden == 5 else ((0, 0, 255), white)), (path, page, left, right)

    def assembly(name, primary, pages='', selected='', secondary=None):
        output = root / f'layers {name}.pdf'
        args = [binary, '--assemble', name, str(primary), str(output), pages, selected]
        if secondary:
            args.append(str(secondary))
        result = subprocess.run(args, env=env, capture_output=True, timeout=90)
        assert result.returncode == 0, result.stderr
        subprocess.run([qpdf, '--check', str(output)], capture_output=True, check=True, timeout=30)
        data = json.loads(subprocess.check_output([qpdf, '--json', str(output)], timeout=30))
        objects = data['qpdf'][1]
        def resolve(value):
            return objects['obj:' + value]['value'] if isinstance(value, str) else value
        props = resolve(resolve(objects['trailer']['value']['/Root'])['/OCProperties'])
        for page in data['pages']:
            assert not any(key.startswith('/dPDFOptionalContent') for key in resolve(page['object']))
        return output, resolve(props['/OCGs']), resolve(props.get('/Configs')), resolve(props['/D'])

    verify(layered, 1, 6)
    verify(different, 1, 5)
    inserted, groups, _, _ = assembly('insert', clean, '2', '1', compressed)
    assert len(groups) == 2
    verify(inserted, 2, 6)
    replaced, groups, _, _ = assembly('replace', clean, '1', '2', layered)
    assert len(groups) == 2
    verify(replaced, 1, 6)
    extracted, groups, configs, _ = assembly('extract', alternate, '2')
    assert len(groups) == 2 and len(configs) == 1
    verify(extracted, 1, 6)
    reordered, groups, configs, _ = assembly('reorder', alternate, '2,1')
    assert len(groups) == 2 and len(configs) == 1
    verify(reordered, 2, 6)
    merged, groups, _, defaults = assembly('merge', layered, secondary=different)
    assert len(set(groups)) == 4
    assert len(defaults['/OFF']) == len(defaults['/Locked']) == len(defaults['/RBGroups']) == 2
    assert len(defaults['/Order']) == 4
    verify(merged, 1, 6)
    verify(merged, 3, 5)
    print('PASS: insert, replace, extract, reorder and merge keep the visibility of PDF layers', flush=True)

    existing = root / 'existing layered output.pdf'
    existing.write_bytes(clean.read_bytes())
    sentinel = existing.read_bytes()
    result = subprocess.run([binary, '--assemble', 'merge', str(layered), str(existing), '', '', str(alternate)],
                            env=env, capture_output=True, timeout=90)
    assert result.returncode and b'alternate configurations' in result.stderr, result.stderr
    assert existing.read_bytes() == sentinel
    assert all(path.read_bytes() == contents for path, contents in before.items())
    print('PASS: incompatible layered merge preserves both inputs and the existing output', flush=True)


def calculated_form(sample):
    widget = '/Type /Annot /Subtype /Widget /FT /Tx /F 4'
    subtotal = r'event.value = Number\(this.getField\("FixtureQuantity"\).value\) * 10;'
    total = b'event.value = Number(this.getField("FixtureSubtotal").value) + 5;'
    return sample.write_pdf([
        b'<< /Type /Catalog /Pages 2 0 R /AcroForm 11 0 R >>',
        b'<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>',
        b'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Resources << >> /Contents 5 0 R /Annots [8 0 R] >>',
        b'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Resources << >> /Contents 6 0 R /Annots [9 0 R 13 0 R] >>',
        b'<< /Length 0 >>\nstream\nendstream',
        b'<< /Length 0 >>\nstream\nendstream',
        b'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
        f'<< {widget} /T (FixtureQuantity) /V (2) /P 3 0 R /Rect [36 180 260 203] >>'.encode(),
        (f'<< {widget} /T (FixtureSubtotal) /V (20) /P 4 0 R /Rect [36 140 260 163] '
         f'/AA << /C << /S /JavaScript /JS ({subtotal}) >> >> >>').encode(),
        (b'<< /FT /Tx /T (FixtureTotal) /V (25) /Kids [13 0 R] '
         b'/AA << /C << /S /JavaScript /JS 12 0 R >> >> >>'),
        (b'<< /Fields [8 0 R 9 0 R 10 0 R] /CO [9 0 R 10 0 R] '
         b'/DA (/Face 12 Tf 0 g) /DR << /Font << /Face 7 0 R >> >> /NeedAppearances true >>'),
        b'<< /Length %d >>\nstream\n%s\nendstream' % (len(total), total),
        b'<< /Type /Annot /Subtype /Widget /Rect [36 100 260 123] /F 4 /P 4 0 R /Parent 10 0 R >>',
    ])


def inspect_calculations(qpdf, pdf):
    data = json.loads(subprocess.check_output(
        [qpdf, '--json', '--json-stream-data=none', str(pdf)], timeout=30))
    objects = data['qpdf'][1]

    def resolve(value):
        return objects['obj:' + value]['value'] if isinstance(value, str) else value

    catalog = resolve(objects['trailer']['value']['/Root'])
    form = resolve(catalog['/AcroForm'])
    fields = {}
    for field in data['acroform']['fields']:
        reference = field['object']
        while reference:
            fields[reference] = field
            reference = resolve(reference).get('/Parent')

    def calculation_script(ref):
        script = resolve(ref)['/AA']['/C']['/JS']
        if script.startswith(('u:', 'b:')):
            return script
        number, generation, _ = script.split()
        return subprocess.check_output(
            [qpdf, f'--show-object={number},{generation}', '--filtered-stream-data', str(pdf)], timeout=30)

    order = [(fields[ref]['fullname'], calculation_script(ref)) for ref in resolve(form['/CO'])]
    pages = {field['fullname']: field['pageposfrom1'] for field in fields.values()}
    return order, pages


def check_calculated_forms(binary, qpdf, env, root, sample, corpus, clean):
    raw = root / 'calculated raw.pdf'
    raw.write_bytes(calculated_form(sample))
    source = root / 'calculated compressed.pdf'
    subprocess.run([qpdf, '--object-streams=generate', str(raw), str(source)],
                   capture_output=True, check=True, timeout=30)
    order, original_pages = inspect_calculations(qpdf, source)
    assert [name for name, _ in order] == ['FixtureSubtotal', 'FixtureTotal']
    assert original_pages == {'FixtureQuantity': 1, 'FixtureSubtotal': 2, 'FixtureTotal': 2}
    originals = {file: corpus.digest(file) for file in (raw, source, clean)}
    destination = root / 'calculation candidate.pdf'
    cases = [
        ('merge', clean, '', '', [source], [2, 3, 3]),
        ('insert', clean, '1', '1,2', [source], [1, 2, 2]),
        ('reorder', source, '2,1', '', [], [2, 1, 1]),
        ('extract', source, '1,2', '', [], [1, 2, 2]),
        ('extract', source, '2', '', [], None),
        ('merge', source, '', '', [raw], None),
    ]
    for operation, primary, selection, input_pages, additional, pages in cases:
        sentinel = sample.make_pdf(1)
        destination.write_bytes(sentinel)
        result = subprocess.run([binary, '--assemble', operation, str(primary), str(destination),
                                 selection, input_pages, *map(str, additional)],
                                env=env, capture_output=True, timeout=90)
        assert all(corpus.digest(file) == digest for file, digest in originals.items()), 'Source changed'
        if pages is None:
            assert result.returncode != 0 and b'cannot preserve form calculations' in result.stderr, result.stderr
            assert destination.read_bytes() == sentinel, 'Refused form edit replaced existing output'
            print(f'PASS: incompatible calculated form {operation} preserves sources/output', flush=True)
            continue
        if result.returncode:
            raise RuntimeError(result.stderr.decode(errors='replace'))
        subprocess.run([qpdf, '--check', str(destination)], capture_output=True, check=True, timeout=30)
        actual_order, assignments = inspect_calculations(qpdf, destination)
        assert actual_order == order
        assert [assignments[name] for name in original_pages] == pages
        print(f'PASS: calculated form {operation} retains field pages, actions and calculation order', flush=True)
    check_calculations_with_review(binary, qpdf, env, root, clean, source, order, original_pages, corpus)


def check_calculations_with_review(binary, qpdf, env, root, clean, calculated, order, field_pages, corpus):
    def run(*args):
        result = subprocess.run([binary, *map(str, args)], env=env, capture_output=True, timeout=90)
        if result.returncode:
            raise RuntimeError(result.stderr.decode(errors='replace'))
        return result.stdout

    recipe = root / 'review-calculations.json'
    model = dict(schema_version=2, workspace='abca0123-abca-4123-8123-abca01230123',
                 revisions=[dict(id=1, label='Imported form review')], current=1, visible=True, filter='all',
                 remarks=[dict(id=1, page=0, revision=1, kind='note',
                               bounds=dict(x=.76, y=.12, width=.04, height=.04), text='Check the subtotal')])
    recipe.write_text(json.dumps(model), encoding='utf-8')
    originals = {path: corpus.digest(path) for path in (clean, calculated)}
    reviewed = root / 'primary with review.pdf'
    run('--review', 'export', clean, reviewed, recipe, 'visible')
    originals[reviewed] = corpus.digest(reviewed)
    inserted = root / 'form inserted before review.pdf'
    run('--assemble', 'insert', reviewed, inserted, '1', '1,2', calculated)
    assert inspect_calculations(qpdf, inserted) == (order, field_pages)
    retained = json.loads(run('--review', 'inspect', inserted))
    assert retained['workspace'] == model['workspace'] and retained['revisions'] == model['revisions']
    [remark] = retained['remarks']
    assert remark['page'] == 2 and remark['text'] == 'Check the subtotal'
    originals[inserted] = corpus.digest(inserted)
    remark['text'] = 'Subtotal calculation verified'
    recipe.write_text(json.dumps(retained), encoding='utf-8')
    for mode in ('visible', 'clean'):
        output = root / f'calculated-and-reviewed-{mode}.pdf'
        run('--review', 'export', inserted, output, recipe, mode)
        subprocess.run([qpdf, '--check', str(output)], capture_output=True, check=True, timeout=30)
        assert inspect_calculations(qpdf, output) == (order, field_pages)
        final = json.loads(run('--review', 'inspect', output))
        if mode == 'clean':
            assert final is None
        else:
            [note] = final['remarks']
            assert note['page'] == 2 and note['text'] == remark['text']
    assert all(corpus.digest(path) == digest for path, digest in originals.items())
    print('PASS: calculated form import, remapped note, and visible and clean review exports', flush=True)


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
        check_calculated_forms(binary, qpdf, env, root, sample, corpus, clean)
        check_layers(binary, qpdf, env, root, sample, clean)


if __name__ == '__main__':
    main()
