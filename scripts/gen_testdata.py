#!/usr/bin/env python3
"""Generate a small deterministic WAV fixture for decode tests."""
import math
import struct
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "testdata" / "sample_16k_mono.wav"
OUT.parent.mkdir(parents=True, exist_ok=True)

SR = 16_000
N = 8_000  # 0.5 s
FREQ = 440.0
samples = [int(0.3 * 32767 * math.sin(2 * math.pi * FREQ * i / SR)) for i in range(N)]

with wave.open(str(OUT), "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(SR)
    w.writeframes(struct.pack("<" + "h" * N, *samples))

print(f"wrote {OUT} ({N} samples, {N / SR:.2f}s)")
