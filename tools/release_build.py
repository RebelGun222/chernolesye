"""Stamp a stable GitHub release version and validate/package desktop builds."""
import argparse
import re
from pathlib import Path
import zipfile

TAG = re.compile(r"v(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\Z")


def version_from_tag(tag):
    if not TAG.fullmatch(tag):
        raise ValueError(f"expected stable vMAJOR.MINOR.PATCH tag, got {tag!r}")
    return tag[1:]


def stamp_text(project, presets, tag):
    version = version_from_tag(tag)
    project, n = re.subn(r'^config/version="[^"\n]*"$', f'config/version="{version}"', project, flags=re.M)
    if not n:
        project, n = re.subn(r'^\[application\]$', f'[application]\n\nconfig/version="{version}"', project, flags=re.M)
    if n != 1:
        raise ValueError("expected one application version")
    for key in ('application/short_version', 'application/version'):
        presets, n = re.subn(r'^'+re.escape(key)+r'="[^"\n]*"$', f'{key}="{version}"', presets, flags=re.M)
        if n != 1:
            raise ValueError(f"expected exactly one {key}")
    return project, presets


def stamp(root, tag):
    project = root / 'godot/project.godot'
    presets = root / 'godot/export_presets.cfg'
    p, e = stamp_text(project.read_text(encoding='utf-8'), presets.read_text(encoding='utf-8'), tag)
    project.write_text(p, encoding='utf-8')
    presets.write_text(e, encoding='utf-8')


def windows_zip(build, target):
    exe = build / 'Chernolesye.exe'
    dll = build / 'navi_gd.dll'
    if not exe.is_file() or not dll.is_file() or not exe.stat().st_size or not dll.stat().st_size:
        raise ValueError('Windows release requires nonempty Chernolesye.exe and navi_gd.dll')
    files = [exe, *sorted(build.glob('*.dll'))]
    try:
        handle = target.open('xb')
    except FileExistsError as exc:
        raise ValueError('refusing to overwrite an existing archive') from exc
    try:
        with handle, zipfile.ZipFile(handle, 'w', compression=zipfile.ZIP_DEFLATED) as z:
            for path in files:
                z.write(path, path.name)
        with zipfile.ZipFile(target) as z:
            if z.testzip() is not None:
                raise ValueError('Windows archive CRC failed')
    except BaseException:
        target.unlink(missing_ok=True)
        raise


def check_macos(path):
    with zipfile.ZipFile(path) as z:
        if z.testzip() is not None:
            raise ValueError('macOS archive CRC failed')
        names = [name for name in z.namelist() if not name.endswith('/')]
        if not any('.app/Contents/MacOS/' in n for n in names):
            raise ValueError('missing macOS executable')
        if not any(n.endswith('/libnavi_gd.dylib') for n in names):
            raise ValueError('missing Rust dylib')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)
    p = sub.add_parser('stamp')
    p.add_argument('tag')
    p.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[1])
    p = sub.add_parser('windows-zip')
    p.add_argument('build', type=Path)
    p.add_argument('target', type=Path)
    p = sub.add_parser('check-macos')
    p.add_argument('archive', type=Path)
    args = parser.parse_args()
    try:
        if args.command == 'stamp':
            stamp(args.root, args.tag)
        elif args.command == 'windows-zip':
            windows_zip(args.build, args.target)
        else:
            check_macos(args.archive)
    except (ValueError, OSError, zipfile.BadZipFile) as exc:
        parser.exit(1, f'Release validation failed: {exc}\n')


if __name__ == '__main__':
    main()
