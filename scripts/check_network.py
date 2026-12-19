#!/usr/bin/env python3
"""Data-leak guardrail (static).

The product promise is "nothing leaves the device". This script fails the build
when any network surface other than the model download is found:

1. Rust: network I/O may appear ONLY in `src/fetch.rs`, and only as GET download
   (no upload verbs).
2. Kotlin (Android): no network APIs at all — models are downloaded by the native
   layer, not by Kotlin.
3. AndroidManifest: `allowBackup="true"` is forbidden (cloud backup of transcripts).

Exit 0 = clean; exit 1 = violation.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

RUST_NET = [
    "ureq", "reqwest", "hyper", "TcpStream", "TcpListener", "UdpSocket",
    "std::net", "socket2", "curl", "native_tls", "rustls", "openssl",
]
RUST_UPLOAD = ["send_bytes", 'request("POST', 'request("PUT', 'request("PATCH', ".post(", ".put(", ".patch("]

KOTLIN_NET = [
    "HttpURLConnection", "OkHttp", "Retrofit", "openConnection", "URL(",
    "Socket", "DatagramSocket", "Firebase", "Crashlytics", "okhttp3", "retrofit2",
]

violations = []

# 1. Rust: network only in src/fetch.rs
allowed_net_file = ROOT / "src" / "fetch.rs"
for p in list((ROOT / "src").rglob("*.rs")) + list((ROOT / "jni").rglob("*.rs")):
    text = p.read_text(encoding="utf-8")
    for ident in RUST_NET:
        if ident in text and p != allowed_net_file:
            violations.append(f"{p.relative_to(ROOT)}: network API '{ident}' outside src/fetch.rs")

# fetch.rs must only download (GET), never upload
fetch_text = allowed_net_file.read_text(encoding="utf-8")
for ident in RUST_UPLOAD:
    if ident in fetch_text:
        violations.append(f"src/fetch.rs: upload primitive '{ident}'")

# 2. Kotlin: no network APIs
for p in (ROOT / "android").rglob("*.kt"):
    text = p.read_text(encoding="utf-8")
    for ident in KOTLIN_NET:
        if ident in text:
            violations.append(f"{p.relative_to(ROOT)}: network API '{ident}'")

# 3. Manifest: no cloud backup of app data
manifest = ROOT / "android" / "app" / "src" / "main" / "AndroidManifest.xml"
mtext = manifest.read_text(encoding="utf-8") if manifest.exists() else ""
if 'allowBackup="true"' in mtext:
    violations.append('AndroidManifest.xml: allowBackup="true" (transcripts would be backed up to the cloud)')

if violations:
    print("DATA-LEAK GUARDRAIL VIOLATIONS:")
    for v in violations:
        print("  -", v)
    sys.exit(1)

print("no data-leak violations found")
