#!/usr/bin/env python3
"""Cross-check FFI bindings (src/ffi.rs) against the vendored C headers.

Exit code 0 when every function declared in ffi.rs exists in the headers
(no typos). Functions present in the headers but not bound are reported as
intentionally omitted (streaming/parallel/wasm APIs not needed for Stage 1).
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

HEADERS = [ROOT / "native" / "include" / "tinyasr.h",
           ROOT / "native" / "include" / "tinylid.h"]
FFI = ROOT / "src" / "ffi.rs"


def strip_comments(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    text = re.sub(r"//[^\n]*", "", text)
    return text


def header_functions(path: Path) -> set[str]:
    text = strip_comments(path.read_text(encoding="utf-8"))
    return set(re.findall(r"\b(tinyasr_\w+|tinylid_\w+)\s*\(", text))


def ffi_functions(path: Path) -> set[str]:
    text = path.read_text(encoding="utf-8")
    start = text.index('extern "C" {') + len('extern "C" {')
    end = text.index("}", start)
    block = text[start:end]
    return set(re.findall(r"pub fn\s+(tinyasr_\w+|tinylid_\w+)\s*\(", block))


def main() -> int:
    header = set().union(*(header_functions(p) for p in HEADERS))
    ffi = ffi_functions(FFI)

    typos = ffi - header          # bound but not in the header -> real bug
    omitted = header - ffi        # in the header but not bound -> intentional?

    print(f"header functions : {len(header)}")
    print(f"ffi declarations  : {len(ffi)}")
    print("TYPO (in ffi.rs but not in header):", sorted(typos) or "none")
    print("Omitted (in header but not bound):", sorted(omitted) or "none")
    return 1 if typos else 0


if __name__ == "__main__":
    sys.exit(main())
