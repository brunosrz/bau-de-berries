#!/usr/bin/env python3
"""Instrument only workspace crates built for the Worker target."""
import os
import sys

args = sys.argv[1:]
if not args:
    raise SystemExit("missing rustc executable")
if "--target" in args and args[args.index("--target") + 1] == "wasm32-unknown-unknown":
    args.extend(["-C", "instrument-coverage", "-Z", "no-profiler-runtime"])
os.execvp(args[0], args)
