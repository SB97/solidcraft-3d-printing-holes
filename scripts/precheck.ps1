# Before a release: everything the quality check at tharje.github.io/solidcraft-plugins/quality/
# tests that a script can test, in one run. From the repo root:
#   pwsh .\scripts\precheck.ps1              # all checks
#   pwsh .\scripts\precheck.ps1 -SkipE2E     # without the (slower) e2e scenarios
# Needs PowerShell 7, solidcraft-cli (SOLIDCRAFT_CLI, or the default install path), node, gh (logged in), wasm-tools.
# What it cannot do (installing in the desktop app and using the dialogs) is listed at the end.
#Requires -Version 7
param([switch]$SkipE2E)

# Not 'Stop': a check that fails is reported, and the run goes on to the next one.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$cli = if ($env:SOLIDCRAFT_CLI) { $env:SOLIDCRAFT_CLI } else { 'C:\Program Files\SolidCraft\solidcraft-cli.exe' }
$pkg = Join-Path $root 'dist\solidcraft-3d-printing-holes'
$zip = Join-Path $root 'dist\solidcraft-3d-printing-holes.zip'
$repo = 'SB97/solidcraft-3d-printing-holes'

$results = New-Object System.Collections.Generic.List[object]
function Add-Result([string]$point, [string]$name, [string]$status, [string]$detail = '') {
    $results.Add([pscustomobject]@{ Point = $point; Check = $name; Status = $status; Detail = $detail })
    $color = @{ PASS = 'Green'; WARN = 'Yellow'; FAIL = 'Red' }[$status]
    Write-Host ("{0,-4} [{1}] {2}{3}" -f $status, $point, $name, $(if ($detail) { ": $detail" } else { '' })) -ForegroundColor $color
}
function Test-Ok([string]$point, [string]$name, [bool]$ok, [string]$detail = '', [switch]$Warn) {
    Add-Result $point $name $(if ($ok) { 'PASS' } elseif ($Warn) { 'WARN' } else { 'FAIL' }) $detail
}
function Write-Section([string]$title) { Write-Host "`n== $title" -ForegroundColor Cyan }

$manifest = Get-Content plugin\plugin.json -Raw | ConvertFrom-Json
$version = $manifest.version

# ---------------------------------------------------------------------------------------------
Write-Section '1  Installs and loads in the newest SolidCraft'

$cliVersion = ((& $cli --version) -split '\s+')[-1].TrimStart('v')
$latest = $null
try { $latest = (gh api repos/tangency-labs/solidcraft/releases/latest --jq .tag_name).TrimStart('v') } catch {}
if ($latest) {
    Test-Ok 1 'solidcraft-cli is the newest SolidCraft' ($cliVersion -eq $latest) "installed $cliVersion, newest $latest" -Warn
} else {
    Add-Result 1 'solidcraft-cli is the newest SolidCraft' WARN "installed $cliVersion, newest release unknown (gh api failed)"
}

