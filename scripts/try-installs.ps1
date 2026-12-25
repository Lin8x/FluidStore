# Real installs and removals on GitHub's Windows machine. Not for your own computer.
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "This changes real apps, so it only runs in CI." }
cargo build -q -p fluidstore-cli
$Exe = "target/debug/fluidstore.exe"
function Ok($m) { Write-Host "ok    $m" }
function Run { & $Exe @args 2>$null; if ($LASTEXITCODE -ne 0) { & $Exe @args; throw "failed: $args" } }
function Has($src, $id) { ((Run installed --only $src --json | Out-String | ConvertFrom-Json).packages | Where-Object { $_.id -eq $id }).Count -gt 0 }
Run sources
$r = Run search 7zip --json | Out-String | ConvertFrom-Json
if (-not ($r.results | Where-Object { $_.from.source -contains "winget" })) { throw "winget search found nothing" }; Ok "winget: search"
$id = "sharkdp.bat"
$i = Run info winget $id --json | Out-String | ConvertFrom-Json; if (-not $i.version) { throw "no details" }; Ok "winget: details"
Run install winget $id winget --yes; if (-not (Has "winget" $id)) { throw "not installed" }; Ok "winget: install"
Run remove winget $id --yes; if (Has "winget" $id) { throw "still there" }; Ok "winget: remove"
Run install choco hexyl --yes; if (-not (Has "choco" "hexyl")) { throw "not installed" }; Ok "chocolatey: install"
Run hold choco hexyl --yes; Run remove choco hexyl --yes; if (Has "choco" "hexyl") { throw "still there" }; Ok "chocolatey: hold and remove"
Run updates | Select-Object -Last 1; Ok "updates"
$f = (Run fluid --json | Out-String | ConvertFrom-Json) | Where-Object { $_.app.id -eq "fluidlibrary" }
if ($f.file.name -notlike "*windows-x64-setup.exe") { throw "wrong file: $($f.file.name)" }; Ok "fluid: picks the Windows installer"
Run install web https://www.wikipedia.org/ --yes
$lnk = "$env:APPDATA/Microsoft/Windows/Start Menu/Programs/Wikipedia.lnk"
$t = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
if ($t.Arguments -ne "--app=https://www.wikipedia.org/" -or -not (Test-Path $t.TargetPath)) { throw "wrong shortcut: $($t.TargetPath) $($t.Arguments)" }; Ok "web app: add ($($t.IconLocation))"
Run remove web https://www.wikipedia.org/ --yes; if (Test-Path $lnk) { throw "still there" }; Ok "web app: remove"
Write-Host "All real installs worked."
