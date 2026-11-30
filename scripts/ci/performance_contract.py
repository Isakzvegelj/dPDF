#!/usr/bin/env python3
"""Record existing reader benchmarks and compare repeatable workload results."""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
from time import perf_counter

ROOT = Path(__file__).resolve().parents[2]
POLICY = ROOT / 'engineering/policy.json'


def digest(path):
    with Path(path).open('rb') as stream:
        return sha256(stream.read()).hexdigest()


def capture(args, policy):
    if not re.fullmatch(r'[0-9a-f]{40}', args.source):
        raise ValueError('Capture requires the exact source commit from the build receipt')
    if args.samples < policy['minimum_samples']:
        raise ValueError('Capture has fewer repetitions than the minimum')
    runtime = args.binary.resolve()
    fixture = args.fixture.resolve()
    engine = args.pdfium.resolve()
    before = digest(fixture)
    env = dict(os.environ, DPDF_PDFIUM_LIBRARY=str(engine))
    command = [runtime, '--benchmark-reader', fixture]
    subprocess.run(command, env=env, check=True, capture_output=True, timeout=90)
    samples = []
    for _ in range(args.samples):
        started = perf_counter()
        result = subprocess.run(command, env=env, check=True, capture_output=True, text=True, timeout=90)
        duration = (perf_counter() - started) * 1000
        data = json.loads(result.stdout)
        samples.append({name: data[name] for name in policy['metrics'] if name != 'reader_process_ms'}
                       | {'reader_process_ms': duration})
    if digest(fixture) != before:
        raise ValueError('Benchmark changed the input document')
    return {
        'schema': 1,
        'source': args.source, 'binary_sha256': digest(runtime),
        'workload': {'fixture_sha256': before, 'command': 'dpdf --benchmark-reader', 'cache': 'warm'},
        'environment': {'machine': args.machine, 'os': platform.platform(), 'architecture': platform.machine(),
                        'compiler': args.compiler, 'pdfium_sha256': digest(engine)},
        'samples': samples,
    }


def compare(reference, candidate, policy):
    if reference['schema'] != 1 or candidate['schema'] != 1:
        raise ValueError('Unsupported benchmark receipt schema')
    for key in ('workload', 'environment'):
        if not reference[key] or reference[key] != candidate[key]:
            raise ValueError(f'Benchmark {key} differs')
    if any(len(report['samples']) < policy['minimum_samples'] for report in (reference, candidate)):
        raise ValueError('Insufficient repeated measurements')
    medians = {}
    regressions = []
    for name, maximum_fraction in policy['metrics'].items():
        values = [[sample[name] for sample in report['samples']] for report in (reference, candidate)]
        if any(not isinstance(value, (float, int)) or isinstance(value, bool)
               or not math.isfinite(value) or value <= 0 for trials in values for value in trials):
            raise ValueError(f'{name}: invalid measurement')
        old, new = (statistics.median(trials) for trials in values)
        fraction = (new - old) / old
        medians[name] = {'reference': old, 'candidate': new, 'fraction': fraction}
        at_tolerance = math.isclose(fraction, maximum_fraction, rel_tol=1e-12, abs_tol=1e-12)
        if fraction > maximum_fraction and not at_tolerance:
            regressions.append(name)
    return {'schema': 1, 'status': 'FAIL' if regressions else 'PASS',
            'reference': reference['source'], 'candidate': candidate['source'],
            'medians': medians, 'regressions': regressions}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest='mode', required=True)
    collect = modes.add_parser('capture')
    for name in ('binary', 'pdfium', 'fixture'):
        collect.add_argument('--' + name, type=Path, required=True)
    for name in ('source', 'machine', 'compiler'):
        collect.add_argument('--' + name, required=True)
    collect.add_argument('--samples', type=int, default=5)
    comparison = modes.add_parser('compare')
    comparison.add_argument('--reference', type=Path, required=True)
    comparison.add_argument('--candidate', type=Path, required=True)
    for mode in (collect, comparison):
        mode.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    policy = json.loads(POLICY.read_text())['performance']
    try:
        inputs = (args.binary, args.fixture, args.pdfium) if args.mode == 'capture' else (
            args.reference, args.candidate)
        if args.output.exists() and any(args.output.samefile(path) for path in inputs):
            raise ValueError('Choose a report output separate from the benchmark inputs')
        data = capture(args, policy) if args.mode == 'capture' else compare(
            json.loads(args.reference.read_text()), json.loads(args.candidate.read_text()), policy
        )
        args.output.write_text(json.dumps(data, indent=2) + '\n', encoding='utf-8')
    except (KeyError, ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f'{error}\n')
    print(json.dumps(data, separators=(',', ':')))
    return int(data.get('status') == 'FAIL')


if __name__ == '__main__':
    raise SystemExit(main())
