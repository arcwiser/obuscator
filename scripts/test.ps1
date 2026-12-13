$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$luau = Join-Path $root 'tools/luau/luau.exe'
$compiler = Join-Path $root 'tools/luau/luau-compile.exe'
$analyzer = Join-Path $root 'tools/luau/luau-analyze.exe'
if (-not (Test-Path $luau) -or -not (Test-Path $compiler) -or -not (Test-Path $analyzer)) {
    throw 'Install the official Luau Windows release into tools/luau first.'
}
Push-Location $root
try {
    cargo test --quiet
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
    foreach ($file in Get-ChildItem tests/fixtures/*.luau) {
    foreach ($mode in 'source','vm') {
    $source = $file.FullName
    $output = "target/$($file.BaseName).$mode.luau"
    Write-Output "$source ($mode)"
    $flags = @()
    if ($mode -eq 'vm') { $flags = @('--vm','--compiler',$compiler) }
    cargo run --locked --quiet -- $source $output --seed 123456 @flags
    if ($LASTEXITCODE -ne 0) { throw 'Obfuscation failed' }
    & $compiler --null $output | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Generated Luau failed to compile' }
    & $analyzer $output
    if ($LASTEXITCODE -ne 0) { throw 'Generated Luau failed type analysis' }
    $expected = & $luau $source
    if ($LASTEXITCODE -ne 0) { throw 'Source Luau failed to run' }
    $actual = & $luau $output
    if ($LASTEXITCODE -ne 0) { throw 'Generated Luau failed to run' }
    if (($expected -join "`n") -cne ($actual -join "`n")) {
        throw "Runtime mismatch. Expected: $expected. Actual: $actual"
    }
    }
    }
    Write-Output 'Rust tests, Luau compilation, type analysis, and runtime comparison passed.'
} finally { Pop-Location }
