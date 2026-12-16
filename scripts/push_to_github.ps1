# Инициализирует git в ./transcriber, коммитит и пушит в указанный репозиторий.
# Запускать на машине, где есть git и доступ к GitHub.
#
# Пример:  .\scripts\push_to_github.ps1 -Repo https://github.com/USER/REPO.git
param(
    [Parameter(Mandatory = $true)][string]$Repo,
    [string]$Branch = "main",
    [string]$CommitMessage = "Stage 1: tinyasr transcription core (Rust) + tests + CI"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

Push-Location $root
try {
    if (-not (Test-Path ".git")) {
        git init -b $Branch
    }

    git add -A
    git commit -m $CommitMessage

    if (-not (git remote get-url origin 2>$null)) {
        git remote add origin $Repo
    } else {
        git remote set-url origin $Repo
    }

    git push -u origin $Branch
    Write-Host "Pushed to $Repo ($Branch)"
} finally {
    Pop-Location
}
