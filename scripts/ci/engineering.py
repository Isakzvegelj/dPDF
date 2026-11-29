#!/usr/bin/env python3
"""Verify dPDF source and existing lane reports using a trusted policy checkout."""
import argparse
from datetime import datetime
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import subprocess

from check_pr_policy import path_problems

ROOT = Path(__file__).resolve().parents[2]
LANES = {'linux', 'windows-hosted', 'windows-desktop'}
HASH = re.compile(r'^[0-9a-f]{64}$')
SOURCE = re.compile(r'^[0-9a-f]{40}$')
MAX_DOCUMENT = 2 * 1024 * 1024
MAX_SUITE_LOG = 16 * 1024 * 1024
CHECK_NAME = re.compile(r'^[a-z0-9][a-z0-9-]{0,79}$')
WINDOWS_PREFLIGHT = {'ci-contract', 'powershell-syntax'}


def load_json(path):
    with Path(path).open('rb') as stream:
        data = stream.read(MAX_DOCUMENT + 1)
    if len(data) > MAX_DOCUMENT:
        raise ValueError('Verification input exceeds its size limit')
    return json.loads(data)


def digest(path):
    return sha256(Path(path).read_bytes()).hexdigest()


def git(repo, *args):
    return subprocess.check_output(
        ['git', '-C', str(repo), *args], text=True, encoding='utf-8', timeout=30,
    ).rstrip('\n')


def revision(repo, value):
    return git(repo, 'rev-parse', '--verify', '--end-of-options', value + '^{commit}')


def tree_paths(repo, head):
    for row in git(repo, 'ls-tree', '-rz', head).split('\0'):
        if row:
            identity, path = row.split('\t', 1)
            mode, kind, object_id = identity.split(' ')
            yield path, (mode, kind, object_id)


def source_blob(repo, object_id):
    if int(git(repo, 'cat-file', '-s', object_id)) > MAX_DOCUMENT:
        raise ValueError('Source file exceeds its verification size limit')
    return git(repo, 'cat-file', 'blob', object_id)


def protected(path, policy):
    return (
        path in policy['protected_files']
        or path.startswith(tuple(policy['protected_prefixes']))
        or any(re.search(pattern, path) for pattern in policy['protected_path_patterns'])
    )


def approved_review(review, head, author, owners):
    """An approval applies to one candidate and comes from an independent owner."""
    states = {}
    for item in review:
        login = item.get('user', {}).get('login') if item.get('user') else None
        if login and item.get('state') in {'APPROVED', 'CHANGES_REQUESTED', 'DISMISSED'}:
            states[login.casefold()] = item
    return any(
        login in owners and login != author.casefold()
        and item['state'] == 'APPROVED' and item.get('commit_id') == head
        for login, item in states.items()
    )


def source_violations(repo, base, head, policy, reviewed=False):
    ancestor = git(repo, 'merge-base', base, head)
    changed = set(git(repo, 'diff', '--name-only', '--no-renames', '-z', ancestor, head).split('\0')) - {''}
    parents = dict(tree_paths(repo, ancestor))
    files = dict(tree_paths(repo, head))
    problems = path_problems(sorted(files))
    if ancestor != base:
        problems.append('Candidate must include the reviewed base commit')
    for path in sorted(changed):
        if any(ord(char) < 32 or ord(char) == 127 for char in path):
            problems.append('A changed path contains a control character')
            continue
        if protected(path, policy):
            new_test = (
                path not in parents and path in files and files[path][0] == '100644'
                and re.fullmatch(policy['permitted_new_test_pattern'], path)
            )
            if not new_test and not reviewed:
                problems.append(f'{path}: protected change requires separate independent review')
        if path not in files:
            continue
        mode, kind, object_id = files[path]
        if protected(path, policy) and (mode not in {'100644', '100755'} or kind != 'blob'):
            problems.append(f'{path}: protected files must be ordinary files')
        if kind == 'blob' and path.endswith('.md') and (
            path.startswith('engineering/') or path in {'AGENTS.md', 'CLAUDE.md', 'CONTRIBUTING.md'}
        ):
            if re.search(policy['public_document_private_pattern'], source_blob(repo, object_id)):
                problems.append(f'{path}: contains a private path or credential form')
    for rule in policy['architecture']:
        pattern = re.compile(rule['pattern'])
        scope = rule.get('scope')
        paths = rule.get('paths', ())
        for path, (mode, kind, object_id) in files.items():
            if path not in paths and not (scope and path.startswith(scope) and path.endswith('.rs')):
                continue
            if kind != 'blob' or mode not in {'100644', '100755'}:
                problems.append(f'{path}: architectural source must be an ordinary file')
                continue
            if path in rule.get('permitted_paths', ()):
                continue
            count = len(pattern.findall(source_blob(repo, object_id)))
            maximum = rule['maximum_by_path'].get(path, 0)
            if count > maximum:
                problems.append(f'{path}: {rule["name"]} exceeds the approved footprint ({count} > {maximum})')
    return problems


def required_checks(contract, lane):
    return sorted(set(contract['lane_required'][lane]) | {
        test for group in contract['groups'] for test in group['verification'][lane]
    })


def execution_record(item):
    seconds = item.get('seconds')
    command = item.get('command')
    return (
        type(item.get('exit_code')) is int and item['exit_code'] == 0
        and isinstance(command, list) and bool(command)
        and all(isinstance(argument, str) for argument in command) and bool(command[0])
        and type(seconds) in (int, float) and math.isfinite(seconds) and seconds >= 0
    )


def finished_interval(report):
    try:
        start = datetime.fromisoformat(report['started_at'])
        end = datetime.fromisoformat(report['finished_at'])
    except (KeyError, TypeError, ValueError):
        return False
    return start.utcoffset() is not None and end.utcoffset() is not None and start <= end