$cargoVersion = ((Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value)
Test-Ok 1 'version in Cargo.toml = plugin.json' ($cargoVersion -eq $version) "Cargo.toml $cargoVersion, plugin.json $version"

$bad = @($manifest.runtime.entries | Where-Object { $_.name -match '_' } | ForEach-Object { $_.name })
Test-Ok 1 'entry names without _' ($bad.Count -eq 0) ($bad -join ', ')
$len = $manifest.description.Length
Test-Ok 1 'description at most 240 characters' ($len -le 240) "$len characters"

# The GUI form is generated from input_schema: plain types only.
$plain = 'number', 'integer', 'boolean', 'string'
$odd = foreach ($e in $manifest.runtime.entries) {
    foreach ($p in $e.input_schema.properties.PSObject.Properties) {
        $t = $p.Value.type
        if (-not ($t -is [string] -and $plain -contains $t) -or $p.Value.anyOf -or $p.Value.oneOf) { "$($e.name).$($p.Name)" }
    }
}
Test-Ok 1 'form fields are plain number/boolean/string/enum' (@($odd).Count -eq 0) (@($odd) -join ', ')

Write-Host 'cargo test ...'
$out = cargo test 2>&1 | Out-String
$code = $LASTEXITCODE
$summary = ([regex]::Matches($out, 'test result: \w+\. \d+ passed; \d+ failed') | ForEach-Object Value) -join '; '
Test-Ok 1 'cargo test' ($code -eq 0) $summary
if ($code -ne 0) { Write-Host ($out -split "`r?`n" | Select-Object -Last 40 | Out-String) }

Write-Host 'build ...'
if (Test-Path $zip) { Remove-Item $zip -Force }
# build.ps1 throws on a failed step ('Stop'); catch it so the result is reported.
try { $out = & .\scripts\build.ps1 *>&1 | Out-String; $buildError = $null } catch { $buildError = $_ }
$built = (Test-Path $zip) -and -not $buildError
if ($buildError) { $out = "$out$buildError" }
Test-Ok 1 'build.ps1' $built
if (-not $built) { Write-Host $out; Write-Host 'Stopped: nothing to check without a build.' -ForegroundColor Red; exit 1 }

# The host links no WASI: the component may import craft:plugin interfaces only.
$imports = @(wasm-tools component wit (Join-Path $pkg 'plugin.wasm') | Select-String '^\s*import\s+(\S+?);' |
    ForEach-Object { $_.Matches[0].Groups[1].Value })
$foreign = @($imports | Where-Object { $_ -notmatch '^craft:plugin/' })
Test-Ok 1 'component imports only craft:plugin' ($foreign.Count -eq 0) $(if ($foreign) { $foreign -join ', ' } else { $imports -join ', ' })

foreach ($target in @($pkg, $zip)) {
    $out = & $cli plugin check $target 2>&1 | Out-String
    Test-Ok 1 "plugin check $(Split-Path -Leaf $target)" ($LASTEXITCODE -eq 0) (($out -split "`r?`n")[0])
    if ($LASTEXITCODE -ne 0) { Write-Host $out }
}

$entries = @(& "$env:SystemRoot\System32\tar.exe" -t -f $zip)
$want = 'solidcraft-3d-printing-holes/plugin.json', 'solidcraft-3d-printing-holes/plugin.wasm'
$extra = @($entries | Where-Object { $want -notcontains $_ -and $_ -ne 'solidcraft-3d-printing-holes/' })
Test-Ok 1 'zip holds plugin.json + plugin.wasm, forward slashes' ((@($want | Where-Object { $entries -notcontains $_ }).Count -eq 0) -and $extra.Count -eq 0) ($entries -join ', ')

# ---------------------------------------------------------------------------------------------
Write-Section '2+3  Every command runs (defaults and real settings), bodies whole and editable'

# The package folder gets the cases of plugin/tests and the designs they run on, saved fresh from
# the scripts in tests/designs by this CLI. The zip is already built without them.
$tests = Join-Path $pkg 'tests'
if (Test-Path $tests) { Remove-Item $tests -Recurse -Force }
New-Item -ItemType Directory $tests | Out-Null
Copy-Item plugin\tests\*.json $tests
$designsOk = $true
foreach ($d in Get-ChildItem tests\designs\*.json) {
    $null = & $cli run $d.FullName --save (Join-Path $tests "$($d.BaseName).sc") --quiet 2>&1
    if ($LASTEXITCODE -ne 0) { $designsOk = $false; Add-Result 2 "test design $($d.BaseName)" FAIL 'solidcraft-cli run failed' }
}
if ($designsOk) { Add-Result 2 'test designs saved' PASS ((Get-ChildItem tests\designs\*.json).BaseName -join ', ') }

$json = Join-Path $env:TEMP 'solidcraft-3d-printing-holes-precheck.json'
& $cli plugin test $pkg --require-cases --json 2>$null | Out-File $json -Encoding utf8
$testCode = $LASTEXITCODE
try { $report = Get-Content $json -Raw | ConvertFrom-Json } catch { $report = $null }
if ($report) {
    foreach ($c in $report.cases) {
        Test-Ok 2 "case $($c.name)" ($c.status -eq 'passed') "$($c.ms) ms$(if ($c.status -ne 'passed') { ', ' + $c.status + ' ' + $c.reason + $c.error + $c.message })"
    }
    $n = @($report.cases).Count
    $passed = @($report.cases | Where-Object status -eq 'passed').Count
    Test-Ok 2 'plugin test --require-cases' ($testCode -eq 0) "$passed of $n runs passed"
    foreach ($e in $manifest.runtime.entries) {
        $mine = @($report.cases | Where-Object entry -eq $e.name)
        Test-Ok 2 "cases for $($e.name)" ($mine.Count -ge 3) "$($mine.Count) (defaults, settings, refusals)" -Warn
    }
    $slow = @($report.cases | Where-Object { $_.ms -gt 5000 })
    Test-Ok 2 'every run under 5 s (default deadline; the list allows 30 s)' ($slow.Count -eq 0) "slowest $(($report.cases | Measure-Object ms -Maximum).Maximum) ms"
} else {
    Add-Result 2 'plugin test --require-cases' FAIL 'no JSON report'
    & $cli plugin test $pkg --require-cases
}

if ($SkipE2E) {
    Add-Result 3 'e2e (geometry, dof 0, parametric volumes)' WARN 'skipped (-SkipE2E)'
} else {
    Write-Host 'e2e ...'
    $out = node tests/e2e/run.mjs 2>&1 | Out-String
    $fails = @($out -split "`r?`n" | Where-Object { $_ -match '^\s*FAIL' })
    Test-Ok 3 'e2e (geometry, dof 0, parametric volumes)' ($LASTEXITCODE -eq 0) $(if ($fails) { "$($fails.Count) failed" } else { 'all checks passed' })
    $fails | ForEach-Object { Write-Host "     $_" }
}

# ---------------------------------------------------------------------------------------------
Write-Section '4  Asks for no more than it needs, never the network'

$perms = $manifest.runtime.permissions
$asked = if ($perms) { @($perms.PSObject.Properties | ForEach-Object Name) } else { @() }
Test-Ok 4 'no permissions (files, command groups, clock, net)' ($asked.Count -eq 0) $(if ($asked) { $asked -join ', ' } else { 'none' })

$allow = @($manifest.runtime.commands)
$used = @(Get-ChildItem src\*.rs | Select-String -Pattern 'run\(\s*"([a-z_]+(\.[a-z_]+)+)"' -AllMatches |
    ForEach-Object { $_.Matches } | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
# Calls split over lines: also take every quoted command id that names an allowlisted command.
$quoted = @(Get-ChildItem src\*.rs | Select-String -Pattern '"([a-z_]+(\.[a-z_]+)+)"' -AllMatches |
    ForEach-Object { $_.Matches } | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
$unused = @($allow | Where-Object { $quoted -notcontains $_ })
$missing = @($used | Where-Object { $allow -notcontains $_ })
Test-Ok 4 'every allowlisted command is used in src' ($unused.Count -eq 0) $(if ($unused) { 'unused: ' + ($unused -join ', ') } else { "$($allow.Count) commands" })
Test-Ok 4 'every command called in src is allowlisted' ($missing.Count -eq 0) ($missing -join ', ')

# ---------------------------------------------------------------------------------------------
Write-Section '5+6  Licence, README, release with its zip, issues'

Test-Ok 5 'LICENSE' (Test-Path LICENSE)
Test-Ok 5 'README.md' (Test-Path README.md)
$firstImage = [regex]::Match((Get-Content README.md -Raw), '!\[[^\]]*\]\(([^)\s]+)').Groups[1].Value
Test-Ok 5 'README opens with docs/cover.png (card image on the list)' ($firstImage -eq 'docs/cover.png' -and (Test-Path docs\cover.png)) "first image: $firstImage"

$info = $null
try { $info = gh repo view $repo --json hasIssuesEnabled,licenseInfo,repositoryTopics,defaultBranchRef | ConvertFrom-Json } catch {}
if ($info) {
    Test-Ok 5 'GitHub detects an open source licence' ([bool]$info.licenseInfo) $info.licenseInfo.name
    Test-Ok 5 'topic solidcraft-plugin (how the list finds the repo)' (@($info.repositoryTopics.name) -contains 'solidcraft-plugin')
    Test-Ok 6 'issues enabled' $info.hasIssuesEnabled
} else {
    Add-Result 5 'GitHub repo settings' WARN 'gh repo view failed (logged in?)'
}

$tag = "v$version"
$tagExists = [bool](git tag --list $tag)
Test-Ok 5 "tag $tag is still free (bump the version first)" (-not $tagExists) $(if ($tagExists) { 'exists already: this version was released' } else { 'free' }) -Warn
$branch = git rev-parse --abbrev-ref HEAD
$dirty = @(git status --porcelain)
Test-Ok 5 'working tree clean' ($dirty.Count -eq 0) "$($dirty.Count) changed file(s) on $branch" -Warn
$default = if ($info) { $info.defaultBranchRef.name } else { 'main' }
Test-Ok 5 "on $default (the list reads plugin.json from it)" ($branch -eq $default) "on $branch" -Warn

# ---------------------------------------------------------------------------------------------
$fail = @($results | Where-Object Status -eq 'FAIL').Count
$warn = @($results | Where-Object Status -eq 'WARN').Count
$pass = @($results | Where-Object Status -eq 'PASS').Count
Write-Section 'By hand in the desktop app (the quality check does this too)'
Write-Host "  - Preferences > Plugins > Install plugin... > $zip"
Write-Host '  - Plugins > 3D Printing Holes > Teardrop...: a circle selected; every Tip direction; Apply to all'
Write-Host '    with the sketch open and closed; an empty design (example hole)'
Write-Host '  - Sacrificial Bridges...: counterbore floor, hex nut trap, Third step on/off; an empty design'
Write-Host '  - Edit a parameter afterwards (hole diameter): the shape follows; Undo removes the whole run'
Write-Host ''
$color = if ($fail) { 'Red' } elseif ($warn) { 'Yellow' } else { 'Green' }
Write-Host "$pass passed, $warn warning(s), $fail failed" -ForegroundColor $color
exit $(if ($fail) { 1 } else { 0 })
