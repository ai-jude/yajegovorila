# Скачивает модели (gzip) в ./models_cache. Принимает список языков; всегда берёт VAD, tinylid и tinypar.
# Пример: .\fetch_models.ps1 -Langs ru,en,uk
param([string[]]$Langs = @("ru","en","uk"))

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cache = Join-Path $root "models_cache"
New-Item -ItemType Directory -Force -Path $cache | Out-Null

$base = "https://raw.githubusercontent.com/dkaraush/tinyasr/fe093cb214523821999dc66caca0a5ba0d87c07e/models/"
$always = @("silero_vad.onnx.gz", "tinylid.bin.gz", "tinypar.tpar.gz")

$manifest = Get-Content (Join-Path $root "models\manifest.json") -Raw | ConvertFrom-Json
$files = @()
foreach ($lang in $Langs) {
    $m = $manifest.models | Where-Object { $_.languages -contains $lang.ToLower() } | Select-Object -First 1
    if ($m) { $files += $m.file }
}
$files = ($files + $always) | Select-Object -Unique

foreach ($f in $files) {
    $dest = Join-Path $cache $f
    if (Test-Path $dest) { Write-Host "skip  $f"; continue }
    Write-Host "fetch $f"
    Invoke-WebRequest -Uri ($base + $f) -OutFile $dest
}
Write-Host "Done. Models in $cache"
