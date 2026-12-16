# Собирает tinyasr (статическую библиотеку) и кладёт её и заголовки в ./native.
# Требования: git, cargo (Rust), сеть.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$tmp = Join-Path $root "tinyasr-src"

if (-not (Test-Path (Join-Path $tmp "Cargo.toml"))) {
    Write-Host "Cloning tinyasr (sparse, без ~2 ГБ моделей)..."
    git clone --depth 1 --filter=blob:none --sparse https://github.com/dkaraush/tinyasr.git $tmp
    git -C $tmp sparse-checkout set src include Cargo.toml LICENSE
}

Write-Host "Building tinyasr..."
cargo build --release --features c-api --manifest-path (Join-Path $tmp "Cargo.toml")

$lib = Get-ChildItem -Path (Join-Path $tmp "target\release") -Recurse -Include 'libtinyasr.a','tinyasr.lib' |
    Where-Object { $_.Name -match 'tinyasr' } | Select-Object -First 1
if (-not $lib) { throw "tinyasr static library not found in target/release" }

$nativeDir = Join-Path $root "native"
$includeDir = Join-Path $nativeDir "include"
New-Item -ItemType Directory -Force -Path $includeDir | Out-Null
Copy-Item $lib.FullName -Destination $nativeDir -Force
Copy-Item (Join-Path $tmp "include\tinyasr.h") -Destination $includeDir -Force
Copy-Item (Join-Path $tmp "include\tinylid.h") -Destination $includeDir -Force

Write-Host "Done. Library -> native/ ; headers -> native/include/"
