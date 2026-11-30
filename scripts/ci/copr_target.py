"""Resolve dPDF COPR routing from the immutable release source."""
import json
import re
import subprocess


DEFAULT_COPR_PROJECT = 'zvegelj/dpdf'
COPR_PROJECTS = (DEFAULT_COPR_PROJECT, 'zvegelj/apps')


def configured_copr_project(policy):
    if not isinstance(policy, dict):
        raise ValueError('Invalid dPDF build-routing policy')
    project = policy.get('copr_project', DEFAULT_COPR_PROJECT)
    if project not in COPR_PROJECTS:
        raise ValueError('Unexpected dPDF COPR project in the release source')
    return project


def release_copr_project(repository, commit):
    """Resolve the publication destination from the immutable dPDF source."""
    if not re.fullmatch(r'[a-f0-9]{40}', commit):
        raise ValueError('COPR routing requires an exact source commit')
    path = 'ops/build-routing.json'
    command = ['git', '-C', str(repository)]
    if not subprocess.check_output([*command, 'ls-tree', '--name-only', commit, '--', path],
                                   text=True).strip():
        return DEFAULT_COPR_PROJECT
    policy = json.loads(subprocess.check_output([*command, 'show', f'{commit}:{path}'], text=True))
    return configured_copr_project(policy)
