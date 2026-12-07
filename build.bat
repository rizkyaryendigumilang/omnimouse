@echo off
setlocal
echo =======================================================
echo Building OmniMouse Studio (100%% Native Rust + Installer)
echo =======================================================

cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
    echo cargo not found in PATH. Install Rust from https://rustup.rs
    exit /b 1
)

cargo build --release
if errorlevel 1 (
    echo Build failed. Check compiler output above.
    exit /b 1
)

if exist "target\release\OmniMouse.exe" (
    taskkill /F /IM OmniMouse.exe >nul 2>nul
    copy /Y "target\release\OmniMouse.exe" "OmniMouse.exe" >nul
    powershell -NoProfile -ExecutionPolicy Bypass -File "installers\windows\build_installer.ps1"
    echo.
    echo =======================================================
    echo BUILD SUCCESS! (100%% Native Rust + Windows Installer^)
    echo Portable : %~dp0OmniMouse.exe
    echo Installer: %~dp0dist-release\
    echo =======================================================
) else (
    echo Build output missing.
    exit /b 1
)

endlocal
