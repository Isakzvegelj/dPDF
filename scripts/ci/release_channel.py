"""Version identity for dPDF publication. The 0rig controller selects versions."""
import re


def release_channel(version):
    if re.fullmatch(r'0\.1\.\d+', version):
        if not re.fullmatch(r'0\.1\.\d{1,2}', version):
            raise ValueError('Three-digit preview patch numbers are not used; ask the owner')
        return 'development-preview'
    if re.fullmatch(r'(?:(?:0|[1-9]\d*)\.[13579]|[1-9]\d*\.0)\.0-beta\.[1-9]\d*', version):
        return 'beta'
    if version != '0.0.0' and re.fullmatch(r'(?:0|[1-9]\d*)\.[02468]\.(?:0|[1-9]\d?)', version):
        return 'stable'
    raise ValueError('Version does not identify a configured dPDF release channel')


def tag_channel(tag):
    if not isinstance(tag, str) or not tag.startswith('v'):
        raise ValueError('Release identity requires an existing version tag')
    return release_channel(tag[1:])


def tag_version(tag):
    tag_channel(tag)
    version, _, serial = tag[1:].partition('-beta.')
    base = tuple(int(part) for part in version.split('.'))
    return (*base, 0, int(serial)) if serial else (*base, 1, 0)


def rpm_version(version):
    release_channel(version)
    return version.replace('-beta.', '~beta.')


def is_release_tag(tag):
    try:
        tag_channel(tag)
    except ValueError:
        return False
    return True
