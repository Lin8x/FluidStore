<#
FluidStore installer for Windows. For your user only, no administrator, safe to run again.

  irm https://raw.githubusercontent.com/Lin8x/FluidStore/main/install.ps1 | iex

The download is checked against SHA256SUMS, and SHA256SUMS against the FluidStore release key
(needs gpg from Gpg4win or Git for Windows), before anything is installed.
Remove it in Settings, Apps, Installed apps.
#>
param([string]$Version = "", [switch]$InsecureSkipSignature)
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
$Repo = "Lin8x/FluidStore"
$Fingerprint = "DC660D8175B864574B3F02AC82E2946E6AC08EBF"   # filled in by scripts/make-signing-keys.sh
function Say($m) { Write-Host $m -ForegroundColor Cyan }
if (-not $Version) { $Version = (Invoke-RestMethod "https://api.github.com/repos/$Repo/releases/latest").tag_name }
$Version = $Version.TrimStart("v")
$file = "FluidStore-windows-x64-setup.exe"; $base = "https://github.com/$Repo/releases/download/v$Version"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("fs-" + [Guid]::NewGuid()); New-Item -ItemType Directory $tmp | Out-Null
try {
  Say "Downloading FluidStore $Version"
  foreach ($f in @($file, "SHA256SUMS", "SHA256SUMS.asc")) { Invoke-WebRequest "$base/$f" -OutFile (Join-Path $tmp $f) -UseBasicParsing }
  if ($InsecureSkipSignature) { Say "Warning: skipping the signature check." }
  else {
    $gpg = (Get-Command gpg -ErrorAction SilentlyContinue).Source
    if (-not $gpg) { foreach ($c in @("$env:ProgramFiles\Git\usr\bin\gpg.exe", "${env:ProgramFiles(x86)}\GnuPG\bin\gpg.exe", "$env:ProgramFiles\GnuPG\bin\gpg.exe")) { if (Test-Path $c) { $gpg = $c; break } } }
    if (-not $gpg) { throw "gpg is needed to check the download. Install it with: winget install GnuPG.Gpg4win, or pass -InsecureSkipSignature." }
    $env:GNUPGHOME = Join-Path $tmp "gnupg"; New-Item -ItemType Directory $env:GNUPGHOME | Out-Null
    $key = Join-Path $tmp "key.asc"; Invoke-WebRequest "https://raw.githubusercontent.com/$Repo/main/docs/release-key.asc" -OutFile $key -UseBasicParsing
    $ErrorActionPreference = "Continue"
    & $gpg --batch --quiet --import $key 2>$null
    $status = & $gpg --batch --status-fd 1 --verify (Join-Path $tmp "SHA256SUMS.asc") (Join-Path $tmp "SHA256SUMS") 2>$null
    $ErrorActionPreference = "Stop"
    if (-not ($status | Select-String -SimpleMatch "VALIDSIG $Fingerprint")) { throw "SHA256SUMS is not signed by the FluidStore release key. Nothing was installed." }
    Say "Signature OK."
  }
  $line = Get-Content (Join-Path $tmp "SHA256SUMS") | Where-Object { $_ -match "^([0-9a-f]{64})\s+\*?$([regex]::Escape($file))$" } | Select-Object -First 1
  if (-not $line -or ($line -split "\s+")[0] -ne (Get-FileHash (Join-Path $tmp $file) -Algorithm SHA256).Hash.ToLower()) { throw "The download doesn't match the signed list. Nothing was installed." }
  Say "Checksum OK."
  $p = Start-Process (Join-Path $tmp $file) -ArgumentList "/S" -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "The installer stopped with code $($p.ExitCode)." }
  Say "FluidStore $Version is installed. Find it in the Start menu. It updates itself."
} finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