def check_log(logs, name, nonempty):
    path = logs / (name + '.log')
    if logs.is_symlink() or path.is_symlink() or not path.is_file():
        return None
    with path.open('rb') as stream:
        data = stream.read(MAX_SUITE_LOG + 1)
    if len(data) > MAX_SUITE_LOG or (nonempty and not data):
        return None
    return sha256(data).hexdigest()


def verify_evidence(contract, lane, source, report, logs, run_url=None):
    problems, log_digests = [], {}
    if report.get('source_commit') != source:
        problems.append('Lane report source differs from the candidate')
    if lane == 'linux':
        if report.get('lane') != 'linux-hosted':
            problems.append('Lane report is not a Linux report')
    elif report.get('lane') != lane.removeprefix('windows-'):
        problems.append('Windows evidence is for a different lane')
    if report.get('status') != 'PASS':
        problems.append('Lane did not pass')
    if not HASH.fullmatch(str(report.get('binary_sha256'))):
        problems.append('Lane report has no executable digest')
    if not finished_interval(report):
        problems.append('Lane report has no complete execution interval')
    recorded_run = report.get('run_url')
    if not isinstance(recorded_run, str) or not recorded_run or (run_url and recorded_run != run_url):
        problems.append('Lane report has no matching run identity')
    checks = {}
    for item in report.get('checks', []):
        name = item.get('name')
        if not isinstance(name, str) or not CHECK_NAME.fullmatch(name) or name in checks:
            problems.append('Lane contains an invalid or duplicate check name')
        else:
            checks[name] = item
    required = set(required_checks(contract, lane))
    for name in sorted(required):
        item = checks.get(name)
        if not item:
            problems.append(f'{name}: required check missing')
            continue
        if item.get('status') != 'PASS' or item.get('optional_skips'):
            problems.append(f'{name}: required check did not fully execute and pass')
        # The existing Windows harness writes these logs before recording PASS.
        # Unlike ordinary child checks, it has never emitted a timing or command.
        preflight = lane.startswith('windows-') and name in WINDOWS_PREFLIGHT
        if not preflight and not execution_record(item):
            problems.append(f'{name}: missing successful process execution record')
        checksum = check_log(logs, name, nonempty=preflight)
        if checksum is None:
            problems.append(f'{name}: required check log is missing or unusable')
        else:
            log_digests[name] = checksum
    for name, item in sorted(checks.items()):
        if item.get('status') != 'PASS' and name not in required:
            problems.append(f'{name}: reported a result other than PASS')
    return problems, log_digests


def capability_evidence(contract, lane, report):
    executed = {}
    for check in report.get('checks', []):
        name = check.get('name')
        if name in executed:
            executed[name] = 'DUPLICATE'
        elif check.get('optional_skips'):
            executed[name] = 'INCOMPLETE'
        else:
            executed[name] = check.get('status', 'UNAVAILABLE')
    return [{
        'id': group['id'], 'requirements': group['requirements'],
        'checks': {name: executed.get(name, 'MISSING') for name in group['verification'][lane]},
        'acceptance_limits': group['limitations'],
    } for group in contract['groups']]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    source = commands.add_parser('source')
    source.add_argument('--repository', type=Path, default=ROOT)
    source.add_argument('--base', required=True)
    source.add_argument('--head', required=True)
    source.add_argument('--review-event', type=Path,
                        help='Trusted CI input containing current GitHub review records and PR author')
    source.add_argument('--output', type=Path)
    evidence = commands.add_parser('evidence')
    evidence.add_argument('--source', required=True)
    evidence.add_argument('--lane', choices=sorted(LANES), required=True)
    evidence.add_argument('--report', type=Path, required=True)
    evidence.add_argument('--run-url', help='Require the report from this specific CI run')
    evidence.add_argument('--output', type=Path)
    args = parser.parse_args()
    policy_file = ROOT / 'engineering/policy.json'
    contract_file = ROOT / 'engineering/behaviors.json'
    policy, contract = load_json(policy_file), load_json(contract_file)
    verifier = revision(ROOT, 'HEAD')
    result = {'schema': 1, 'verifier_commit': verifier, 'policy_sha256': digest(policy_file),
              'behaviors_sha256': digest(contract_file)}
    if args.command == 'source':
        base, head = (revision(args.repository, value) for value in (args.base, args.head))
        reviewed = False
        if args.review_event:
            review_event = load_json(args.review_event)
            reviewed = approved_review(review_event['reviews'], head, review_event['author'],
                                       set(policy['independent_policy_reviewers']))
        problems = source_violations(args.repository, base, head, policy, reviewed)
        result.update(source_commit=head, base_commit=base, protected_review=reviewed,
                      source_tree=git(args.repository, 'rev-parse', head + '^{tree}'))
    else:
        if not SOURCE.fullmatch(args.source):
            parser.error('Evidence requires the exact forty-character Git commit')
        report = load_json(args.report)
        problems, logs = verify_evidence(
            contract, args.lane, args.source, report, args.report.parent / 'logs', args.run_url
        )
        result.update(source_commit=args.source, lane=args.lane, report_sha256=digest(args.report),
                      binary_sha256=report.get('binary_sha256'), run_url=report.get('run_url'),
                      required=required_checks(contract, args.lane), log_sha256=logs,
                      capabilities=capability_evidence(contract, args.lane, report),
                      unqualified=report.get('unqualified', []))
    result.update(status='FAIL' if problems else 'PASS', failures=problems)
    text = json.dumps(result, indent=2, ensure_ascii=True) + '\n'
    if args.output:
        args.output.write_text(text, encoding='utf-8')
    print(text, end='')
    return int(bool(problems))


if __name__ == '__main__':
    raise SystemExit(main())
