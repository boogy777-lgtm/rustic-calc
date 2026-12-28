"""Synthetic fixtures for the README chart, independent of the Windows runner."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import xml.etree.ElementTree as ET

import edition_metrics as chart
from measure_editions import measure


class MetricsTests(unittest.TestCase):
    def setUp(self):
        self.data = {
            'run_id': '123',
            'editions': [
                {'name': name, 'bytes': i * 1048576, 'samples_ms': [1000, 60 - 10 * i, 1]}
                for i, name in enumerate(chart.EDITIONS, 1)
            ],
        }

    def test_independent_zero_based_scales_and_median(self):
        svg = chart.render(self.data)
        root = ET.fromstring(svg)
        labels = [node.text for node in root.findall('.//{*}text')]
        self.assertIn('CI #123', labels)
        self.assertEqual(labels[3:6], ['Win32', '1.00', '50.0'])
        self.assertEqual(labels[15:18], ['Blood + Rune', '5.00', '10.0'])
        bars = [float(node.get('width')) for node in root.findall('.//{*}rect')][2::2]
        self.assertEqual(len(bars), 10)
        self.assertAlmostEqual(bars[0] / bars[8], 1 / 5)
        self.assertAlmostEqual(bars[1] / bars[9], 5)
        self.data['editions'].reverse()
        self.assertEqual(chart.render(self.data), svg)

    def test_reject_incomplete_or_unusable_measurements(self):
        for field, invalid in [('name', ['Win32', 'unknown']),
                               ('bytes', [None, 0, -1, True, 2.5]),
                               ('samples_ms', [[], [1, 2], [1, 2, 3, 4], None] +
                                [[1, 2, t] for t in (0, -1, False, '3', float('nan'), float('inf'))])]:
            row = self.data['editions'][-1]
            old = row[field]
            for value in invalid:
                row[field] = value
                with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                    chart.render(self.data)
            row[field] = old
        self.data['editions'].pop()
        with self.assertRaises(ValueError):
            chart.render(self.data)

    def test_measurement_includes_dll_and_discards_warmups(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            programs = ['RusticCalc.exe', 'RusticCalc-Slint.exe', 'RusticCalc-GPUI.exe',
                        'RusticCalc-Rune.exe', 'RusticCalc-BloodRune.exe']
            for name in programs:
                (folder / name).write_bytes(b'exe')
            (folder / 'rustic_blood.dll').write_bytes(b'code')
            with patch('measure_editions.capture', side_effect=range(1, 56)) as capture:
                result = measure(folder, folder, 123)
            runs = [call.args[0].name for call in capture.call_args_list]
            self.assertEqual(runs[:5], programs)
            for i in range(10):
                shift = i % 5
                self.assertEqual(runs[5+i*5:10+i*5], programs[shift:] + programs[:shift])
            lab = result['editions'][-1]
            self.assertEqual(lab['bytes'], 7)
            self.assertEqual(min(t for r in result['editions'] for t in r['samples_ms']), 6)
            self.assertEqual(chart.measurements(result)[1], 10)
            lab['bytes'] = 3
            with self.assertRaises(ValueError):
                chart.render(result)

    def test_reject_untrusted_run_label(self):
        self.data['run_id'] = '123</text><script/>'
        with self.assertRaises(ValueError):
            chart.render(self.data)


if __name__ == '__main__':
    unittest.main()
