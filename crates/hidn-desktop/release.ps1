#requires -Version 7.0
# Run after reviewing and signing the CI installer, before creating the release.
param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Directory).Path
$version = (Get-Content -Raw "$PSScriptRoot/tauri.conf.json" | ConvertFrom-Json).version
$setup = 'hidn-setup.exe'
$signature = (Get-Content -Raw -LiteralPath "$root/$setup.sig").Trim()
if (!$signature -or $version -cnotmatch '^\d+\.\d+\.\d+$') { throw 'Check version and signature' }
$metadata = @{
    version = $version
    platforms = @{
        'windows-x86_64' = @{
            signature = $signature
            url = "https://github.com/hsr88/hidn/releases/download/v$version/$setup"
        }
    }
}
$metadata | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$root/latest.json" -Encoding utf8NoBOM
Push-Location $PSScriptRoot
$previous = $env:HIDN_VERIFY_DIR
try {
    $env:HIDN_VERIFY_DIR = $root
    $log = cargo test --locked --features installed -p hidn-desktop updates::tests::verify_release -- --exact --ignored
    if ($LASTEXITCODE -or !($log -match '1 passed')) { $log; throw 'Update verification failed' }
} finally {
    $env:HIDN_VERIFY_DIR = $previous
    Pop-Location
}
$files = @($setup, 'hidn-desktop.exe', 'hidn.exe', "hidn-v$version-windows-x86_64.zip", "hidnrun-$version.tgz", "$setup.sig", 'latest.json')
$files | ForEach-Object {
    $hash = (Get-FileHash -LiteralPath "$root/$_" -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $_"
} | Set-Content -LiteralPath "$root/SHA256SUMS.txt" -Encoding ascii
Write-Host "Verified signed update for Hidn $version and wrote SHA256SUMS.txt"
