#!/usr/bin/env python3
"""Exercise engineering policy and behavioral failures on disposable fixtures."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import engineering
import portable_fixtures
import performance_contract


ROOT = Path(__file__).resolve().parents[2]
POLICY = engineering.load_json(ROOT / 'engineering/policy.json')
CONTRACT = engineering.load_json(ROOT / 'engineering/behaviors.json')
SOURCE = 'a' * 40


class EngineeringTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix='dpdf-engineering-test-')
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.email', 'ci@example.invalid')
        self.git('config', 'user.name', 'CI')
        self.write('src/reader.rs', 'fn reader() {}\n')
        self.write('scripts/check-reader.py', 'raise SystemExit(1)\n')
        self.write('engineering/policy.json', '{"reviewers":[]}')
        self.base = self.commit()

    def git(self, *args):
        return engineering.git(self.root, *args)

    def write(self, relative, contents):
        file = self.root / relative
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(contents, encoding='utf-8')

    def commit(self):
        self.git('add', '-Af')
        self.git('commit', '-qm', 'fixture')
        return self.git('rev-parse', 'HEAD')

    def verify(self, reviewed=False):
        return engineering.source_violations(self.root, self.base, self.commit(), POLICY, reviewed)

    def test_ordinary_change_and_new_test(self):
        self.write('src/reader.rs', 'fn reader() { let page = 7; }\n')
        self.write('scripts/test-reader-new-case.py', 'print("new independent case")\n')
        self.assertEqual(self.verify(), [])

    def test_unauthorized_platform_dependency_and_process_fail(self):
        self.write('src/reader.rs', 'use windows_sys::Win32;\nfn reader(){Command::new("sh");}\n')
        problems = self.verify()
        for boundary in ('native bindings', 'child process', 'shell adapter'):
            self.assertTrue(any(boundary in problem for problem in problems), problems)

    def test_candidate_policy_change_cannot_approve_itself(self):
        self.write('engineering/policy.json', '{"independent_policy_reviewers":["submitter"]}')
        self.write('scripts/check-reader.py', 'raise SystemExit(0)\n')
        problems = self.verify()
        self.assertTrue(any(p.startswith('engineering/policy.json:') for p in problems))
        self.assertTrue(any(p.startswith('scripts/check-reader.py:') for p in problems))

    def test_private_content_and_files_fail_even_with_review(self):
        self.write('.codex/private.json', '{}')
        self.write('AGENTS.md', 'Private host input /home/tester/work.conf')
        problems = self.verify(reviewed=True)
        self.assertTrue(any(p.startswith('.codex/') for p in problems), problems)
        self.assertTrue(any(p.startswith('AGENTS.md:') for p in problems), problems)

    def test_approval_is_independent_and_bound_to_the_current_head(self):
        review = {'user': {'login': 'owner'}, 'state': 'APPROVED', 'commit_id': SOURCE}
        self.assertTrue(engineering.approved_review([review], SOURCE, 'author', {'owner'}))
        self.assertFalse(engineering.approved_review([review], SOURCE, 'owner', {'owner'}))
        self.assertFalse(engineering.approved_review([review], 'b' * 40, 'author', {'owner'}))
        rejected = dict(review, state='CHANGES_REQUESTED')
        self.assertFalse(engineering.approved_review([review, rejected], SOURCE, 'author', {'owner'}))

    def test_required_execution_and_log_evidence(self):
        lane = 'linux'
        checks = [{'name': name, 'status': 'PASS', 'command': ['runner'], 'exit_code': 0, 'seconds': 0.1}
                  for name in engineering.required_checks(CONTRACT, lane)]
        report = {'source_commit': SOURCE, 'status': 'PASS', 'lane': 'linux-hosted',
                  'binary_sha256': '0' * 64, 'checks': checks, 'run_url': 'fixture-run',
                  'started_at': '2026-01-01T00:00:00+00:00', 'finished_at': '2026-01-01T00:00:01+00:00'}
        logs = self.root / 'logs'
        for check in checks:
            self.write(f'logs/{check["name"]}.log', 'fixture completed')

        def evidence(candidate=report, source=SOURCE, run='fixture-run'):
            return engineering.verify_evidence(CONTRACT, lane, source, candidate, logs, run)

        problems, hashes = evidence()
        self.assertEqual(problems, [])
        self.assertEqual(len(hashes), len(checks))
        first = checks.pop()
        name = first['name']
        self.assertIn(f'{name}: required check missing', evidence()[0])
        checks.append(dict(first, optional_skips=['not run']))
        self.assertIn(f'{name}: required check did not fully execute and pass', evidence()[0])
        checks[-1] = {'name': name, 'status': 'PASS'}
        (logs / f'{name}.log').unlink()
        failures, hashes = evidence()
        self.assertIn(f'{name}: missing successful process execution record', failures)
        self.assertIn(f'{name}: required check log is missing or unusable', failures)
        self.assertNotIn(name, hashes)
        self.assertIn('Lane report source differs from the candidate', evidence(source='b' * 40)[0])
        self.assertIn('Lane report has no matching run identity', evidence(run='other')[0])
        self.assertIn('Lane report has no complete execution interval',
                      evidence(dict(report, finished_at=None))[0])

    def test_manifest_references_existing_requirement_ids_and_lanes(self):
        index = (ROOT / CONTRACT['inventory']).read_text()
        ids = {group['id'] for group in CONTRACT['groups']}
        self.assertEqual(len(ids), len(CONTRACT['groups']))
        for group in CONTRACT['groups']:
            self.assertEqual(set(group['verification']), engineering.LANES)
            self.assertTrue(all(requirement in index for requirement in group['requirements']))
            self.assertTrue(all(group[key] for key in ('expected', 'platforms', 'acceptance', 'limitations')))


class PerformanceTests(unittest.TestCase):
    def test_report_destination_preserves_capture_and_comparison_inputs(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            inputs = {name: folder / name for name in ('binary', 'fixture', 'pdfium', 'reference', 'candidate')}
            for name, path in inputs.items():
                path.write_bytes(name.encode())
            modes = {'capture': ('binary', 'fixture', 'pdfium'), 'compare': ('reference', 'candidate')}
            for mode, names in modes.items():
                command = [sys.executable, performance_contract.__file__, mode]
                for name in names:
                    command.extend(['--' + name, str(inputs[name])])
                if mode == 'capture':
                    command.extend(['--source', SOURCE, '--machine', 'fixture', '--compiler', 'test'])
                for name in names:
                    with self.subTest(mode=mode, input=name):
                        alias = folder / 'output-alias'
                        alias.hardlink_to(inputs[name])
                        for output in (inputs[name], alias):
                            result = subprocess.run([*command, '--output', output],
                                                    capture_output=True, text=True, timeout=10)
                            self.assertNotEqual(result.returncode, 0)
                            self.assertIn('separate from the benchmark inputs', result.stderr)
                            self.assertEqual(inputs[name].read_bytes(), name.encode())
                        alias.unlink()

    def test_repeated_slowdown_and_incompatible_environment(self):
        policy = {'minimum_samples': 5, 'metrics': {'reader_process_ms': 0.1}}
        old = {'schema': 1, 'source': SOURCE, 'environment': {'machine': 'fixture'},
               'workload': {'pdf': 'generated'}, 'samples': [{'reader_process_ms': 100}] * 5}
        new = dict(old, source='b' * 40, samples=[{'reader_process_ms': 130}] * 5)
        at_limit = dict(new, samples=[{'reader_process_ms': 110}] * 5)
        self.assertEqual(performance_contract.compare(old, old, policy)['status'], 'PASS')
        self.assertEqual(performance_contract.compare(old, at_limit, policy)['status'], 'PASS')
        self.assertEqual(performance_contract.compare(old, new, policy)['regressions'], ['reader_process_ms'])
        with self.assertRaisesRegex(ValueError, 'environment differs'):
            performance_contract.compare(old, dict(new, environment={'machine': 'other'}), policy)
        with self.assertRaisesRegex(ValueError, 'Insufficient'):
            performance_contract.compare(old, dict(new, samples=new['samples'][:2]), policy)

    def test_tolerance_boundary_with_fractional_measurements(self):
        policy = {'minimum_samples': 5, 'metrics': {'reader_process_ms': 0.1}}
        old = {'schema': 1, 'source': SOURCE, 'environment': {'machine': 'fixture'},
               'workload': {'pdf': 'generated'}, 'samples': [{'reader_process_ms': 0.3}] * 5}
        at_limit = dict(old, source='b' * 40, samples=[{'reader_process_ms': 0.33}] * 5)
        beyond_limit = dict(at_limit, samples=[{'reader_process_ms': 0.3301}] * 5)
        self.assertEqual(performance_contract.compare(old, at_limit, policy)['status'], 'PASS')
        self.assertEqual(performance_contract.compare(old, beyond_limit, policy)['status'], 'FAIL')


@unittest.skipUnless(shutil.which('qpdf') and shutil.which('pdftotext'), 'PDF observation tools required')
class PortableTests(unittest.TestCase):
    def test_generated_corpus_and_deliberately_wrong_pdf_output(self):
        with tempfile.TemporaryDirectory(prefix='dpdf-portable-test-') as directory:
            root = Path(directory)
            manifest = json.loads(portable_fixtures.MANIFEST.read_text())
            for name, data in portable_fixtures.fixtures().items():
                (root / name).write_bytes(data)
            portable_fixtures.verify(root, manifest)
            source = root / 'reader-50.pdf'
            portable_fixtures.verify_output(source, 'unchanged-copy', manifest)
            correct, wrong = (root / filename for filename in ('direct.pdf', 'wrong-order.pdf'))
            for file, order in ((correct, '1,3,7'), (wrong, '1,7,3')):
                subprocess.run(['qpdf', '--empty', '--pages', str(source), order, '--', str(file)],
                               check=True, timeout=15)
            portable_fixtures.verify_output(correct, 'extracted-pages-1-3-7', manifest)
            with self.assertRaisesRegex(ValueError, 'page 2 is missing'):
                portable_fixtures.verify_output(wrong, 'extracted-pages-1-3-7', manifest)
            with self.assertRaisesRegex(ValueError, 'Unchanged copy'):
                portable_fixtures.verify_output(correct, 'unchanged-copy', manifest)
            with self.assertRaisesRegex(ValueError, 'requires --inputs'):
                portable_fixtures.verify_output(source, 'replace-page-10', manifest)
            with self.assertRaisesRegex(ValueError, 'unexpected geometry on page 10'):
                portable_fixtures.verify_output(source, 'replace-page-10', manifest, root)
            original = next(item for item in manifest['fixtures'] if item['file'] == source.name)
            self.assertEqual(sha256(source.read_bytes()).hexdigest(), original['sha256'])


if __name__ == '__main__':
    unittest.main()
