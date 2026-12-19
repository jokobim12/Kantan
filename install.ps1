# Installer Otomatis Waja untuk Windows
# Cara pakai: powershell -c "irm https://raw.githubusercontent.com/jokobim12/Waja/main/install.ps1 | iex"

$ErrorActionPreference = "Stop"

$InstallDir = "$env:USERPROFILE\.waja\bin"
$ExePath = "$InstallDir\waja.exe"
$ReleaseUrl = "https://github.com/jokobim12/Waja/releases/latest/download/waja.exe"

Write-Host ""
Write-Host "  WAJA FRAMEWORK" -ForegroundColor DarkYellow
Write-Host ""

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Hentikan proses waja.exe yang masih berjalan agar file bisa diperbarui
Stop-Process -Name "waja" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

if (Test-Path ".\target\release\waja.exe") {
    Write-Host "  [1/3] Manyiapakan waja.exe..."
    Copy-Item -Force ".\target\release\waja.exe" $ExePath
} else {
    Write-Host "  [1/3] Maambil waja.exe..."
    Invoke-WebRequest -Uri $ReleaseUrl -OutFile $ExePath
}

Write-Host "  [2/3] Manyambungakan Waja ka sistem..."
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$InstallDir*") {
    [Environment]::SetEnvironmentVariable("Path", "$InstallDir;$UserPath", "User")
}
$env:Path = "$InstallDir;$env:Path"

Write-Host "  [3/3] Mamasang dukungan editor..."
try {
    & $ExePath pasang-editor | Out-Null
} catch {
    # Lanjut walau editor belum terpasang
}

$Ver = (& $ExePath --versi).Trim()
Write-Host ""
Write-Host "  Tuntung! $Ver sudah siap dipakai." -ForegroundColor Green
Write-Host "  Dokumentasi : https://github.com/jokobim12/Waja#readme" -ForegroundColor Cyan
Write-Host "  Waja Sampai Kaputing." -ForegroundColor DarkGray
Write-Host ""
