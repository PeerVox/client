$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$tauriDir = Join-Path $repoRoot 'src-tauri'

function Require-Command([string]$Name, [string]$Hint) {
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        throw "Prérequis absent: $Name. $Hint"
    }
}

if (-not $IsWindows -and $env:OS -ne 'Windows_NT') {
    throw 'Ce script doit être exécuté sur Windows x64.'
}

Require-Command 'rustc' 'Installer Rust stable avec rustup.'
Require-Command 'cargo' 'Installer Rust stable avec rustup.'
Require-Command 'rustup' 'Installer rustup pour ajouter la cible MSVC.'
Require-Command 'node' 'Installer Node.js LTS pour construire le frontend.'
Require-Command 'npm' 'Installer Node.js LTS (npm est inclus).'
Require-Command 'cl.exe' 'Installer Visual Studio Build Tools avec la charge de travail C++ Desktop.'

$installedTargets = rustup target list --installed
if ($installedTargets -notcontains 'x86_64-pc-windows-msvc') {
    throw 'Cible Rust absente: exécuter rustup target add x86_64-pc-windows-msvc.'
}

Push-Location $tauriDir
try {
    cargo tauri --version | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw 'Sous-commande cargo-tauri v2 absente. Installer avec: cargo install tauri-cli --version ''^2''.'
    }
    cargo tauri build --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) {
        throw "Compilation Tauri échouée (code $LASTEXITCODE)."
    }
} finally {
    Pop-Location
}

Write-Host 'Build Windows terminé. Vérifier les artefacts dans src-tauri/target/x86_64-pc-windows-msvc/release/bundle.'
