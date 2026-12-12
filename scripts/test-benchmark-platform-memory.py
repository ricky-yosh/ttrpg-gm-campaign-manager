#!/usr/bin/env python3
"""Portable unit checks; no Darwin execution claim."""
import importlib.util
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch


def load(name):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class MemoryTests(unittest.TestCase):
    def test_units(self):
        module = load('benchmark-headless-map')
        self.assertEqual(module.peak_child_rss_kib(2048, 'Linux'), 2048)
        self.assertEqual(module.peak_child_rss_kib(2048, 'Darwin'), 2)
        self.assertEqual(module.peak_child_rss_kib(2049, 'Darwin'), 3)
        with self.assertRaises(ValueError):
            module.peak_child_rss_kib(1024, 'Other')

    def test_darwin_resident_only(self):
        module = load('benchmark-image-snapshot-memory')
        with patch.object(module.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, ' 2048\n', '')) as run:
            self.assertEqual(module.status_memory(123, 'Darwin'), {'VmRSSKiB': 2048})
            self.assertEqual(run.call_args.args[0], ['/bin/ps', '-p', '123', '-o', 'rss='])
        with patch.object(module.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, 'garbage', '')):
            with self.assertRaises(AssertionError):
                module.status_memory(123, 'Darwin')

    def test_linux_status(self):
        module = load('benchmark-image-snapshot-memory')
        with patch.object(Path, 'read_text', return_value='VmRSS: 20 kB\nVmHWM: 25 kB\n'):
            self.assertEqual(module.status_memory(123, 'Linux'), {'VmRSSKiB': 20, 'VmHWMKiB': 25})


if __name__ == '__main__':
    unittest.main()
