# Build a portable Windows zip into dist\.
#   powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$name = "Snipr-$version-windows-x64"
$out = "dist\$name"

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item target\release\snip.exe "$out\Snipr.exe"
Copy-Item README.md, LICENSE, assets\icon.png $out

# "Start with Windows" helper: adds a shortcut to the Startup folder.
@'
$startup = [Environment]::GetFolderPath("Startup")
$shell = New-Object -ComObject WScript.Shell
$lnk = $shell.CreateShortcut((Join-Path $startup "Snipr.lnk"))
$lnk.TargetPath = Join-Path $PSScriptRoot "Snipr.exe"
$lnk.Arguments = "daemon"
$lnk.Save()
Write-Host "Snipr will start when you sign in."
'@ | Set-Content "$out\start-with-windows.ps1"

$zip = "dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "Done: $zip"
