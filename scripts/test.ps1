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
    cargo test --locked --quiet
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $files = @(Get-ChildItem tests/fixtures/*.luau)
    if (!$files.Count) { throw 'No test fixtures found' }
    foreach ($file in $files) {
        $source = $file.FullName
        foreach ($mode in 'source','vm','O1','O2') {
            $level = @{source='-O1'; vm='-O0'; O1='-O1'; O2='-O2'}[$mode]
            $expected = & $luau $level $source
            if ($LASTEXITCODE -ne 0) { throw "Source failed to run $source ($level)" }
            $output = "target/$($file.BaseName).$mode.luau"
            Write-Output "$source ($mode)"
            $flags = @()
            if ($mode -eq 'source') { $flags = @('--source') }
            if ($mode -like 'O?') { $flags = @('--vm','--compiler',$compiler,"-$mode") }
            & ./target/release/luau_obfuscator.exe $source $output --seed 123456 @flags
            if ($LASTEXITCODE -ne 0) { throw 'Obfuscation failed' }
            if ($mode -ne 'source' -and [IO.File]::ReadAllText((Resolve-Path $output).Path) -match '[\r\n]') {
                throw "Expected single-line VM output in $output"
            }
            & $compiler --null $output | Out-Null
            if ($LASTEXITCODE -ne 0) { throw 'Generated Luau failed to compile' }
            & $analyzer $output
            if ($LASTEXITCODE -ne 0) { throw 'Generated Luau failed type analysis' }
            foreach ($execution in '-O1','--codegen') {
                $actual = & $luau $execution $output
                if ($LASTEXITCODE -ne 0) { throw "Generated Luau failed to run ($execution) $output" }
                if (($expected -join "`n") -cne ($actual -join "`n")) {
                    throw "Runtime mismatch ($execution) $output. Expected $expected. Actual $actual"
                }
            }
        }
    }
    foreach ($level in '-O0','-O1','-O2') {
        $output = "target/named_frames$level.luau"
        & ./target/release/luau_obfuscator.exe tests/named_frames.luau $output --vm --debug-names --compiler $compiler $level --seed 42
        if ($LASTEXITCODE) { throw "Named frame build failed $level" }
        if ((Select-String -Path $output -SimpleMatch 'function t.update(' | Measure-Object).Count -ne 1) {
            throw "Expected one shared update body $level"
        }
        foreach ($execution in '-O1','--codegen') {
            & $luau $execution $output
            if ($LASTEXITCODE) { throw "Named frame test failed $level $execution" }
        }
    }
    & ./target/release/luau_obfuscator.exe tests/recovery/original.luau target/recovery.luau --vm --compiler $compiler
    if ($LASTEXITCODE -ne 0) { throw 'Recovery example failed to compile' }
    & $luau tests/recovery/check.luau
    if ($LASTEXITCODE -ne 0) { throw 'Recovery comparison failed' }
    Write-Output 'Rust tests, Luau compilation, type analysis, and runtime comparison passed.'
} finally { Pop-Location }
