"""Pack the four-edition smoke and synthetic DPI captures into an offline HTML report."""

import argparse
import base64
import gzip
import json
import os
import re
import struct
from itertools import product
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TEMPLATE = Path(__file__).with_name('RusticCalc-Compare.template.html')
EDITIONS = ('Win32', 'Rune', 'Slint', 'GPUI')
MODES = ('standard', 'scientific', 'programmer', 'statistics', 'unit', 'date',
         'mortgage', 'lease', 'mpg', 'l100', 'coordinates')
DPIS = (72, 96, 120, 144, 168, 192, 240, 288, 384)


def one_run(directory, pattern):
    runs = [p for p in directory.glob(pattern) if p.is_dir()]
    if len(runs) != 1:
        raise ValueError(f'Expected one {pattern} run under {directory}, found {len(runs)}.')
    return runs[0]


def dimensions(png, path):
    if not png.startswith(b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR') or len(png) < 24:
        raise ValueError(f'Invalid PNG header in {path}.')
    width, height = struct.unpack_from('>II', png, 16)
    if not width or not height:
        raise ValueError(f'Empty image in {path}.')
    return width, height


def capture(path, frame):
    png = path.read_bytes()
    width, height = dimensions(png, path)
    left, top, right, bottom = frame
    if width <= left + right or height <= top + bottom:
        raise ValueError(f'No client area inside {path}.')
    # Some backends write uncompressed PNGs. Preserve every original byte and
    # let the viewer decompress just the two or four visible captures.
    return {
        'width': width - left - right, 'height': height - top - bottom,
        'left': left, 'top': top, 'fullWidth': width, 'fullHeight': height,
        'png': base64.b64encode(gzip.compress(png, compresslevel=5, mtime=0)).decode('ascii'),
    }


def build_info():
    repo = os.environ.get('GITHUB_REPOSITORY', '')
    run = os.environ.get('GITHUB_RUN_ID', '')
    if not (re.fullmatch(r'[\w.-]+/[\w.-]+', repo) and run.isdecimal()):
        return None
    pr = re.fullmatch(r'refs/pull/(\d+)/merge', os.environ.get('GITHUB_REF', ''))
    return {'repo': repo, 'run': run, 'pr': pr[1] if pr else None}


def make_report(ui, frame):
    if min(frame) < 0:
        raise ValueError('Frame thicknesses must be nonnegative.')
    runs = {edition: one_run(ui / edition, 'smoke-*') for edition in EDITIONS}
    scale_run = one_run(ui / 'Slint', 'slint-dpi-*')
    scales = {}
    for dpi in DPIS:
        scales[dpi] = {}
        for mode in ('standard', 'coordinates'):
            path = scale_run / f'{dpi}-{mode}.png'
            with path.open('rb') as image:
                scales[dpi][mode] = dimensions(image.read(24), path)

    shots = {}
    for theme, mode, lang in product(('system', 'white', 'dark'), MODES, ('', '-en')):
        stem = f'{theme}-{mode}{lang}'
        for edition, run in runs.items():
            border = frame if edition in ('Win32', 'GPUI') else (0, 0, 0, 0)
            shots[f'{edition}-{stem}'] = capture(run / f'{stem}.png', border)

    strings = (ROOT / 'crates/calc-app/src/i18n.rs').read_text(encoding='utf-8')
    russian = strings.split('pub static RU: Text = Text {', 1)[1].split('\n};', 1)[0]
    labels = dict(re.findall(r'menu_(\w+):\s*"([^"]+)"', russian))
    data = {
        'editions': EDITIONS, 'modes': {mode: labels[mode] for mode in MODES},
        'scales': scales, 'shots': shots, 'build': build_info(),
    }
    # Keep translated labels and metadata inert inside the JSON script element.
    payload = json.dumps(data, ensure_ascii=False, separators=(',', ':')).replace('<', '\\u003c')
    template = TEMPLATE.read_text(encoding='utf-8')
    marker = '<script id="evidence" type="application/json">{}</script>'
    if template.count(marker) != 1:
        raise ValueError(f'Missing or ambiguous evidence placeholder in {TEMPLATE}.')
    output = ui / 'RusticCalc-Compare.html'
    with output.open('x', encoding='utf-8', newline='\n') as report:
        report.write(template.replace(marker, marker.replace('{}', payload)))
    return output


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('ui', type=Path, help='UI evidence directory containing the edition folders')
    parser.add_argument('--frame', type=int, nargs=4, required=True,
                        metavar=('LEFT', 'TOP', 'RIGHT', 'BOTTOM'),
                        help='Win32/GPUI window frame thicknesses in physical pixels')
    args = parser.parse_args()
    print(f'Comparison report: {make_report(args.ui, args.frame)}')
