"""Time complete, successful screenshot processes from one set of Windows binaries."""

import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path
from time import perf_counter_ns

from edition_metrics import EDITIONS, render


def capture(exe, image):
    command = [exe, '--mode', 'scientific', '--theme', 'dark', '--lang', 'en',
               '--screenshot', image]
    start = perf_counter_ns()
    subprocess.run(command, timeout=20, check=True)
    elapsed = perf_counter_ns() - start
    with image.open('rb') as handle:
        header = handle.read(24)
    if (not header.startswith(b'\x89PNG\r\n\x1a\n\0\0\0\rIHDR')
            or len(header) != 24 or min(int.from_bytes(header[i:i+4], 'big') for i in [16, 20]) == 0
            or image.stat().st_size < 100 or image.with_suffix('.png.error').exists()):
        raise RuntimeError(f'{exe.name}: invalid screenshot')
    return round(elapsed / 1e6, 3)


def measure(standard, experiment, run_id):
    os.environ['SLINT_BACKEND'] = 'winit-software'
    files = [
        [standard / 'RusticCalc.exe'],
        [standard / 'RusticCalc-Slint.exe'],
        [standard / 'RusticCalc-GPUI.exe'],
        [standard / 'RusticCalc-Rune.exe'],
        [experiment / 'RusticCalc-BloodRune.exe', experiment / 'rustic_blood.dll'],
    ]
    rows = []
    for name, paths in zip(EDITIONS, files, strict=True):
        sizes = {path.name: path.stat().st_size for path in paths}
        rows.append(dict(name=name, files=sizes, bytes=sum(sizes.values()), samples_ms=[]))
    with tempfile.TemporaryDirectory() as work:
        for i, (exe, *_) in enumerate(files):
            capture(exe, Path(work) / f'warmup-{i}.png')
        # Each edition occupies each slot twice. Never time a concurrent build.
        for n in range(10):
            for slot in range(len(rows)):
                i = (n + slot) % len(rows)
                rows[i]['samples_ms'].append(capture(files[i][0], Path(work) / f'{n}-{i}.png'))
    return dict(run_id=run_id, mode='scientific', theme='dark', lang='en', editions=rows)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('standard', type=Path)
    parser.add_argument('experimental', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--run-id', default=os.environ.get('GITHUB_RUN_ID'),
                        required='GITHUB_RUN_ID' not in os.environ)
    args = parser.parse_args()
    data = measure(args.standard.resolve(), args.experimental.resolve(), args.run_id)
    args.out.mkdir(exist_ok=True, parents=True)
    (args.out / 'editions.json').write_text(json.dumps(data, indent=2) + '\n', encoding='utf-8')
    (args.out / 'editions.svg').write_text(render(data), encoding='utf-8', newline='\n')
    print('EDITION_METRICS ' + json.dumps(data))
