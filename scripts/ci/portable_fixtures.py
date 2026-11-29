#!/usr/bin/env python3
"""Generate and independently verify the original dPDF portable v1 PDF fixtures."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / 'engineering/portable-pdf-v1.json'


def fixtures():
    generator = runpy.run_path(str(ROOT / 'scripts/make-sample.py'))
    return {
        'reader-50.pdf': generator['make_pdf'](50, print_marker=True),
        'rotated-crop.pdf': generator['make_pdf'](3, rotation=90, cropped=True),
        'physical-unit-half.pdf': generator['make_physical_unit_pdf'](0.5),
        'physical-unit-double.pdf': generator['make_physical_unit_pdf'](2),
        'truncated.pdf': b'%PDF-1.7\n1 0 obj\n<< /Type /Catalog\n',
    }


def run(*args, check=True):
    return subprocess.run(
        args, check=check, capture_output=True, timeout=30, text=True,
        env=dict(os.environ, LC_ALL='C'), encoding='utf-8',
    )


def identity(data):
    return sha256(data).hexdigest()


def read_fixture(path):
    if not path.is_file() or path.is_symlink() or path.stat().st_size > 4 * 1024 * 1024:
        raise ValueError(f'Expected a regular, bounded fixture: {path.name}')
    return path.read_bytes()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def document_structure(file):
    run('qpdf', '--check', str(file))
    metadata = json.loads(run('qpdf', '--json', str(file)).stdout)
    objects = metadata['qpdf'][1]
    geometry = []
    for entry in metadata['pages']:
        page = objects['obj:' + entry['object']]['value']
        inherited = {}
        seen = {entry['object']}
        node = page
        while node:
            inherited = {**node, **inherited}
            parent = node.get('/Parent')
            if parent is None:
                break
            require(parent not in seen, f'{file.name}: cyclic page tree')
            seen.add(parent)
            node = objects['obj:' + parent]['value']
        media = inherited['/MediaBox']
        crop = inherited.get('/CropBox', media)
        rotation = inherited.get('/Rotate', 0) % 360
        unit = page.get('/UserUnit', 1)
        geometry.append((media, crop, rotation, unit))
    return geometry, metadata['outlines']


def inspect_pdf(file, observation):
    geometry, outlines = document_structure(file)
    require(len(geometry) == observation['pages'], f'{file.name}: unexpected page count')
    for media, crop, rotation, unit in geometry:
        require(rotation == observation.get('rotation', 0), f'{file.name}: unexpected rotation')
        require(unit == observation.get('user_unit', 1), f'{file.name}: unexpected user unit')
        require(crop == observation.get('crop_box', media), f'{file.name}: unexpected crop box')
        require([(media[2] - media[0]) * unit, (media[3] - media[1]) * unit]
                == observation['physical_media_points'], f'{file.name}: unexpected physical media size')
    for page_number, content in observation['text'].items():
        text = run('pdftotext', '-f', page_number, '-l', page_number, str(file), '-').stdout
        require(content in text, f'{file.name}: page {page_number} is missing its expected text')
    if 'outline_count' in observation:
        require(len(outlines) == observation['outline_count'], f'{file.name}: unexpected outlines')


def page_text(file, count):
    pages = run('pdftotext', '-layout', str(file), '-').stdout.split('\f')
    require(len(pages) == count + 1 and not pages[-1].strip(),
            f'{file.name}: text extraction did not return the expected page boundaries')
    return [' '.join(page.split()) for page in pages[:-1]]


def bookmark_destinations(outlines):
    return [(node['title'], node['destpageposfrom1'], bookmark_destinations(node['kids']))
            for node in outlines]


def verify_replacement(file, observation, manifest, inputs):
    require(inputs is not None, 'This output case requires --inputs with the original fixtures')
    verify(inputs, manifest)
    source = inputs / observation['input']
    replacement = inputs / observation['replacement']
    source_geometry, source_outlines = document_structure(source)
    replacement_geometry, _ = document_structure(replacement)
    geometry, outlines = document_structure(file)
    require(len(geometry) == len(source_geometry), f'{file.name}: unexpected page count')

    expected_geometry = source_geometry.copy()
    target_page = observation['target_page'] - 1
    replacement_page = observation['replacement_page'] - 1
    expected_geometry[target_page] = replacement_geometry[replacement_page]
    expected_text = page_text(source, len(source_geometry))
    expected_text[target_page] = page_text(replacement, len(replacement_geometry))[replacement_page]
    for number, (actual, expected) in enumerate(zip(geometry, expected_geometry), 1):
        require(actual == expected, f'{file.name}: unexpected geometry on page {number}')
    for number, (actual, expected) in enumerate(zip(page_text(file, len(geometry)), expected_text), 1):
        require(actual == expected, f'{file.name}: unexpected text on page {number}')
    require(bookmark_destinations(outlines) == bookmark_destinations(source_outlines),
            f'{file.name}: bookmark titles or page destinations changed')


def verify(directory, manifest):
    for observation in manifest['fixtures']:
        file = directory / observation['file']
        require(identity(read_fixture(file)) == observation['sha256'], f'{file.name}: fixture bytes differ')
        if observation.get('invalid'):
            result = run('qpdf', '--check', str(file), check=False)
            require(result.returncode == 2, f'{file.name}: parser did not refuse malformed fixture')
        else:
            inspect_pdf(file, observation)


def verify_output(file, case, manifest, inputs=None):
    observation = manifest['outputs'][case]
    if 'identical_to' in observation:
        original = next(item for item in manifest['fixtures'] if item['file'] == observation['identical_to'])
        require(identity(read_fixture(file)) == original['sha256'], 'Unchanged copy differs from its input')
        return
    read_fixture(file)
    if 'replacement' in observation:
        verify_replacement(file, observation, manifest, inputs)
    else:
        inspect_pdf(file, observation)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest='action', required=True)
    for action in ('generate', 'verify'):
        actions.add_parser(action).add_argument('directory', type=Path)
    output = actions.add_parser('verify-output')
    output.add_argument('case')
    output.add_argument('file', type=Path)
    output.add_argument('--inputs', type=Path, help='directory of original fixtures used for page replacement')
    args = parser.parse_args()
    manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
    try:
        if args.action == 'generate':
            generated = fixtures()
            for entry in manifest['fixtures']:
                require(identity(generated[entry['file']]) == entry['sha256'],
                        f'{entry["file"]}: generated bytes differ from the published manifest')
            args.directory.mkdir()
            for name, data in generated.items():
                (args.directory / name).write_bytes(data)
            (args.directory / 'manifest.json').write_bytes(MANIFEST.read_bytes())
        elif args.action == 'verify':
            verify(args.directory, manifest)
        else:
            verify_output(args.file, args.case, manifest, args.inputs)
    except (KeyError, ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f'{error}\n')
    print(f'PASS portable PDF v{manifest["version"]}: {args.action}')


if __name__ == '__main__':
    main()
