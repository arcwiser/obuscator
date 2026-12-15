# Package the tested binaries and verify the two-argument CLI from another directory.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$bundle = Join-Path $root 'target/windows'
$compiler = Join-Path $root 'tools/luau/luau-compile.exe'
if ((Get-FileHash -LiteralPath $compiler -Algorithm SHA256).Hash -ne '411C317E00EAFBE598F5442470523596E0E064ACD1E6E57D8FC6A56620A002F6') {
    throw 'Expected the official Luau 0.750 Windows compiler'
}
New-Item -Path $bundle -ItemType Directory -Force | Out-Null
Copy-Item -LiteralPath $compiler -Destination $bundle
Copy-Item -LiteralPath (Join-Path $root 'target/release/luau_obfuscator.exe') -Destination $bundle
Copy-Item -LiteralPath (Join-Path $root 'README.md') -Destination $bundle
Copy-Item -Path (Join-Path $root 'third-party/luau/*.txt') -Destination $bundle
$cli = Join-Path $bundle 'luau_obfuscator.exe'
$runner = Join-Path $root 'tools/luau/luau.exe'
$probe = Join-Path $root 'target/package probe'
New-Item -Path $probe -ItemType Directory -Force | Out-Null
Push-Location $probe
try {
    & $cli (Join-Path $root 'tests/native_yes.luau') 'native.inc' --bytecode-numbers
    if ($LASTEXITCODE -or (Get-Content -Raw 'native.inc') -cnotmatch '\A14(?:,[0-9]{1,3})+\z') {
        throw 'Expected one decimal bytecode stream'
    }
    'local function calculateBonus(score) return score * 3 + 1 end print(calculateBonus(14))' |
        Set-Content -Encoding Ascii -LiteralPath 'no literals.luau'
    & $cli 'no literals.luau' output.luau
    if ($LASTEXITCODE -ne 0) { throw 'Default VM build failed' }
    & $cli --check output.luau
    if ($LASTEXITCODE -ne 0) { throw 'Packaged syntax checker rejected generated VM' }
    $before = (Get-FileHash output.luau).Hash
    'if true then print(1)' | Set-Content -Encoding Ascii -LiteralPath 'unfinished.luau'
    & $cli --check unfinished.luau
    if ($LASTEXITCODE -ne 1) { throw 'Missing end was not rejected' }
    'break' | Set-Content -Encoding Ascii -LiteralPath 'invalid.luau'
    & $cli invalid.luau output.luau --source
    if ($LASTEXITCODE -ne 1) { throw 'Invalid loop control passed validation' }
    if ((Get-FileHash output.luau).Hash -ne $before) { throw 'Failed validation changed the output' }
    if (Select-String -LiteralPath output.luau -Pattern 'calculateBonus' -Quiet) {
        throw 'Default mode retained original function'
    }
    $answer = & $runner output.luau
    if ($LASTEXITCODE -ne 0 -or $answer -cne '43') { throw 'Packaged output failed' }
    'yes = true if yes == true then print(yes) end' | Set-Content -Encoding Ascii -LiteralPath 'yes.luau'
    & $cli yes.luau yes.vm.luau --seed 42
    if ($LASTEXITCODE) { throw 'Constant pool example failed to build' }
    $legacyTable = '\blocal\s+(\w+)\s*=\s*\{((?:\s*"(?:\\\d{3})+"\s*,?)+)\}'
    if ((Get-Content -Raw yes.vm.luau) -match $legacyTable) { throw 'Legacy string format emitted' }
    $answer = & $runner yes.vm.luau
    if ($LASTEXITCODE -or $answer -cne 'true') { throw 'Constant pool example failed' }
    Write-Output 'Windows package smoke test passed'
} finally { Pop-Location }
