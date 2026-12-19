#!/usr/bin/env python3
"""Data-leak guardrail (static).

The product promise is "nothing leaves the device". Two levels of enforcement:

* HARD ERROR (build fails): any network transfer — network I/O outside
  src/fetch.rs, or upload verbs in fetch.rs, or any network API in Kotlin.
* WARNING (build fails with a loud explanation): `allowBackup="true"` in the
  Android manifest — this would silently upload transcripts to cloud backup.

Exit 0 = clean; exit 1 = violation.
"""
import sys
from pathlib import Path

# Make sure the (Unicode) warning text prints regardless of the console codepage.
if hasattr(sys.stdout, "reconfigure"):
    try:
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    except Exception:
        pass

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

errors = []
backup_warning = False

# 1. Rust: network only in src/fetch.rs, and GET only
allowed_net_file = ROOT / "src" / "fetch.rs"
for p in list((ROOT / "src").rglob("*.rs")) + list((ROOT / "jni").rglob("*.rs")):
    text = p.read_text(encoding="utf-8")
    for ident in RUST_NET:
        if ident in text and p != allowed_net_file:
            errors.append(f"{p.relative_to(ROOT)}: network API '{ident}' outside src/fetch.rs")

fetch_text = allowed_net_file.read_text(encoding="utf-8")
for ident in RUST_UPLOAD:
    if ident in fetch_text:
        errors.append(f"src/fetch.rs: upload primitive '{ident}'")

# 2. Kotlin: no network APIs at all
for p in (ROOT / "android").rglob("*.kt"):
    text = p.read_text(encoding="utf-8")
    for ident in KOTLIN_NET:
        if ident in text:
            errors.append(f"{p.relative_to(ROOT)}: network API '{ident}'")

# 3. Manifest: cloud backup of app data is a data-leak vector
manifest = ROOT / "android" / "app" / "src" / "main" / "AndroidManifest.xml"
mtext = manifest.read_text(encoding="utf-8") if manifest.exists() else ""
if 'allowBackup="true"' in mtext:
    backup_warning = True

if errors:
    print("DATA-LEAK ERRORS (network transfer — build failed):")
    for e in errors:
        print("  -", e)
    print()

if backup_warning:
    print("=" * 72)
    print("ПРЕДУПРЕЖДЕНИЕ: ОПАСНОСТЬ УТЕЧКИ ДАННЫХ")
    print("=" * 72)
    print('В AndroidManifest.xml задан android:allowBackup="true".')
    print("Это включает Auto Backup: расшифровки (filesDir/transcripts) и модели")
    print("будут выгружены в облако Google — данные пользователя покинут устройство,")
    print('что нарушает обещание продукта «ничего не покидает устройство».')
    print()
    print('Исправление: android:allowBackup="false" (а для Android 12+ —')
    print("дополнительно dataExtractionRules с запретом бэкапа models и transcripts).")
    print("=" * 72)
    print()

if errors or backup_warning:
    sys.exit(1)

print("no data-leak violations found")
