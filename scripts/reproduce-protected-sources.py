#!/usr/bin/env python3
"""Reproduce the secondary-PDF preparation requirement using generated CLI fixtures.

This is baseline evidence, not a passing feature test or a GUI prompt test.
No passwords enter command arguments or retained reports.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--pdfium', type=Path, required=True)
    parser.add_argument('--qpdf', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    binary, pdfium, qpdf = (p.resolve() for p in (args.binary, args.pdfium, args.qpdf))
    spec = importlib.util.spec_from_file_location('protected_source_fixture', Path(__file__).with_name('make-sample.py'))
    sample = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sample)
    report = dict(schema=1, scope='generated_cli_secondary_snapshot_preparation_requirement',
                  recorded_at=datetime.now(timezone.utc).isoformat(), ui_password_prompt_tested=False,
                  binary_sha256=digest(binary), pdfium_sha256=digest(pdfium), qpdf_sha256=digest(qpdf),
                  cases=[], status='IN_PROGRESS')
    with tempfile.TemporaryDirectory(prefix='dpdf-t07-protected-source-') as directory:
        root = Path(directory)
        env = dict(os.environ, DPDF_PDFIUM_LIBRARY=str(pdfium), DPDF_QPDF_BINARY=str(qpdf),
                   DPDF_DATA_DIR=str(root / 'data'), DPDF_CONFIG_DIR=str(root / 'config'))
        primary, plain, protected, unlocked = [root / name for name in (
            'Primary generated.pdf', 'Secondary plain.pdf', 'Secondary protected.pdf', 'Secondary unlocked.pdf')]
        primary.write_bytes(sample.make_pdf(10))
        plain.write_bytes(sample.make_pdf(1))
        password, owner = secrets.token_urlsafe(24), secrets.token_urlsafe(24)
        encryption = root / 'encryption-job.json'
        encryption.write_text(json.dumps(dict(inputFile=str(plain), outputFile=str(protected),
                                             encrypt={'userPassword': password, 'ownerPassword': owner, '256bit': {}})), encoding='utf-8')
        encryption.chmod(0o600)
        try:
            result = subprocess.run([str(qpdf), '--job-json-file=' + str(encryption)],
                                    env=env, capture_output=True, timeout=30)
            if result.returncode:
                raise RuntimeError('Generated encrypted fixture preparation failed')
        finally:
            encryption.unlink(missing_ok=True)
        result = subprocess.run([str(qpdf), '--password-file=-', '--decrypt', str(protected), str(unlocked)],
                                input=password.encode() + b'\n', env=env, capture_output=True, timeout=30)
        if result.returncode:
            raise RuntimeError('Generated fixture unlock control failed')
        originals = {path: digest(path) for path in (primary, plain, protected, unlocked)}
        for operation, selected, source_selected, expected_pages in (
                ('replace', '10', '1', 10), ('insert', '11', '1', 11), ('merge', '', '', 11)):
            destination = root / (operation + '-existing.pdf')
            destination.write_bytes(sample.make_pdf(2))
            previous = digest(destination)
            command = [str(binary), '--assemble', operation, str(primary), str(destination),
                       selected, source_selected, str(protected)]
            result = subprocess.run(command, env=env, capture_output=True, timeout=60)
            message = result.stderr.decode('utf-8', errors='replace')
            if password in message or owner in message:
                raise RuntimeError('Generated secret appeared in assembly diagnostics')
            if result.returncode == 0 or 'password' not in message.lower():
                raise RuntimeError('Protected-source preparation requirement was not reproduced')
            assert digest(destination) == previous, 'Failed operation replaced existing output'
            assert all(digest(path) == sha for path, sha in originals.items()), 'A source changed'
            positive = root / (operation + '-unlocked-control.pdf')
            control = subprocess.run([str(binary), '--assemble', operation, str(primary), str(positive),
                                      selected, source_selected, str(unlocked)],
                                     env=env, capture_output=True, timeout=60)
            if control.returncode:
                raise RuntimeError('Unlocked secondary control did not succeed')
            checked = subprocess.run([str(qpdf), '--check', str(positive)], env=env,
                                     capture_output=True, timeout=30)
            assert checked.returncode == 0, 'Unlocked control produced invalid PDF'
            count = subprocess.check_output([str(qpdf), '--show-npages', str(positive)],
                                            env=env, timeout=30)
            assert int(count) == expected_pages
            assert all(digest(path) == sha for path, sha in originals.items()), 'Control changed a source'
            case = dict(operation=operation, protected_exit_code=result.returncode,
                        protected_error=message.replace(str(root), '<generated-fixture>').strip(),
                        existing_destination_preserved=True, source_hashes_preserved=True,
                        unlocked_control_exit_code=control.returncode, unlocked_control_pages=expected_pages)
            report['cases'].append(case)
            print(json.dumps({key: value for key, value in case.items() if key != 'protected_error'}), flush=True)
            args.output.write_text(json.dumps(report, indent=2) + '\n')
        report['generated_input_sha256'] = {path.name: sha for path, sha in originals.items()}
    report['status'] = 'REPRODUCED_PREPARATION_REQUIREMENT'
    report['next_requirement'] = 'Reader UI needs per-operation protected-input preparation, masked retry and whole-operation cancellation; CLI evidence alone does not qualify those behaviors.'
    args.output.write_text(json.dumps(report, indent=2) + '\n')


if __name__ == '__main__':
    main()
