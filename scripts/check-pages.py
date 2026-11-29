#!/usr/bin/env python3
"""Verify qpdf page workflows, raw content preservation, rendered equality and failure safety."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import struct
import tempfile
import zlib

spec = importlib.util.spec_from_file_location("sample", Path(__file__).with_name("make-sample.py"))
sample = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sample)


def png(width, height, payload=None):
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    if payload is None:
        # Red at the left, blue at the right; half-transparent lower half.
        payload = b''.join(b'\0' + b''.join(bytes((190, 40, 30, 255 if y < height // 2 else 128))
                            if x < width // 2 else bytes((30, 60, 180, 255 if y < height // 2 else 128))
                            for x in range(width)) for y in range(height))
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(payload)) + chunk(b'IEND', b''))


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


def check_calculated_forms(binary, qpdf, env, root, sample, clean):
    raw = root / 'calculated raw.pdf'
    raw.write_bytes(calculated_form(sample))
    source = root / 'calculated compressed.pdf'
    subprocess.run([qpdf, '--object-streams=generate', str(raw), str(source)],
                   capture_output=True, check=True, timeout=30)
    order, original_pages = inspect_calculations(qpdf, source)
    assert [name for name, _ in order] == ['FixtureSubtotal', 'FixtureTotal']
    assert original_pages == {'FixtureQuantity': 1, 'FixtureSubtotal': 2, 'FixtureTotal': 2}
    def digest(file):
        return hashlib.sha256(file.read_bytes()).digest()

    originals = {file: digest(file) for file in (raw, source, clean)}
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
        assert all(digest(file) == original for file, original in originals.items()), 'Source changed'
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/dpdf"))
    parser.add_argument("--qpdf", type=Path, required=True)
    parser.add_argument("--pdfium", type=Path, required=True)
    args = parser.parse_args()
    binary, qpdf = str(args.binary.resolve()), str(args.qpdf.resolve())
    env = dict(os.environ, DPDF_QPDF_BINARY=qpdf, DPDF_PDFIUM_LIBRARY=str(args.pdfium.resolve()))

    def run(command):
        return subprocess.run(command, env=env, capture_output=True, check=True, timeout=60)

    def pages(path):
        return json.loads(run([qpdf, "--json", "--json-key=pages", str(path)]).stdout)["pages"]

    def outlines(path):
        data = json.loads(run([qpdf, '--json', '--json-key=outlines', str(path)]).stdout)['outlines']
        def flatten(nodes):
            return [item for node in nodes for item in [node, *flatten(node['kids'])]]
        return flatten(data)

    def streams(path):
        return [[run([qpdf, f"--show-object={reference.split()[0]},{reference.split()[1]}",
                      "--raw-stream-data", str(path)]).stdout for reference in page["contents"]]
                for page in pages(path)]

    def stream_data(path, reference, raw=True):
        numbers = reference.split()
        return run([qpdf, f"--show-object={numbers[0]},{numbers[1]}",
                    "--raw-stream-data" if raw else "--filtered-stream-data", str(path)]).stdout

    def checksum(path, page):
        result = run([binary, "--probe-page", str(path), str(page)]).stdout.decode()
        return re.search(r"rgba_checksum=([0-9a-f]+)", result).group(1)

    def assemble(kind, primary, output, selected, source_selected="", *sources):
        run([binary, "--assemble", kind, str(primary), str(output), selected, source_selected,
             *map(str, sources)])
        run([qpdf, "--check", str(output)])
        return streams(output)

    with tempfile.TemporaryDirectory(prefix="dpdf-page-acceptance-") as folder:
        folder = Path(folder)
        primary, signed, extra = [folder / name for name in ("contract (original).pdf", "signed last page.pdf", "extra @pages.pdf")]
        primary.write_bytes(sample.make_pdf(10))
        signed.write_bytes(sample.make_pdf(1, title="SIGNED FINAL PAGE"))
        extra.write_bytes(sample.make_pdf(2, title="INSERTED PAGE"))
        originals = {path: hashlib.sha256(path.read_bytes()).digest() for path in (primary, signed, extra)}
        original, signed_streams, extra_streams = streams(primary), streams(signed), streams(extra)
        check_calculated_forms(binary, qpdf, env, folder, sample, signed)
        check_layers(binary, qpdf, env, folder, sample, signed)

        result = folder / 'contract (final) @copy.pdf'
        replacement = assemble("replace", primary, result, "10", "1", signed)
        assert replacement[:9] == original[:9] and replacement[9] == signed_streams[0]
        for page in range(1, 10):
            assert checksum(primary, page) == checksum(result, page), page
        assert checksum(signed, 1) == checksum(result, 10)
        assert [node['destpageposfrom1'] for node in outlines(result)] == list(range(1, 11))
        print("PASS: contract page 10 replacement; pages 1-9 retain exact raw streams and rendered pixels")
        print('PASS: all ten original bookmarks retain their targets after last-page PDF replacement')

        assert assemble("extract", primary, folder / "extracted.pdf", "3,1") == [original[2], original[0]]
        assert all(not page["outlines"] for page in pages(folder / "extracted.pdf"))
        print("PASS: extraction order and clean catalog without unrelated outlines")
        assert assemble("remove", primary, folder / "removed.pdf", "2,4-5") == [original[i] for i in (0,2,5,6,7,8,9)]
        assert assemble("reorder", primary, folder / "reordered.pdf", "10,1-9") == [original[9], *original[:9]]
        print("PASS: remove and reorder preserve selected source streams")
        assert assemble("insert", primary, folder / "inserted.pdf", "2", "1-2", extra) == [original[0], *extra_streams, *original[1:]]
        assert assemble("merge", primary, folder / "merged.pdf", "", "", signed, extra) == [*original, *signed_streams, *extra_streams]
        print("PASS: insert and multi-PDF merge preserve order and source streams")
        for operation, angle in (("rotate-right", 90), ("rotate-left", 270)):
            output = folder / f"{operation}.pdf"
            assert assemble(operation, primary, output, "1") == original
            page = pages(output)[0]
            reference = page["object"].split()
            dictionary = run([qpdf, f"--show-object={reference[0]},{reference[1]}", str(output)]).stdout.decode()
            assert f"/Rotate {angle}" in dictionary
            rendered = run([binary, "--probe-page", str(output), "1"]).stdout.decode()
            width, height = map(int, re.search(r"first_frame=(\d+)x(\d+)", rendered).groups())
            assert width > height
        print("PASS: page rotation changes metadata/rendering while preserving content streams")

        scan, photo, oriented = [folder / name for name in ('signed scan.png', 'photo.jpg', 'phone-oriented.jpeg')]
        scan.write_bytes(png(300, 400))
        jpeg = Path(__file__).with_name('fixtures').joinpath('page-photo.jpg').read_bytes()
        photo.write_bytes(jpeg)
        exif = b'Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0'
        oriented.write_bytes(jpeg[:2] + b'\xff\xe1' + struct.pack('>H', len(exif)+2) + exif + jpeg[2:])
        originals.update({path: hashlib.sha256(path.read_bytes()).digest() for path in (scan, photo, oriented)})
        for image, expected_dimensions in ((scan, (300, 400)), (photo, (400, 200)), (oriented, (200, 400))):
            output = folder / f'{image.stem}-replacement.pdf'
            assert assemble('replace', primary, output, '10', '1', image)[:9] == original[:9]
            last = pages(output)[9]
            assert len(last['images']) == 1
            assert [node['destpageposfrom1'] for node in outlines(output)] == list(range(1, 11))
            embedded = last['images'][0]
            assert (embedded['width'], embedded['height']) == expected_dimensions, embedded
            if image == photo:
                assert '/DCTDecode' in embedded['filter']
                assert stream_data(output, embedded['object']) == jpeg
            content = b' '.join(stream_data(output, ref, raw=False) for ref in last['contents']).decode()
            matrix = re.search(r'([\d.]+) 0 0 ([\d.]+) ([\d.]+) ([\d.]+) cm', content)
            assert matrix, content
            width, height, x, y = map(float, matrix.groups())
            assert abs(width / height - expected_dimensions[0] / expected_dimensions[1]) < 0.001
            assert abs(x * 2 + width - 612) < 0.02 and abs(y * 2 + height - 792) < 0.02
            assert checksum(output, 1) == checksum(primary, 1)
            checksum(output, 10)
        print('PASS: PNG/JPEG replacement, alpha image, phone orientation, aspect/centering, and original JPEG stream preservation')
        navigation = folder / 'bookmark-kinds.pdf'
        objects = [
            b'<< /Type /Catalog /Pages 2 0 R /Outlines 9 0 R /Names << /Dests << /Names [(last) [5 0 R /Fit]] >> >> >>',
            b'<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>',
        ]
        objects.extend(f'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Contents {i+6} 0 R >>'.encode() for i in range(3))
        objects.extend([b'<< /Length 0 >>\nstream\nendstream']*3)
        objects.extend([
            b'<< /Type /Outlines /First 10 0 R /Last 14 0 R /Count 4 >>',
            b'<< /Title (Direct) /Parent 9 0 R /Dest [5 0 R /XYZ null null 1.25] /First 12 0 R /Last 12 0 R /Count 1 /Next 11 0 R /C [0 0 1] /F 2 >>',
            b'<< /Title (Action) /Parent 9 0 R /Prev 10 0 R /Next 14 0 R /A 13 0 R >>',
            b'<< /Title (Named) /Parent 10 0 R /Dest (last) >>',
            b'<< /S /GoTo /D [5 0 R /Fit] /Next << /S /URI /URI (https://example.invalid/after) >> >>',
            b'<< /Title (External) /Parent 9 0 R /Prev 11 0 R /A << /S /URI /URI (https://example.invalid/) >> >>',
        ])
        navigation.write_bytes(sample.write_pdf(objects))
        originals[navigation] = hashlib.sha256(navigation.read_bytes()).digest()
        for mode in ('replace', 'overlay'):
            output = folder / ('navigation-'+mode+'.pdf')
            if mode == 'replace':
                assemble('replace', navigation, output, '3', '1', scan)
            else:
                recipe = folder / 'mark.json'
                recipe.write_text(json.dumps([dict(page=3, image=scan.name,
                    geometry=dict(x_mm=10, y_mm=10, width_mm=20, height_mm=10))]))
                run([binary, '--overlay', str(navigation), str(output), str(recipe)])
            nodes = outlines(output)
            assert [node['title'] for node in nodes] == ['Direct', 'Named', 'Action', 'External']
            assert [node['destpageposfrom1'] for node in nodes] == [3, 3, 3, None]
            assert nodes[0]['dest'][1:] == ['/XYZ', None, None, 1.25]
            assert nodes[1]['dest'][1:] == nodes[2]['dest'][1:] == ['/Fit']
            assert streams(navigation)[:2] == streams(output)[:2]
            full = json.loads(run([qpdf, '--json', '--json-stream-data=none', str(output)]).stdout)
            direct = full['qpdf'][1]['obj:'+nodes[0]['object']]['value']
            external = full['qpdf'][1]['obj:'+nodes[3]['object']]['value']
            action = full['qpdf'][1]['obj:'+nodes[2]['object']]['value']['/A']
            assert action['/S'] == '/GoTo' and action['/Next']['/URI'] == 'u:https://example.invalid/after'
            assert direct['/C'] == [0, 0, 1] and direct['/F'] == 2
            assert external['/A']['/URI'] == 'u:https://example.invalid/'
        print('PASS: nested/direct/action/named bookmarks, destination zoom, styling and external actions survive PDF/image/mark page replacement')
        inserted_image = folder / 'image-inserted.pdf'
        assert len(assemble('insert', primary, inserted_image, '11', '', scan)) == 11
        assert pages(inserted_image)[10]['images'][0]['width'] == 300
        assert len(assemble('merge', primary, folder / 'mixed-merge.pdf', '', '', photo, extra, scan)) == 14
        landscape = folder / 'landscape.pdf'
        landscape.write_bytes(sample.make_pdf(1, rotation=90, cropped=True))
        output = folder / 'landscape-scan.pdf'
        assemble('replace', landscape, output, '1', '1', scan)
        rendered = run([binary, '--probe', str(output)]).stdout.decode()
        width, height = map(int, re.search(r'first_frame=(\d+)x(\d+)', rendered).groups())
        assert width > height
        print('PASS: image insertion, mixed PDF/image merge, and rotated/cropped target replacement')

        sentinel = folder / "existing-output.pdf"
        sentinel.write_bytes(b"previous destination must survive failure")
        malformed_navigation = folder / 'unsupported-bookmark.pdf'
        malformed_navigation.write_bytes(sample.write_pdf([
            obj.replace(b'/XYZ null null 1.25', b'/XYZ (bad coordinate) null 1.25')
            for obj in objects
        ]))
        before = hashlib.sha256(malformed_navigation.read_bytes()).digest()
        rejected = subprocess.run([binary, '--assemble', 'replace', str(malformed_navigation),
            str(sentinel), '3', '1', str(scan)], env=env, capture_output=True, timeout=60)
        assert rejected.returncode != 0
        assert b'bookmark coordinate' in rejected.stderr.lower(), rejected.stderr
        assert sentinel.read_bytes() == b'previous destination must survive failure'
        assert hashlib.sha256(malformed_navigation.read_bytes()).digest() == before
        print('PASS: unsupported bookmark coordinates preserve the source and prior destination')
        oversized, corrupt = folder / 'oversized.png', folder / 'corrupt.png'
        oversized.write_bytes(png(9000, 4000, b'not a decoded image'))
        corrupt.write_bytes(b'\x89PNG\r\n\x1a\nnot an image')
        for image in (oversized, corrupt):
            attempt = subprocess.run([binary, '--assemble', 'replace', str(primary), str(sentinel), '10', '1', str(image)], env=env, capture_output=True, timeout=60)
            assert attempt.returncode != 0
            assert sentinel.read_bytes() == b'previous destination must survive failure'
        for operation, selection in (("replace", "99"), ("remove", "1-10"), ("reorder", "1,1")):
            attempt = subprocess.run([binary, "--assemble", operation, str(primary), str(sentinel), selection, "1", *([str(signed)] if operation == "replace" else [])], env=env, capture_output=True, timeout=60)
            assert attempt.returncode != 0
            assert sentinel.read_bytes() == b"previous destination must survive failure"
        overwrite = subprocess.run([binary, "--assemble", "extract", str(primary), str(primary), "1", ""], env=env, capture_output=True, timeout=60)
        assert overwrite.returncode != 0
        for path, digest in originals.items():
            assert hashlib.sha256(path.read_bytes()).digest() == digest, path
        print("PASS: invalid operations preserve prior output; source overwrite is refused; all inputs unchanged")


if __name__ == "__main__":
    main()
