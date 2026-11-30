#!/usr/bin/env python3
"""Graphical revision remarks, mixed signature export and interrupted-session recovery."""
import argparse
import hashlib
import importlib.util
import json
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
    parser.add_argument('--binary', type=Path, default=Path('target/release/dpdf'))
    parser.add_argument('--pdfium', type=Path, required=True)
    parser.add_argument('--qpdf', type=Path, required=True)
    parser.add_argument('--xvfb', default='Xvfb')
    parser.add_argument('--scale', type=float, choices=[1, 1.5, 2],
                        help='Override fixture scale; otherwise retain the validation lane setting')
    args = parser.parse_args()
    sample, private = module('sample', 'make-sample.py'), module('display', 'private-display.py')
    binary, qpdf = str(args.binary.resolve()), str(args.qpdf.resolve())
    with tempfile.TemporaryDirectory(prefix='dpdf-review-window-') as directory:
        folder = Path(directory)
        with private.display(folder, args.xvfb) as display_env:
            for case_name in ('edit', 'mixed-restart', 'notes-restart'):
                case = folder / case_name
                case.mkdir()
                source = case / 'contract.pdf'
                source.write_bytes(sample.make_pdf(50))
                output = case / 'reviewed-copy.pdf'
                env = dict(display_env, SLINT_BACKEND='winit-software',
                           DPDF_PDFIUM_LIBRARY=str(args.pdfium.resolve()), DPDF_QPDF_BINARY=qpdf,
                           DPDF_DATA_DIR=str(case / 'data'), DPDF_SMOKE_RECOVERY='review',
                           DPDF_SMOKE_PLACEMENT_IMAGE=str(Path(__file__).with_name('fixtures').joinpath('page-photo.jpg').resolve()))
                if args.scale is not None:
                    env['SLINT_SCALE_FACTOR'] = str(args.scale)
                for key in ('DPDF_SMOKE_PASSWORD', 'DPDF_SMOKE_CLIPBOARD', 'DPDF_SMOKE_PREFERENCES', 'DPDF_SMOKE_ASSEMBLY_SOURCE'):
                    env.pop(key, None)

                def run(mode, fixture=source, destination=output):
                    env['DPDF_SMOKE_REVIEW'] = mode
                    env['DPDF_SMOKE_REVIEW_OUTPUT'] = str(destination)
                    result = subprocess.run([binary, '--smoke-ui', str(fixture)], env=env,
                                            capture_output=True, text=True, timeout=60)
                    if result.returncode:
                        raise RuntimeError(result.stdout + result.stderr)
                    return result.stdout

                if case_name.endswith('restart'):
                    report = run('write-notes' if case_name == 'notes-restart' else 'write')
                    assert 'mixed checkpoint durable' in report
                    assert 'remark Undo/Redo restored remarks and revisions' in report
                    checkpoints = list((case / 'data' / 'recovery').glob('*.dpdf'))
                    assert len(checkpoints) == 1
                    source.write_bytes(sample.make_pdf(3))
                if case_name=='edit':
                    real_qpdf=env['DPDF_QPDF_BINARY']
                    env['DPDF_QPDF_BINARY']=str(case / 'missing-qpdf-helper')
                    assert 'unavailable helper and retry preserve reading' in run('unavailable')
                    env['DPDF_QPDF_BINARY']=real_qpdf
                    print('PASS: missing review helper exposes retry without disabling the reader', flush=True)
                    original = case / 'thumbnail-original.pdf'
                    annotated = case / 'thumbnail-reviewed.pdf'
                    model = case / 'thumbnail-review.json'
                    original.write_bytes(sample.make_pdf(2, print_marker=True))
                    model.write_text(json.dumps(dict(
                        schema_version=2, workspace='aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee',
                        revisions=[dict(id=1, label='Fixture review')], current=1,
                        visible=True, filter='all',
                        remarks=[dict(id=1, page=0, revision=1, kind='highlight',
                                      bounds=dict(x=.2, y=.4, width=.3, height=.05),
                                      text='Generated review highlight')],
                    )))
                    subprocess.run([binary, '--review', 'export', str(original), str(annotated),
                                    str(model), 'current'], env=env, capture_output=True,
                                   check=True, timeout=30)
                    native = json.loads(subprocess.check_output(
                        [qpdf, '--json', '--json-stream-data=none', str(annotated)], timeout=20))
                    objects = native['qpdf'][1]
                    page = objects['obj:' + native['pages'][0]['object']]['value']
                    [reference] = page['/Annots']
                    mark = objects['obj:' + reference]['value']
                    mark['/Rect'] = [60, 661, 247, 700]
                    mark['/QuadPoints'] = [60, 700, 247, 700, 60, 685, 247, 685,
                                           60, 676, 151, 676, 60, 661, 151, 661]
                    patch = case / 'grouped-native-highlight.json'
                    patch.write_text(json.dumps({'qpdf': [{'jsonversion': 2}, {'obj:' + reference: {'value': mark}}]}))
                    grouped = case / 'grouped-native-highlight.pdf'
                    subprocess.run([qpdf, str(annotated), '--update-from-json=' + str(patch), str(grouped)],
                                   capture_output=True, check=True, timeout=20)
                    reviewed_hash = hashlib.sha256(grouped.read_bytes()).digest()
                    report = run('thumbnails', grouped)
                    assert 'cleaned thumbnail refresh preserves the page marker' in report
                    assert 'grouped native markup uses two preview paths and follows visibility' in report
                    assert hashlib.sha256(grouped.read_bytes()).digest() == reviewed_hash
                    print('PASS: loaded grouped review draws two highlight paths and cleans its thumbnail', flush=True)

                    note_model = json.loads(model.read_text())
                    note_model['remarks'][0].update(kind='note', text='Old managed conversation')
                    model.write_text(json.dumps(note_model))
                    with_note = case / 'source-with-note.pdf'
                    subprocess.run([binary, '--review', 'export', str(original), str(with_note),
                                    str(model), 'current'], env=env, capture_output=True,
                                   check=True, timeout=30)
                    data = json.loads(subprocess.check_output(
                        [qpdf, '--json', '--json-stream-data=none', str(with_note)], timeout=20))
                    page_ref = data['pages'][0]['object']
                    page = data['qpdf'][1]['obj:' + page_ref]['value']
                    [old_note] = page['/Annots']
                    reply_ref = f"{data['qpdf'][0]['maxobjectid'] + 1} 0 R"
                    page['/Annots'].append(reply_ref)
                    reply_text = 'Generated reply for the deleted note'
                    reply = {'/Type': '/Annot', '/Subtype': '/Text', '/IRT': old_note,
                             '/Rect': [336, 382, 354, 402], '/Contents': 'u:' + reply_text}
                    thread_patch = case / 'external-reply.json'
                    changes = {'obj:' + page_ref: {'value': page}, 'obj:' + reply_ref: {'value': reply}}
                    thread_patch.write_text(json.dumps({'qpdf': [{'jsonversion': 2}, changes]}))
                    threaded = case / 'source-with-external-reply.pdf'
                    subprocess.run([qpdf, str(with_note), '--update-from-json=' + str(thread_patch), str(threaded)],
                                   capture_output=True, check=True, timeout=20)
                    thread_hash = hashlib.sha256(threaded.read_bytes()).digest()
                    replaced = case / 'replacement-note.pdf'
                    assert 'exported its replacement' in run('replace-note', threaded, replaced)
                    subprocess.run([qpdf, '--check', str(replaced)], capture_output=True, check=True, timeout=20)
                    saved = json.loads(subprocess.check_output(
                        [qpdf, '--json', '--json-stream-data=none', str(replaced)], timeout=20))
                    objects = saved['qpdf'][1]
                    page = objects['obj:' + saved['pages'][0]['object']]['value']
                    assert reply_text not in json.dumps(saved), 'A deleted note reply leaked into the replacement PDF'
                    [new_ref] = page['/Annots']
                    new_note = objects['obj:' + new_ref]['value']
                    assert new_note['/NM'].endswith(':2') and '/IRT' not in new_note
                    assert new_note['/Contents'] == 'u:Fresh unrelated note after deletion'
                    assert hashlib.sha256(threaded.read_bytes()).digest() == thread_hash
                    print('PASS: deleting a saved note and adding a new one does not carry the old reply', flush=True)
                before = hashlib.sha256(source.read_bytes()).digest()
                report = run('edit' if case_name == 'edit' else 'read-notes' if case_name == 'notes-restart' else 'read')
                assert 'clean copy, failed retry, older-export guard, mixed save/reopen' in report
                if case_name == 'edit':
                    assert 'remark Undo/Redo restored remarks and revisions' in report
                    assert 'revision selector state follows current filter and preserves hidden remarks and marks' in report
                    assert 'exhausted Review history does not consume independent mark Undo or Redo' in report
                    assert 'focused text owns Undo/Redo without changing document history' in report
                subprocess.run([qpdf, '--check', str(output)], capture_output=True, check=True)
                result = subprocess.run([binary, '--review', 'inspect', str(output)], env=env,
                                        capture_output=True, text=True, check=True)
                review = json.loads(result.stdout)
                assert len(review['revisions']) == 3 and len(review['remarks']) == 3
                assert 'after older export' in review['remarks'][0]['text']
                result = subprocess.run([qpdf, '--json', '--json-key=pages', str(output)], capture_output=True, check=True)
                pages = json.loads(result.stdout)['pages']
                assert len(pages) == 50
                assert bool(pages[0]['images']) == (case_name != 'notes-restart')
                assert hashlib.sha256(source.read_bytes()).digest() == before
                assert not list((case / 'data' / 'recovery').glob('*.dpdf'))
                print(f'PASS: graphical revisions, independent marks, clean/current copies, stale saves and recovery / {case_name}', flush=True)


if __name__ == '__main__':
    main()
