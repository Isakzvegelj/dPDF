#!/usr/bin/env python3
"""Generate the local T09 printer fixtures without opening a dialog or sending a job."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="New fixture directory")
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--pdfium", type=Path, required=True)
    parser.add_argument("--qpdf", type=Path, required=True)
    args = parser.parse_args()
    binary, pdfium, qpdf = (path.resolve() for path in (args.binary, args.pdfium, args.qpdf))
    for path in (binary, pdfium, qpdf):
        if not path.is_file():
            parser.error(f"No such runtime file: {path}")

    scripts = Path(__file__).resolve().parent
    fixtures = runpy.run_path(str(scripts / "check-pages.py"))
    sample = fixtures["sample"]
    target = args.output.resolve()
    try:
        target.mkdir()
    except OSError as error:
        parser.error(f"Cannot create fixture directory {target}: {error.strerror}")
    mark = target / "ruler-mark.png"
    mark.write_bytes(fixtures["png"](120, 60))
    recipe = target / "ruler-placement.json"
    placement = dict(x_mm=28, y_mm=80, width_mm=40, height_mm=20)
    recipe.write_text(json.dumps([
        dict(page=1, image=mark.name, opacity=1.0, geometry=placement)
    ], indent=2) + "\n", encoding="utf-8")

    reader = target / "Reader 50 pages.pdf"
    reader.write_bytes(sample.make_pdf(50, print_marker=True))
    cropped = target / "Rotated cropped page.pdf"
    cropped.write_bytes(sample.make_pdf(1, rotation=90, cropped=True))
    for source in (reader, cropped):
        subprocess.run([qpdf, "--check", source], check=True, timeout=60)

    env = dict(os.environ, DPDF_PDFIUM_LIBRARY=str(pdfium), DPDF_QPDF_BINARY=str(qpdf))
    ruler_cases = []
    for unit in (0.5, 1, 2):
        source = target / f"Ruler unit {unit:g} source.pdf"
        source.write_bytes(sample.make_physical_unit_pdf(unit, count=1))
        original = sha256(source)
        marked = target / f"Ruler unit {unit:g} marked.pdf"
        subprocess.run([binary, "--overlay", source, marked, recipe], check=True, env=env, timeout=60)
        subprocess.run([qpdf, "--check", marked], check=True, timeout=60)
        if sha256(source) != original:
            raise RuntimeError(f"Overlay changed the input fixture: {source.name}")
        ruler_cases.append(dict(user_unit=unit, source=source.name, print_file=marked.name))

    result = dict(
        status="FIXTURES_GENERATED",
        physical_results="PENDING",
        runtime=dict(binary_sha256=sha256(binary), pdfium_sha256=sha256(pdfium),
                     qpdf_sha256=sha256(qpdf)),
        ruler=dict(paper="US Letter", placement_mm=placement, cases=ruler_cases),
        reader=dict(file=reader.name, pages=50, current_page=7),
        rotated_crop=dict(file=cropped.name, rotation_degrees=90),
        sha256={file.name: sha256(file) for file in sorted(target.iterdir())},
    )
    (target / "manifest.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
