#!/usr/bin/env python3
"""The inner size of MagPlay's window from `swaymsg -t get_tree` on standard input: `WxH`
in the compositor's pixels (build plan M4.3), or nothing when there is not exactly one."""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bars import windows  # noqa: E402


def main():
    found = list(windows(json.load(sys.stdin)))
    if len(found) != 1:
        return 1
    inner = found[0]["window_rect"]
    print(f"{inner['width']}x{inner['height']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
