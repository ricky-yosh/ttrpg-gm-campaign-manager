#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
PYTHONPATH=tests python3 -m unittest -v lab.test_debug
