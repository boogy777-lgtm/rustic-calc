"""Small offline report fixtures. Smoke-Test.ps1 verifies the source PNG pixels."""

import base64
import gzip
import json
import struct
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import build_ui_comparison as report


def header(width, height):
    return b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR' + struct.pack('>II', width, height)


class ComparisonTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.ui = Path(folder.name)
        # A non-default, asymmetric frame and a tolerated two-pixel difference.
        self.frame = (10, 39, 11, 12)
        for edition, width, height in [('Win32', 411, 551), ('GPUI', 411, 551),
                                       ('Rune', 392, 499), ('Slint', 390, 500)]:
            run = self.ui / edition / 'smoke-test'
            run.mkdir(parents=True)
            for theme in ('system', 'dark', 'white'):
                for suffix in ('', '-en'):
                    (run / f'{theme}-standard{suffix}.png').write_bytes(header(width, height))
        scales = self.ui / 'Slint' / 'slint-dpi-test'
        scales.mkdir()
        for dpi in report.DPIS:
            for mode in ('standard', 'coordinates'):
                (scales / f'{dpi}-{mode}.png').write_bytes(header(dpi * 2, dpi * 3))

    @patch.object(report, 'MODES', ('standard',))
    def test_clients_and_dpi_come_from_original_captures(self):
        path = report.make_report(self.ui, self.frame)
        document = path.read_text(encoding='utf-8')
        raw = document.split('<script id="evidence" type="application/json">')[1].split('</script>')[0]
        data = json.loads(raw)
        self.assertEqual(len(data['shots']), 24)
        self.assertEqual(data['scales']['144']['standard'], [288, 432])
        for edition, expected in [('Win32', (390, 500)), ('GPUI', (390, 500)),
                                  ('Slint', (390, 500)), ('Rune', (392, 499))]:
            capture = data['shots'][edition + '-dark-standard-en']
            self.assertEqual((capture['width'], capture['height']), expected)
            source = self.ui / edition / 'smoke-test' / 'dark-standard-en.png'
            self.assertEqual(gzip.decompress(base64.b64decode(capture['png'])), source.read_bytes())

    @patch.object(report, 'MODES', ('standard',))
    def test_incomplete_or_ambiguous_evidence_is_rejected(self):
        (self.ui / 'Rune/smoke-test/dark-standard-en.png').unlink()
        with self.assertRaises(FileNotFoundError):
            report.make_report(self.ui, self.frame)
        (self.ui / 'Slint/smoke-other').mkdir()
        with self.assertRaisesRegex(ValueError, 'Expected one smoke-'):
            report.make_report(self.ui, self.frame)
        self.assertFalse((self.ui / 'RusticCalc-Compare.html').exists())


if __name__ == '__main__':
    unittest.main()
