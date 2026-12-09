#!/bin/sh
cd "$(dirname "$0")" && exec .venv/bin/python -m unittest discover -s . -p 'test_*.py' "$@"
