"""Source-safe CI contract checks plus native Windows process-tree qualification."""
import hashlib
import importlib.util
import io
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import zipfile
from contextlib import redirect_stdout
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import publish_report
import failed_job_report
import runtime
import validate_windows
import windows_job
import validate_linux
import trace_mark_metadata

import check_minimum_rust


def check_ci_step_keys(content):
    """Guard direct mapping keys in this repository's six-space CI step lists.

    This focused regression check complements actionlint; it is not a YAML parser.
    Run-block contents and nested env/with keys have deeper indentation.
    """
    keys = None
    for number, line in enumerate(content.splitlines(), 1):
        first = re.match(r"^      - ([A-Za-z_-]+):", line)
        if first:
            keys = {first[1]}
            continue
        field = re.match(r"^        ([A-Za-z_-]+):", line)
        if keys is not None and field:
            if field[1] in keys:
                raise ValueError(f"Duplicate CI step key {field[1]} at line {number}")
            keys.add(field[1])
        elif line.strip() and not line.startswith("        "):
            keys = None


class Contracts(unittest.TestCase):
    def test_reader_comparison_rejects_output_aliases_to_runtime_files(self):
        comparison = Path(__file__).resolve().parents[1] / 'compare-reader.py'
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            inputs = {root / 'baseline': b'baseline', root / 'candidate': b'candidate',
                      root / 'pdfium': b'engine'}
            for path, content in inputs.items():
                path.write_bytes(content)
            hardlink = root / 'engine-alias.json'
            os.link(root / 'pdfium', hardlink)
            outputs = [*inputs, hardlink]
            if os.name != 'nt':
                symlink = root / 'candidate-alias.json'
                symlink.symlink_to(root / 'candidate')
                outputs.append(symlink)
            for output in outputs:
                with self.subTest(output=output.name):
                    result = subprocess.run(
                        [sys.executable, comparison, '--baseline', root / 'baseline',
                         '--candidate', root / 'candidate', '--pdfium', root / 'pdfium',
                         '--output', output, '--repeat', '3', '--case', '50-office'],
                        capture_output=True, text=True, timeout=15)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertIn('--output must not identify a benchmark executable', result.stderr)
                    self.assertEqual({path: path.read_bytes() for path in inputs}, inputs)

    def test_runtime_download_refreshes_expired_asset_redirect(self):
        url = 'https://github.com/example/example/releases/download/v1/runtime.zip'
        fixture = io.BytesIO()
        with zipfile.ZipFile(fixture, 'w') as archive:
            archive.writestr('bin/tool.exe', b'fixture executable')
        original = fixture.getvalue()
        pinned = hashlib.sha256(original).hexdigest()
        with tempfile.TemporaryDirectory() as directory:
            for valid in (True, False):
                path = Path(directory) / str(valid)
                content = original if valid else b'different archive bytes'
                expired = urllib.error.HTTPError(
                    'https://release-assets.githubusercontent.com/expired', 618, 'jwt:expired', {}, io.BytesIO(),
                )
                with self.subTest(valid=valid), \
                        patch.object(runtime, 'RUNTIMES', {'tool': (url, pinned, 'tool.exe')}), \
                        patch.object(runtime.urllib.request, 'urlopen',
                                     side_effect=[expired, io.BytesIO(content)]) as open_url:
                    if valid:
                        result = runtime.prepare(path)
                        self.assertEqual(Path(result['tool']).read_bytes(), b'fixture executable')
                        self.assertEqual(result['tool_archive_sha256'], pinned)
                    else:
                        with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
                            runtime.prepare(path)
                        self.assertFalse((path / 'runtimes.json').exists())
                    self.assertEqual(open_url.call_count, 2)
                    plain, renewed = [call.args[0] for call in open_url.call_args_list]
                    self.assertEqual(plain, url)
                    self.assertTrue(renewed.startswith(url + '?'))

    def test_runtime_download_retries_only_expired_redirect_and_only_once(self):
        url = 'https://github.com/example/example/releases/download/v1/runtime.zip'
        for code, reason, calls in ((403, 'Forbidden', 1), (618, 'jwt:expired', 2)):
            errors = [urllib.error.HTTPError(url, code, reason, {}, io.BytesIO()) for _ in range(calls)]
            with self.subTest(code=code), tempfile.TemporaryDirectory() as directory, \
                    patch.object(runtime, 'RUNTIMES', {'tool': (url, '0' * 64, 'tool.exe')}), \
                    patch.object(runtime.urllib.request, 'urlopen', side_effect=errors) as open_url:
                root = Path(directory) / 'runtime'
                with self.assertRaises(urllib.error.HTTPError) as failure:
                    runtime.prepare(root)
                failure.exception.close()
                self.assertEqual(open_url.call_count, calls)
                self.assertFalse((root / 'runtimes.json').exists())

    def registration_checker(self):
        path = Path(__file__).resolve().parents[1] / 'check-windows-registration.py'
        spec = importlib.util.spec_from_file_location('registration_check', path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    def test_registration_diagnostics_preserve_strict_snapshot_predicate(self):
        check = self.registration_checker().assert_shared_snapshot_restored
        with redirect_stdout(io.StringIO()) as output:
            check('fixture', [('owned', 'value', 1)], [('owned', 'value', 1)], 'owned')
            check('fixture', None, [], 'owned')
        self.assertEqual(output.getvalue(), '')
        with redirect_stdout(io.StringIO()) as output, self.assertRaises(AssertionError):
            check('fixture', None, None, 'owned')
        receipt = json.loads(output.getvalue().split(' ', 1)[1])
        self.assertTrue(receipt['before_absent'] and receipt['after_absent'])
        self.assertEqual(receipt['changed_values'], 0)

    def test_registration_diagnostics_detect_mutations_without_printing_names_or_values(self):
        check = self.registration_checker().assert_shared_snapshot_restored
        before = [('private-name', 'private-value', 1), ('owned', b'old-secret', 3)]
        after = [('added-private-name', 'added-private-value', 1), ('owned', b'new-secret', 3)]
        with redirect_stdout(io.StringIO()) as output, self.assertRaises(AssertionError):
            check('fixture', before, after, 'owned')
        receipt = json.loads(output.getvalue().split(' ', 1)[1])
        self.assertEqual(receipt['changed_values'], 3)
        self.assertEqual({x['change'] for x in receipt['changes']}, {'added', 'removed', 'modified'})
        self.assertEqual(sum(x['owned'] for x in receipt['changes']), 1)
        for text in ['private-name', 'private-value', 'old-secret', 'new-secret']:
            self.assertNotIn(text, output.getvalue())
        self.assertTrue(all(len(x['name_sha256']) == 64 for x in receipt['changes']))

    def test_registration_diagnostic_bounds_detail_without_hiding_failure(self):
        check = self.registration_checker().assert_shared_snapshot_restored
        after = [(str(index), 'value', 1) for index in range(100)]
        with redirect_stdout(io.StringIO()) as output, self.assertRaises(AssertionError):
            check('fixture', [], after, 'owned')
        receipt = json.loads(output.getvalue().split(' ', 1)[1])
        self.assertEqual(receipt['changed_values'], 100)
        self.assertEqual(len(receipt['changes']), 32)
        self.assertEqual(receipt['omitted_changes'], 68)

    def test_metadata_diagnostic_stops_at_first_failure_without_retry(self):
        calls = []
        def runner(command, **kwargs):
            calls.append(command)
            return subprocess.CompletedProcess(command, 101)
        with redirect_stdout(io.StringIO()) as output:
            code = trace_mark_metadata.repeat_cases(['generated-fixture'], 32, runner=runner)
        self.assertEqual(code, 101)
        self.assertEqual(len(calls), 1)
        self.assertIn('stopping without retry', output.getvalue())

    def test_metadata_diagnostic_budget_exhaustion_is_incomplete_not_pass(self):
        ticks = iter([0, 0, 211])
        calls = []
        def runner(command, **kwargs):
            calls.append(command)
            return subprocess.CompletedProcess(command, 0)
        with redirect_stdout(io.StringIO()) as output:
            code = trace_mark_metadata.repeat_cases(['generated-fixture'], 32, runner=runner,
                                                    clock=lambda: next(ticks))
        self.assertEqual(code, 124)
        self.assertEqual(len(calls), 1)
        self.assertIn('INCOMPLETE', output.getvalue())

    def minimum_fixture(self, root, version='1.92'):
        source = root / 'source'
        source.mkdir()
        (source / 'Cargo.toml').write_text('[package]\nrust-version = ' + json.dumps(version) + '\n')
        return source

    def test_minimum_check_rejects_wrong_source_before_any_compiler_command(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = self.minimum_fixture(root)
            with patch.object(check_minimum_rust, 'git', return_value='different'), \
                    patch.object(check_minimum_rust, 'native_admission'):
                report = check_minimum_rust.check(source, 'requested', root / 'report',
                                                 runner=lambda *args: self.fail('Compiler must not run'))
            self.assertEqual(report['status'], 'FAIL')
            self.assertFalse(report['checks'])
            self.assertIn('clean source', report['error'])

    def test_minimum_check_never_calls_newer_compiler_a_minimum_pass(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = self.minimum_fixture(root)
            def runner(command, source, env, log, timeout):
                host = 'x86_64-pc-windows-msvc' if os.name == 'nt' else 'x86_64-unknown-linux-gnu'
                log.write_text('rustc 1.99.0 (fixture)\nhost: ' + host + '\n')
                return 0
            with patch.object(check_minimum_rust, 'git', side_effect=lambda source, *args: 'requested' if args[0] == 'rev-parse' else ''), \
                    patch.object(check_minimum_rust, 'native_admission'), \
                    patch.object(check_minimum_rust.shutil, 'which', side_effect=lambda name: name):
                report = check_minimum_rust.check(source, 'requested', root / 'report', runner)
            self.assertEqual(report['status'], 'FAIL')
            self.assertIn('Actual compiler version', report['error'])
            self.assertFalse(any(c['name'].startswith('check-') for c in report['checks']))

    def test_minimum_check_retains_failed_compiler_result_and_cleans_private_target(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = self.minimum_fixture(root)
            targets = []
            def runner(command, source, env, log, timeout):
                targets.append(Path(env['CARGO_TARGET_DIR']))
                self.assertEqual(env['CARGO_BUILD_JOBS'], '1')
                self.assertEqual(env['RUSTUP_TOOLCHAIN'], '1.92.0')
                self.assertEqual(env['RUSTC'], 'rustc')
                self.assertEqual(env['RUSTC_WRAPPER'], '')
                self.assertEqual(env['RUSTC_WORKSPACE_WRAPPER'], '')
                host = 'x86_64-pc-windows-msvc' if os.name == 'nt' else 'x86_64-unknown-linux-gnu'
                self.assertEqual(env['CARGO_BUILD_TARGET'], host)
                if 'check' in command:
                    self.assertEqual(command[command.index('--target') + 1], host)
                log.write_text('rustc 1.92.0 (fixture)\nhost: ' + host + '\n')
                return 42 if 'check' in command else 0
            with patch.object(check_minimum_rust, 'git', side_effect=lambda source, *args: 'requested' if args[0] == 'rev-parse' else ''), \
                    patch.object(check_minimum_rust, 'native_admission'), \
                    patch.object(check_minimum_rust.shutil, 'which', side_effect=lambda name: name), \
                    patch.dict(os.environ, {'RUSTC': 'newer-compiler', 'RUSTC_WRAPPER': 'wrapper',
                                            'CARGO_BUILD_TARGET': 'different-cross-target'}):
                report = check_minimum_rust.check(source, 'requested', root / 'report', runner)
            self.assertEqual(report['status'], 'FAIL')
            self.assertEqual(report['checks'][-1]['exit_code'], 42)
            self.assertEqual(json.loads((root / 'report/report.json').read_text())['status'], 'FAIL')
            self.assertTrue((root / 'report/check-all-targets.log').exists())
            self.assertTrue(targets and all(not p.exists() for p in targets))

    def test_minimum_version_does_not_accept_toolchain_alias_or_command_text(self):
        for value in ['stable', 'nightly', '1.92;echo invalid', '1.92-beta', '1']:
            with self.subTest(value=value), tempfile.TemporaryDirectory() as folder:
                source = self.minimum_fixture(Path(folder), value)
                with self.assertRaises(ValueError):
                    check_minimum_rust.minimum_toolchain(source)

    def test_job_memory_metrics_preserve_committed_peak_and_limit(self):
        class Kernel:
            def QueryInformationJobObject(self, job, info, pointer, length, returned):
                self_outer.assertEqual((job, info, length, returned),
                                       (123, 9, windows_job.C.sizeof(windows_job.EXTENDED_LIMITS), None))
                usage = windows_job.C.cast(pointer, windows_job.C.POINTER(windows_job.EXTENDED_LIMITS)).contents
                usage.JobMemoryLimit = 2 * 1024 ** 3
                usage.PeakJobMemoryUsed = 1900000000
                usage.PeakProcessMemoryUsed = 1700000000
                usage.BasicLimitInformation.LimitFlags = 0x2200
                return 1
        self_outer = self
        data = windows_job.memory_metrics(Kernel(), 123)
        self.assertEqual(data['status'], 'observed')
        self.assertEqual(data['job_memory_limit_bytes'], 2 * 1024 ** 3)
        self.assertEqual(data['peak_job_memory_bytes'], 1900000000)
        self.assertEqual(data['peak_process_memory_bytes'], 1700000000)
        self.assertEqual(data['limit_flags'], 0x2200)
        self.assertIn('not RSS', data['measurement'])

    def test_unavailable_job_memory_is_not_reported_as_zero_usage(self):
        class Kernel:
            def QueryInformationJobObject(self, *args):
                return 0
        with patch.object(windows_job.C, 'get_last_error', return_value=5, create=True):
            data = windows_job.memory_metrics(Kernel(), 123)
        self.assertEqual(data['status'], 'unavailable')
        self.assertEqual(data['windows_error'], 5)
        self.assertNotIn('peak_job_memory_bytes', data)

    def test_ci_step_keys_are_unique(self):
        source = Path(__file__).resolve().parents[2]
        check_ci_step_keys((source / '.github/workflows/ci.yml').read_text())

    def test_step_key_guard_detects_lost_summary_boundary(self):
        valid = """      - name: Retain runtime
        run: |
          echo staged
      - name: Summary
        if: always()
        run: |
          echo summary
"""
        check_ci_step_keys(valid)
        with self.assertRaisesRegex(ValueError, 'Duplicate CI step key run'):
            check_ci_step_keys(valid.replace('      - name: Summary\n', ''))

    def test_print_benchmarks_are_artifacts_only_in_desktop_lanes(self):
        report = Path('artifacts') / 'print-benchmark.json'
        linux = validate_linux.plan(Path('source'), Path('binary'), Path('pdfium'), Path('qpdf'),
                                    'Xvfb', print_report=report)
        windows = validate_windows.plan(Path('source'), Path('binary'), 'pdfium', 'qpdf', 'desktop',
                                        print_report=report)
        for name, checks in [('native-print', linux), ('windows-print', windows)]:
            command = next(command for check, command, _ in checks if check == name)
            self.assertIn('--stress', command)
            self.assertEqual(command[command.index('--benchmark-report') + 1], str(report))
        self.assertFalse(any(name == 'native-print' for name, _, _ in
                             validate_linux.plan(Path('s'), Path('b'), Path('p'), Path('q'),
                                                 'Xvfb', desktop=False)))
        self.assertFalse(any(name == 'windows-print' for name, _, _ in
                             validate_windows.plan(Path('s'), Path('b'), 'p', 'q', 'service')))

    def test_archive_paths(self):
        for value in ('../outside', '/root', 'C:/outside', 'bin/../../file', '..\\outside'):
            with self.assertRaises(ValueError):
                runtime.safe_member(value)
        self.assertEqual(str(runtime.safe_member('qpdf/bin/qpdf.exe')), 'qpdf/bin/qpdf.exe')

    def test_no_false_pass_or_wrong_commit(self):
        commit = 'a' * 40
        report = dict(schema=1, source_commit=commit, lane='self-hosted', status='PASS', checks=[])
        with self.assertRaises(ValueError):
            publish_report.validate(report, commit, 'self-hosted')
        report['status'] = 'QUEUED'
        with self.assertRaises(ValueError):
            publish_report.validate(report, commit, 'self-hosted')
        publish_report.validate(report, commit, 'self-hosted', allow_pending=True)
        report['status'] = 'PASS'
        report['checks'] = [dict(name='build', status='PASS')]
        publish_report.validate(report, commit, 'self-hosted')
        for sha, lane in [('b' * 40, 'self-hosted'), (commit, 'hosted')]:
            with self.assertRaises(ValueError):
                publish_report.validate(report, sha, lane)
        report['checks'].append(dict(name='reader', status='SKIP'))
        with self.assertRaises(ValueError):
            publish_report.validate(report, commit, 'self-hosted')

    def test_cancellation_does_not_claim_qualification_or_hide_failures(self):
        env = dict(VALIDATED_COMMIT='a'*40, VALIDATION_REF='main', VALIDATION_LANE='hosted',
                   GITHUB_RUN_ATTEMPT='1', VALIDATION_RESULT='cancelled', GITHUB_REPOSITORY='fixture/repo', GITHUB_RUN_ID='1')
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            report = failed_job_report.finalize(folder, env)
            self.assertEqual(report['status'], 'CANCELLED')
            publish_report.validate(report, 'a'*40, 'hosted')
            for status, checks, expected in [
                ('FAIL', [dict(name='build', status='PASS')], 'CANCELLED'),
                ('FAIL', [dict(name='build', status='FAIL')], 'FAIL'),
                ('PASS', [dict(name='build', status='PASS')], 'PASS'),
            ]:
                report.update(status=status, checks=checks)
                report.pop('error', None)
                (folder / 'report.json').write_text(json.dumps(report))
                final = failed_job_report.finalize(folder, env)
                self.assertEqual(final['status'], expected)
                publish_report.validate(final, 'a'*40, 'hosted')
            report.update(status='CANCELLED', checks=[dict(name='build', status='FAIL')])
            with self.assertRaises(ValueError):
                publish_report.validate(report, 'a'*40, 'hosted')

    def test_service_has_no_desktop_actions_and_uses_native_build_script(self):
        plan = validate_windows.plan(Path('source'), Path('target/dpdf.exe'), 'pdfium.dll', 'qpdf.exe', 'service')
        names = [name for name, _, _ in plan]
        self.assertIn('user-registration', names)
        self.assertIn('aliases', names)
        self.assertIn('review', names)
        self.assertIn('geometry', names)
        self.assertIn('block-probe', names)
        self.assertIn('engine-paths', names)
        self.assertIn('page-units', names)
        staged = next(command for name, command, _ in plan if name == 'staged-reader')
        self.assertEqual(staged[staged.index('--qpdf') + 1], 'qpdf.exe')
        self.assertNotIn('windows-print', names)
        self.assertNotIn('passwords', names)
        self.assertFalse(any(name.startswith('clipboard-') for name in names))
        self.assertFalse(any(name.startswith('document-tabs-') for name in names))
        self.assertFalse(any(name.startswith('viewport-') for name in names))
        self.assertFalse(any(name.startswith('physical-reader-') for name in names))
        self.assertFalse(any(name.startswith('native-file-drop-') for name in names))
        self.assertIn('source/build.ps1', [str(arg).replace('\\', '/') for arg in plan[0][1]])
        for name, command, _ in plan:
            if name in ('reader', 'pages', 'marks', 'overlays', 'page-units', 'review', 'aliases'):
                self.assertIn('--binary', command)
        desktop = validate_windows.plan(Path('source'), Path('binary'), 'pdfium', 'qpdf', 'desktop')
        self.assertIn('windows-print', [name for name, _, _ in desktop])
        clipboard = [command for name, command, _ in desktop if name.startswith('clipboard-')]
        self.assertEqual(len(clipboard), 6)
        self.assertTrue(all('--allow-native-clipboard' in command for command in clipboard))
        tabs = [command for name, command, _ in desktop if name.startswith('document-tabs-')]
        self.assertEqual(len(tabs), 3)
        self.assertTrue(all('--pdfium' in command and '--scale' in command for command in tabs))
        physical = [command for name, command, _ in desktop if name.startswith('physical-reader-')]
        self.assertEqual(len(physical), 3)
        self.assertTrue(all('--qpdf' in command and '--scale' in command for command in physical))
        viewport = [command for name, command, _ in desktop if name.startswith('viewport-')]
        self.assertEqual(len(viewport), 3)
        drops = [command for name, command, _ in desktop if name.startswith('native-file-drop-')]
        self.assertEqual(len(drops), 3)
        self.assertTrue(all('--allow-native-input' in command for command in drops))

    def test_block_probe_report_keeps_exact_identity_and_unqualified_scope(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'probe.json'
            report = dict(scope='generated_rust_block_probe_only', binary_sha256='fixture-hash',
                          qualified_for_secure_export=False, dPDF_secure_export_enabled=False,
                          requested_cases=list(range(32)), status='INCOMPLETE', cases=[], refusals=[])
            path.write_text(json.dumps(report))
            self.assertEqual(validate_windows.load_block_report(path, 'fixture-hash')['status'], 'INCOMPLETE')
            with self.assertRaises(ValueError):
                validate_windows.load_block_report(path, 'other-build')
            report['status'] = 'PASS'
            path.write_text(json.dumps(report))
            with self.assertRaises(ValueError):
                validate_windows.load_block_report(path, 'fixture-hash')
            report.update(cases=[dict(case=i) for i in range(32)], refusals=[dict(case=name) for name in validate_windows.BLOCK_REFUSALS],
                          graph_cases=[dict(case='indirect-resources')])
            path.write_text(json.dumps(report))
            self.assertEqual(validate_windows.load_block_report(path, 'fixture-hash')['status'], 'PASS')
            report['refusals'][-1] = dict(case='catalog-stream')
            path.write_text(json.dumps(report))
            with self.assertRaises(ValueError):
                validate_windows.load_block_report(path, 'fixture-hash')
            report['refusals'][-1] = dict(case=validate_windows.BLOCK_REFUSALS[-1])
            report['graph_cases'] = []
            path.write_text(json.dumps(report))
            with self.assertRaises(ValueError):
                validate_windows.load_block_report(path, 'fixture-hash')
            report['graph_cases'] = [dict(case='indirect-resources')]
            report['qualified_for_secure_export'] = True
            path.write_text(json.dumps(report))
            with self.assertRaises(ValueError):
                validate_windows.load_block_report(path, 'fixture-hash')

    def test_isolates_smoke_flags_and_data(self):
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with patch.dict(os.environ, {'DPDF_SMOKE_PASSWORD': 'secret', 'DPDF_TEST_NATIVE_PRINT': '1',
                                         'DPDF_DATA_DIR': 'personal', 'CARGO_BUILD_JOBS': '50', 'PYTHONOPTIMIZE': '2'}):
                env = validate_windows.environment(root, root / 'build')
            self.assertNotIn('DPDF_SMOKE_PASSWORD', env)
            self.assertNotIn('DPDF_TEST_NATIVE_PRINT', env)
            self.assertEqual(env['DPDF_DATA_DIR'], str(root / 'data'))
            self.assertEqual(env['CARGO_BUILD_JOBS'], '1')
            self.assertEqual(env['PYTHONOPTIMIZE'], '0')

    def test_report_branch_update_preserves_application_and_main(self):
        # Use disposable local Git repositories, with no credentials or hooks.
        script = Path(__file__).with_name('publish_report.py').resolve()
        env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM='1',
                   GITHUB_REPOSITORY='fixture/repo')
        with tempfile.TemporaryDirectory(prefix='dpdf-ci-publication-test-') as directory:
            root = Path(directory)
            repo, remote, artifact = root / 'repo', root / 'remote.git', root / 'artifact'
            artifact.mkdir()

            def git(path, *args):
                return subprocess.check_output(
                    ['git', '-C', str(path), '-c', 'core.hooksPath=' + os.devnull,
                     '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid', *args],
                    env=env, text=True, stderr=subprocess.DEVNULL).strip()

            for command in (['git', 'init', '--bare', str(remote)],
                            ['git', 'init', '-b', 'main', str(repo)]):
                subprocess.run(command, env=env, check=True, capture_output=True)
            (repo / 'application.rs').write_text('unchanged application\n')
            git(repo, 'add', 'application.rs')
            git(repo, 'commit', '-m', 'fixture')
            commit = git(repo, 'rev-parse', 'HEAD')
            git(repo, 'remote', 'add', 'origin', str(remote))
            git(repo, 'push', 'origin', 'main')
            report = dict(schema=1, source_commit=commit, lane='hosted', status='QUEUED', checks=[],
                          run_url=f"https://github.com/{env.get('GITHUB_REPOSITORY', 'fixture/local')}/actions/runs/123",
                          run_attempt='1')
            (artifact / 'README.md').write_text('Generated report\n')
            (artifact / 'actions-jobs.json').write_text('{}\n')
            command = [sys.executable, str(script), '--artifact', str(artifact), '--commit',
                       commit, '--lane', 'hosted', '--run', '123-1']
            (artifact / 'report.json').write_text(json.dumps(report))
            subprocess.run([*command, '--pending'], cwd=repo, env=env, check=True, capture_output=True)
            branch = 'validation/ci-windows-hosted-123-1'
            queued = git(remote, 'rev-parse', branch)
            report['status'] = 'FAIL'
            report['checks'] = [dict(name='clipboard-placement-1-5', status='FAIL')]
            (artifact / 'logs').mkdir()
            (artifact / 'logs' / 'clipboard-placement-1-5.log').write_text('Fixture scale mismatch\n')
            (artifact / 'bootstrap.log').write_text('Native startup failed.\n', encoding='utf-16')
            (artifact / 'report.json').write_text(json.dumps(report))
            subprocess.run(command, cwd=repo, env=env, check=True, capture_output=True)
            final = git(remote, 'rev-parse', branch)
            final_report = json.loads(git(remote, 'show', branch + ':docs/validation/automated/report.json'))
            self.assertIn('Native startup failed.', final_report['failure_logs'][0]['tail'])
            self.assertTrue(any(item['name'] == 'clipboard-placement-1-5' and 'Fixture scale mismatch' in item['tail']
                                for item in final_report['failure_logs']))
            self.assertNotEqual(queued, final)
            self.assertEqual(git(remote, 'rev-parse', final + '^'), queued)
            self.assertEqual(git(repo, 'rev-parse', 'HEAD'), commit)
            self.assertEqual(git(remote, 'rev-parse', 'main'), commit)
            self.assertEqual(git(remote, 'show', branch + ':application.rs'), 'unchanged application')
            changed = git(remote, 'diff', '--name-only', commit, final).splitlines()
            self.assertEqual(set(changed), {'docs/validation/automated/' + name for name in
                                           ('README.md', 'report.json', 'actions-jobs.json')})
            report['status'] = 'QUEUED'
            (artifact / 'report.json').write_text(json.dumps(report))
            attempt = subprocess.run([*command, '--pending'], cwd=repo, env=env, capture_output=True)
            self.assertNotEqual(attempt.returncode, 0)
            self.assertEqual(git(remote, 'rev-parse', branch), final)
            report.update(status='FAIL', run_attempt='0')
            (artifact / 'report.json').write_text(json.dumps(report))
            mismatch = subprocess.run(command, cwd=repo, env=env, capture_output=True)
            self.assertNotEqual(mismatch.returncode, 0)
            self.assertEqual(git(remote, 'rev-parse', branch), final)

    @unittest.skipUnless(os.name == 'nt', 'Native Windows clipboard opt-in guard')
    def test_clipboard_requires_explicit_opt_in(self):
        script = Path(__file__).resolve().parents[1] / 'check-clipboard.py'
        result = subprocess.run([sys.executable, str(script), '--marks'], capture_output=True,
                                text=True, timeout=10)
        self.assertEqual(result.returncode, 2)
        self.assertIn('--allow-native-clipboard', result.stderr)

    @unittest.skipUnless(os.name == 'nt', 'Native Windows pointer input opt-in guard')
    def test_file_drop_requires_explicit_opt_in(self):
        script = Path(__file__).resolve().parents[1] / 'check-windows-drop.py'
        env = dict(os.environ, DPDF_TEST_NATIVE_DISPLAY='1')
        result = subprocess.run([sys.executable, str(script), '--binary', 'unused.exe',
                                 '--pdfium', 'unused.dll'], env=env, capture_output=True,
                                text=True, timeout=10)
        self.assertEqual(result.returncode, 2)
        self.assertIn('--allow-native-input', result.stderr)

    @unittest.skipUnless(os.name == 'nt', 'Native Windows fixture sharing violation')
    def test_file_drop_workspace_waits_for_windows_log_release(self):
        import threading
        script = Path(__file__).resolve().parents[1] / 'check-windows-drop.py'
        spec = importlib.util.spec_from_file_location('drop_cleanup', script)
        drop = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(drop)
        handle = timer = None
        try:
            with drop.fixture_workspace() as directory:
                folder = Path(directory)
                handle = (folder / 'reader.log').open('wb')
                timer = threading.Timer(.3, handle.close)
                timer.start()
            self.assertFalse(folder.exists(), 'Fixture cleanup did not remove the released log')
        finally:
            if timer:
                timer.join(timeout=2)
            if handle:
                handle.close()

    @unittest.skipUnless(os.name == 'nt', 'Native Windows Job Object test')
    def test_timeout_kills_descendants(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            marker = root / 'escaped.txt'
            child = f"import time,pathlib;time.sleep(4);pathlib.Path({str(marker)!r}).write_text('escaped')"
            parent = 'import subprocess,sys,time;subprocess.Popen([sys.executable,"-c",sys.argv[1]]);time.sleep(30)'
            code = windows_job.run([sys.executable, '-c', parent, child], root, dict(os.environ), root / 'job.log', 1)
            self.assertEqual(code, 124)
            time.sleep(5)
            self.assertFalse(marker.exists(), 'Timed-out child escaped the Job Object')


if __name__ == '__main__':
    unittest.main()
