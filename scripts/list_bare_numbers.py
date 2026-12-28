#!/usr/bin/env python3
"""List the numbers in the Rust code that have no name, for reviewers.

    scripts/list_bare_numbers.py                      how many there are in each file
    scripts/list_bare_numbers.py path/to/file.rs ...  the lines, with the function they are in

Constants, tests, comments and strings are left out, and so are 0.5, small whole numbers and guards such
as `.max(1e-9)`. Not all that remains is wrong: coefficients of published fits, for instance, stay in
their formula, next to the name of the paper. It reads the text line by line, so take it as a guide.
"""

import re
import sys
from pathlib import Path

NUMBER = re.compile(
    r"(?<![\w.])(\d[\d_]*\.\d[\d_]*(?:[eE][-+]?\d+)?|\d[\d_]*[eE][-+]?\d+|\d[\d_]*)"
    r"(?:_?(?:f32|f64|usize|isize|[ui]\d+))?(?![\w.])"
)
CONSTANT = re.compile(r"\s*(pub(\([\w ]+\))? )?(const|static) (?!fn\b)")
GUARD = re.compile(r"\.max\(1(\.0)?e-\d+(_?f\d\d)?\)")
OBVIOUS = {0.5, *range(10)}


def bare_numbers(path):
    """Yields line number, function and line for each bare number in the file."""
    function, in_constant = "", False
    for at, line in enumerate(path.read_text().splitlines(), 1):
        if line.startswith("#[cfg(test)]"):
            return
        code = re.sub(r'"(\\.|[^"\\])*"', '""', line)
        code = GUARD.sub("", re.sub(r"//.*", "", code))
        if name := re.search(r"\bfn (\w+)", code):
            function = name[1]
        if in_constant or CONSTANT.match(code):
            in_constant = not code.rstrip().endswith(";")
            continue
        for number in NUMBER.finditer(code):
            if float(number[1].replace("_", "")) not in OBVIOUS:
                yield at, function, line.strip()


def main():
    if files := sys.argv[1:]:
        for file in files:
            print(f"## {file}")
            for at, function, line in dict.fromkeys(bare_numbers(Path(file))):
                print(f"{at} [{function}] {line}")
        return
    crates = Path(__file__).resolve().parent.parent / "crates"
    counts = [(sum(1 for _ in bare_numbers(p)), p) for p in crates.glob("*/src/**/*.rs")]
    for count, path in sorted(counts, reverse=True):
        print(f"{count:5} {path.relative_to(crates.parent)}")


if __name__ == "__main__":
    main()
