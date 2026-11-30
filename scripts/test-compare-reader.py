#!/usr/bin/env python3
"""Exercise the comparison report with deterministic reader measurements."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class ReaderComparison(unittest.TestCase):
    def test_threshold_and_zero_baseline(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            for role, timings in [('baseline', (1, 100, 0, 0)),
                                  ('candidate', (1.1, 111, 1, 0))]:
                first, page, last, zoom = timings
                measurements = dict(first_page_ready_ms=first, cache_bytes=64, cache_budget_bytes=128,
                                    comparison=dict(geometry_matches_loaded=True),
                                    samples=[dict(name=name, render_ms=value) for name, value in
                                             [('page_7', page), ('last_page', last), ('zoom', zoom)]])
                executable = folder / role
                executable.write_text(f'#!{sys.executable}\nprint({json.dumps(measurements)!r})\n')
                executable.chmod(0o755)
            engine = folder / 'pdfium'
            engine.write_bytes(b'fixture')
            output = folder / 'comparison.json'
            subprocess.run([sys.executable, Path(__file__).with_name('compare-reader.py'),
                            '--baseline', folder / 'baseline', '--candidate', folder / 'candidate',
                            '--pdfium', engine, '--repeat', '3', '--case', '50-office',
                            '--output', output], check=True, capture_output=True, timeout=30)
            report = json.loads(output.read_text())
            case, = report['cases']
            self.assertEqual(report['status'], 'INVESTIGATE')
            self.assertAlmostEqual(case['change_percent']['first_page_ready_ms'], 10)
            self.assertNotIn('last_page_ms', case['change_percent'])
            # Peak process memory depends on the platform and interpreter.
            self.assertEqual(set(case['investigate']) - {'process_peak_kib'}, {'page_7_ms', 'last_page_ms'})


if __name__ == '__main__':
    unittest.main()
