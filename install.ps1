# Installer Otomatis Waja untuk Windows
# Cara pakai: irm https://raw.githubusercontent.com/jokobim12/Waja/main/install.ps1 | iex

$ErrorActionPreference = "Stop"

$InstallDir = "$env:USERPROFILE\.waja\bin"
$ExePath = "$InstallDir\waja.exe"
$ReleaseUrl = "https://github.com/jokobim12/Waja/releases/latest/download/waja.exe"

Write-Host ""
Write-Host "==========================================" -ForegroundColor DarkYellow
Write-Host "  Menginstall Waja Framework..." -ForegroundColor Yellow
Write-Host "==========================================" -ForegroundColor DarkYellow

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Hentikan proses waja.exe yang masih berjalan agar file bisa diperbarui
Stop-Process -Name "waja" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

if (Test-Path ".\target\release\waja.exe") {
    Write-Host "[1/3] Menggunakan build lokal target\release\waja.exe..."
    Copy-Item -Force ".\target\release\waja.exe" $ExePath
} else {
    Write-Host "[1/3] Mengunduh waja.exe dari GitHub Releases..."
    Invoke-WebRequest -Uri $ReleaseUrl -OutFile $ExePath
}

Write-Host "[2/3] Menambahkan Waja ke PATH Windows..."
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$InstallDir*") {
    [Environment]::SetEnvironmentVariable("Path", "$InstallDir;$UserPath", "User")
}
$env:Path = "$InstallDir;$env:Path"

Write-Host "[3/3] Memasang ekstensi warna & logo WAJA ke editor (VS Code / Cursor / Antigravity)..."
& $ExePath pasang-editor

Write-Host ""
Write-Host "Berhasil! Waja sudah siap dipakai:" -ForegroundColor Green
& $ExePath --versi
Write-Host ""
Write-Host "Coba buat proyek pertama kamu:" -ForegroundColor Cyan
Write-Host "  waja baru toko-banjar"
Write-Host "  cd toko-banjar"
Write-Host "  waja jalan"
