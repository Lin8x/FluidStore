# Made by FluidStore. Installs an app the way the store will, opens it and takes it away again.
param([Parameter(Mandatory)][ValidateSet('winget', 'choco')][string]$Store)
$ErrorActionPreference = 'Stop'
$name = (Get-Content "$PSScriptRoot/publish.json" -Raw | ConvertFrom-Json).$Store.name
$dir = "$PSScriptRoot/out/$Store"
function Check($what) { if ($LASTEXITCODE) { Write-Host "::error::$what (code $LASTEXITCODE)"; exit 1 } }
function Links { Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu", "$env:ProgramData\Microsoft\Windows\Start Menu" -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object FullName }
$before = @(Links)
if ($Store -eq 'winget') {
  if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    Install-PackageProvider -Name NuGet -Force | Out-Null
    Install-Module Microsoft.WinGet.Client -Force -Repository PSGallery
    Repair-WinGetPackageManager -AllUsers -Latest
    $env:Path += ";$env:LOCALAPPDATA\Microsoft\WindowsApps"
  }
  winget validate --manifest $dir --disable-interactivity
  Check 'WinGet found a mistake in the files'
  winget settings --enable LocalManifestFiles | Out-Null
  winget install --manifest $dir --silent --accept-package-agreements --accept-source-agreements --disable-interactivity
  Check "It doesn't install"
} else {
  Push-Location $dir
  choco pack
  Check 'Chocolatey found a mistake in the files'
  choco install $name --source . --yes --no-progress
  Check "It doesn't install"
  Pop-Location
}
$new = @(Links | Where-Object { $_ -notin $before -and $_ -notmatch 'uninstall' })
if (-not $new) { Write-Host '::warning::It installs, but adds nothing to the Start menu, so it was not opened'; exit 0 }
$to = (New-Object -ComObject WScript.Shell).CreateShortcut($new[0]).TargetPath
$run = Start-Process $to -PassThru
Start-Sleep 15
if ($run.HasExited -and $run.ExitCode) { Write-Host "::error::It installs, but it doesn't open (code $($run.ExitCode))"; exit 1 }
Write-Host 'It opens.'
if (-not $run.HasExited) { Stop-Process -Id $run.Id -Force -ErrorAction SilentlyContinue }
exit 0
