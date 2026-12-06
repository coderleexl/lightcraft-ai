$ErrorActionPreference = 'Stop'
$package = 'lightcraft-0.22.0-windows-x64-portable'
$root = Join-Path $env:LOCALAPPDATA 'LightCraft-AI\portable\0.22.0'
$engine = Join-Path $root "$package\lightcraft-cli.exe"
if (-not (Test-Path -LiteralPath $engine -PathType Leaf)) {
    $stage = New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
    try {
        $zip = Join-Path $stage.FullName "$package.zip"
        $uri = "https://github.com/storytold/lightcraft/releases/download/v0.22.0/$package.zip"
        & curl.exe --fail --location --retry 3 --output $zip $uri
        if ($LASTEXITCODE -ne 0) { throw 'LightCraft download failed.' }
        if ((Get-FileHash -LiteralPath $zip).Hash -ne '7BE5BB8028FC79345483E0312A9C9114E62A211E505D4B59BF09474A61032F19') {
            throw 'LightCraft package checksum mismatch.'
        }
        Expand-Archive -LiteralPath $zip -DestinationPath $stage.FullName
        $null = New-Item -ItemType Directory -Force $root
        Move-Item -LiteralPath (Join-Path $stage.FullName $package) -Destination $root
    } finally {
        if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip }
        if (-not (Get-ChildItem -LiteralPath $stage.FullName -Force)) { $stage.Delete() }
    }
}
& (Join-Path $PSScriptRoot 'plugins/portrait-worker/setup.ps1')
$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
if ($cargo) { $cargoPath = $cargo.Source } else { $cargoPath = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
if (-not (Test-Path -LiteralPath $cargoPath)) { throw 'Install stable Rust for x86_64-pc-windows-msvc first.' }
& $cargoPath build --locked --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw 'Studio build failed.' }
Write-Output (Join-Path $PSScriptRoot 'target\debug\lightcraft-ai.exe')
