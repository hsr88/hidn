#requires -Version 7.0
param([string]$Binary = "$PSScriptRoot/../target/release/hidn.exe")

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
node --test "$PSScriptRoot/launcher.test.cjs"
if ($LASTEXITCODE -ne 0) { throw 'Launcher test failed.' }
$exe = (Get-Item -LiteralPath $Binary).FullName
# The CI runner has VC++ installed, so a version check alone missed this on clean Windows.
if ([Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe)) -match 'vcruntime140(?:_1)?\.dll\x00') {
    throw 'The standalone CLI must not require the Visual C++ Redistributable.'
}
$manifest = Get-Content -Raw -LiteralPath "$PSScriptRoot/package.json" | ConvertFrom-Json
$expected = "hidn $($manifest.version)"
if ((& $exe --version) -cne $expected -or $LASTEXITCODE -ne 0) {
    throw 'Build the matching Rust release before packaging.'
}

$output = (New-Item -ItemType Directory -Force -Path "$PSScriptRoot/../target/npm").FullName
$work = (New-Item -ItemType Directory -Path "$output/check-$([guid]::NewGuid().ToString('N'))").FullName
$offline = @('--offline', '--ignore-scripts', '--no-update-notifier', "--cache=$work/cache")
$install = @('--no-audit', '--no-fund', '--no-save', '--package-lock=false')

Push-Location -LiteralPath $work
try {
    New-Item -ItemType Directory -Path stage/bin, sample | Out-Null
    # Keep the source directory private. Only the staged package contains an EXE.
    $manifest.PSObject.Properties.Remove('private')
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 -LiteralPath stage/package.json
    Copy-Item -LiteralPath "$PSScriptRoot/../LICENSE", "$PSScriptRoot/README.md" -Destination stage/
    Copy-Item -LiteralPath "$PSScriptRoot/bin/hidn.cjs" -Destination stage/bin/
    Copy-Item -LiteralPath $exe -Destination stage/bin/hidn.exe

    $packed = npm.cmd pack ./stage --json @offline | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $packed.filename -cne "hidnrun-$($manifest.version).tgz") {
        throw 'Unexpected npm archive.'
    }
    $files = @('LICENSE', 'README.md', 'package.json', 'bin/hidn.cjs', 'bin/hidn.exe')
    if (Compare-Object $files $packed.files.path -CaseSensitive) {
        throw 'Unexpected npm package contents.'
    }
    $archive = Join-Path $work $packed.filename
    $hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    Set-Location -LiteralPath sample
    '{"name":"hidn-offline-check","private":true}' | Set-Content -LiteralPath package.json

    # Run the tarball before installing it so npx cannot pick up a local dependency.
    $version = npx.cmd @offline --yes "../$($packed.filename)" --version
    if ($LASTEXITCODE -ne 0 -or $version -cne $expected) { throw 'npx tarball check failed.' }
    npm.cmd install @offline @install $archive
    if ($LASTEXITCODE -ne 0) { throw 'Local install failed.' }
    $help = npx.cmd @offline hidnrun --help
    if ($LASTEXITCODE -ne 0 -or -not ($help -match 'Usage: hidn')) { throw 'npx hidnrun --help failed.' }
    $null = npx.cmd @offline hidnrun --invalid-option 2>&1
    if ($LASTEXITCODE -ne 1) { throw 'npx lost the CLI error code.' }

    # No changes to the user's global prefix or PATH.
    npm.cmd install @offline @install --global --prefix "$work/global" $archive
    if ($LASTEXITCODE -ne 0) { throw 'Isolated global install failed.' }
    $version = & "$work/global/hidn.cmd" --version
    if ($LASTEXITCODE -ne 0 -or $version -cne $expected) { throw 'Global shim check failed.' }
    foreach ($dir in 'sample', 'global') {
        $installed = "$work/$dir/node_modules/hidnrun/bin/hidn.exe"
        if ((Get-FileHash -LiteralPath $installed -Algorithm SHA256).Hash -ne $hash) {
            throw 'The packaged binary differs from the Windows build.'
        }
    }
    Copy-Item -LiteralPath $archive -Destination $output
    Write-Host "Verified $output/$($packed.filename) with npm and npx offline."
} finally {
    Pop-Location
    if ((Split-Path -Parent $work) -eq $output -and (Split-Path -Leaf $work) -match '^check-[0-9a-f]{32}$') {
        Remove-Item -LiteralPath $work -Recurse -Force
    }
}
