$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'plugins/portrait-worker/setup.ps1')
$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
if ($cargo) { $cargoPath = $cargo.Source } else { $cargoPath = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
if (-not (Test-Path -LiteralPath $cargoPath)) { throw 'Install stable Rust for x86_64-pc-windows-msvc first.' }
$repo = Split-Path -Parent $PSScriptRoot
# Release builds embed the shared Craft fonts. The Chinese panel needs them too.
if (-not $env:CRAFT_FONTS_DIR) {
    $fonts = Join-Path (Split-Path -Parent $repo) 'craft-fonts'
    if (-not (Test-Path -LiteralPath (Join-Path $fonts 'fonts/manifest.txt'))) {
        $fonts = Join-Path $env:LOCALAPPDATA 'LightCraft-AI/build/craft-fonts'
        if (-not (Test-Path -LiteralPath (Join-Path $fonts 'fonts/manifest.txt'))) {
            $null = New-Item -ItemType Directory -Force $fonts
            & git.exe -C $fonts init --quiet
            if ($LASTEXITCODE) { throw 'Could not prepare the font cache.' }
            & git.exe -C $fonts fetch --depth 1 https://github.com/storytold/craft-fonts 16bbfc3d451fad51971ca3f2a28c1e69e279b67c
            if ($LASTEXITCODE) { throw 'Could not fetch the LightCraft fonts.' }
            & git.exe -C $fonts checkout --quiet --detach FETCH_HEAD
            if ($LASTEXITCODE) { throw 'Could not check out the LightCraft fonts.' }
        }
    }
    $env:CRAFT_FONTS_DIR = $fonts
}
$env:CRAFT_FONTS_REQUIRED = '1'
$env:CARGO_NET_GIT_FETCH_WITH_CLI = 'true'
Push-Location $repo
try {
    & $cargoPath build --locked -p lightcraft
    if ($LASTEXITCODE -ne 0) { throw 'LightCraft build failed.' }
    Write-Output (Join-Path $repo 'target\debug\lightcraft.exe')
} finally { Pop-Location }
