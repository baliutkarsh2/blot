# Builds everything people download, into out\release.
# Needs Rust and Inno Setup 6. Run it from anywhere. ISCC can name the compiler.

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root 'out\release'
Set-Location $root

$places = $env:ISCC, "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
$compiler = $places | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $compiler) { throw 'Inno Setup 6 is not installed' }

cargo build --release --locked -p blot-win
if ($LASTEXITCODE) { throw 'The build failed' }

if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory $out | Out-Null
& $compiler /Q (Join-Path $PSScriptRoot 'blot.iss')
if ($LASTEXITCODE) { throw 'The installer failed' }

$bag = Join-Path $out 'bag'
New-Item -ItemType Directory $bag | Out-Null
Copy-Item 'target\release\blot.exe' "$bag\Blot.exe"
Copy-Item "$PSScriptRoot\READ-ME.txt" $bag
Copy-Item 'LICENSE' "$bag\LICENSE.txt"
Copy-Item 'THIRD-PARTY.md' "$bag\THIRD-PARTY.txt"
Compress-Archive "$bag\*" "$out\Blot-portable.zip"
Remove-Item $bag -Recurse

$files = Get-ChildItem $out -File | Sort-Object Name
$lines = $files | ForEach-Object { "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)" }
[IO.File]::WriteAllText("$out\SHA256SUMS.txt", ($lines -join "`n") + "`n")
Get-ChildItem $out | Select-Object Name, Length | Format-Table -AutoSize
