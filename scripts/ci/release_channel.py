"""Version identity for dPDF publication. The 0rig controller selects versions."""
import json
import re
import subprocess


DEFAULT_COPR_PROJECT = 'zvegelj/dpdf'
COPR_PROJECTS = (DEFAULT_COPR_PROJECT, 'zvegelj/apps')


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
    if not isinstance(policy, dict):
        raise ValueError('Invalid dPDF build-routing policy')
    project = policy.get('copr_project', DEFAULT_COPR_PROJECT)
    if project not in COPR_PROJECTS:
        raise ValueError('Unexpected dPDF COPR project in the release source')
    return project


def release_channel(version):
    if re.fullmatch(r'0\.1\.\d+', version):
        if not re.fullmatch(r'0\.1\.\d{1,2}', version):
            raise ValueError('Three-digit preview patch numbers are not used; ask the owner')
        return 'development-preview'
    if version != '0.0.0' and re.fullmatch(r'(?:0|[1-9]\d*)\.[02468]\.(?:0|[1-9]\d?)', version):
        return 'stable'
    raise ValueError('Version does not identify a configured dPDF release channel')


def tag_channel(tag):
    if not isinstance(tag, str) or not tag.startswith('v'):
        raise ValueError('Release identity requires an existing version tag')
    return release_channel(tag[1:])


def tag_version(tag):
    tag_channel(tag)
    return tuple(int(part) for part in tag[1:].split('.'))


def is_release_tag(tag):
    try:
        tag_channel(tag)
    except ValueError:
        return False
    return True
