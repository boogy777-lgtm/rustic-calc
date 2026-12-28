"""Render Windows CI measurements as a self-contained GitHub README image."""

import argparse
import json
import math
import re
from pathlib import Path
from statistics import median

EDITIONS = ('Win32', 'Slint', 'GPUI', 'Rune', 'Blood + Rune')


def measurements(data):
    if not isinstance(data, dict) or not re.fullmatch(r'[1-9][0-9]{0,19}', str(data.get('run_id'))):
        raise ValueError('Expected a positive GitHub Actions run ID.')
    rows = data.get('editions')
    if not isinstance(rows, list) or len(rows) != len(EDITIONS):
        raise ValueError('Expected five editions.')
    values = {}
    count = None
    for row in rows:
        name = row.get('name') if isinstance(row, dict) else None
        if name not in EDITIONS or name in values:
            raise ValueError(f'Unexpected or duplicate edition: {name!r}.')
        size = row.get('bytes')
        if type(size) is not int or size <= 0:
            raise ValueError(f'{name}: expected the portable size in bytes.')
        files = row.get('files')
        if files is not None and (not isinstance(files, dict) or
                any(type(n) is not int or n <= 0 for n in files.values()) or sum(files.values()) != size):
            raise ValueError(f'{name}: file sizes must add up to the portable size.')
        samples = row.get('samples_ms')
        if not isinstance(samples, list) or len(samples) < 3 or count not in (None, len(samples)):
            raise ValueError('Expected at least three samples and equal counts across editions.')
        if any(type(t) not in (int, float) or not math.isfinite(t) or t <= 0 for t in samples):
            raise ValueError(f'{name}: expected positive finite durations in milliseconds.')
        count = len(samples)
        values[name] = (size / (1 << 20), median(samples))
    return values, count


def render(data):
    values, count = measurements(data)
    sizes, times = zip(*values.values())
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="378" viewBox="0 0 900 378" '
        'role="img" aria-labelledby="title description">',
        '<title id="title">Rustic Calc on Windows x64</title>',
        f'<desc id="description">Portable size in MiB and median time in ms from launch to '
        f'exit with --screenshot over {count} runs per edition. Each scale goes from zero '
        'to its column maximum.</desc>',
        '<rect width="900" height="378" rx="14" fill="#111c2c"/>',
        '<g font-family="Segoe UI, Arial, sans-serif" font-size="18" fill="#edf4ff">',
        '<g font-weight="600">',
        '<text x="26" y="36">Edition</text>',
        '<text x="196" y="36" fill="#60ded7">Portable size (MiB)</text>',
        '<text x="552" y="36" fill="#ffc47b">Screenshot (median ms)</text>',
        '</g>',
        '<path d="M26 54H874 M26 298H874 M535 18V284" stroke="#35465b"/>',
    ]

    def bar(x, width, tint, label):
        lines.extend((
            f'<rect x="{x}" y="{y - 6}" width="238" height="12" rx="3" fill="#304157"/>',
            f'<rect x="{x}" y="{y - 6}" width="{width:.3f}" height="12" rx="3" fill="{tint}"/>',
            f'<text x="{x + 322}" y="{y + 6}" text-anchor="end">{label}</text>',
        ))

    for index, name in enumerate(EDITIONS):
        y = 80 + 48 * index
        size, time = values[name]
        lines.append(f'<text x="26" y="{y + 6}" font-weight="600">{name}</text>')
        bar(196, 238 * size / max(sizes), '#60ded7', f'{size:.2f}')
        bar(552, 238 * time / max(times), '#ffc47b', f'{time:.1f}')
    lines.extend((
        '<g font-size="16" fill="#b9c9de">',
        f'<text x="26" y="330">Windows x64  ·  Launch to exit with --screenshot  ·  {count} runs per edition</text>',
        f'<text x="874" y="330" text-anchor="end">CI #{data["run_id"]}</text>',
        '<text x="26" y="357">Includes capture delays of 700 ms in Win32 and 300 ms in GPUI.</text>',
        '</g></g></svg>',
    ))
    return '\n'.join(lines) + '\n'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('input', type=Path, help='Measured edition data (JSON)')
    parser.add_argument('output', type=Path, help='README image (SVG)')
    parser.add_argument('--check', action='store_true', help='Fail if the image is missing or stale')
    args = parser.parse_args()
    svg = render(json.loads(args.input.read_text(encoding='utf-8-sig')))
    if args.check:
        if not args.output.is_file() or args.output.read_text(encoding='utf-8') != svg:
            parser.error(f'Regenerate {args.output} from {args.input}.')
    else:
        args.output.write_text(svg, encoding='utf-8', newline='\n')
