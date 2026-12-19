#!/usr/bin/env python3
"""Download the core model files and print their SHA-256 (gzipped bytes as served).

Used to maintain the CHECKSUMS map in src/models.rs. Robust against connection
resets (retries + chunked reads), like the sandbox MinGit download.
"""
import hashlib
import sys
import time
import urllib.request

BASE = "https://raw.githubusercontent.com/dkaraush/tinyasr/fe093cb214523821999dc66caca0a5ba0d87c07e/models/"
FILES = [
    "en-ru-uk.tzf.gz",
    "silero_vad.onnx.gz",
    "tinylid.bin.gz",
    "tinypar.tpar.gz",
]


def download(url, retries=6):
    for attempt in range(retries):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "dsh-checksum"})
            hasher = hashlib.sha256()
            with urllib.request.urlopen(req, timeout=60) as resp:
                while True:
                    chunk = resp.read(1 << 16)
                    if not chunk:
                        break
                    hasher.update(chunk)
            return hasher.hexdigest()
        except Exception as e:  # noqa: BLE001
            print(f"  attempt {attempt + 1} failed: {e}", file=sys.stderr, flush=True)
            time.sleep(3 * (attempt + 1))
    raise RuntimeError("download failed after retries")


for f in FILES:
    h = download(BASE + f)
    print(f'    ("{f}", "{h}"),', flush=True)
