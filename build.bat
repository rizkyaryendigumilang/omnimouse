@echo off
setlocal
echo =======================================================
echo Building OmniMouse Standalone Single-Binary (.exe)
echo =======================================================

cd /d "%~dp0"

set PYINSTALLER_PATH=C:\Users\rizky\AppData\Roaming\Python\Python314\Scripts\pyinstaller.exe

if not exist "%PYINSTALLER_PATH%" (
    echo pyinstaller not found at %PYINSTALLER_PATH%
    exit /b 1
)

"%PYINSTALLER_PATH%" --onefile --noconsole --name "OmniMouse" --manifest "app.manifest" --clean main.py

if exist "dist\OmniMouse.exe" (
    copy /y "dist\OmniMouse.exe" "OmniMouse.exe"
    echo.
    echo =======================================================
    echo BUILD SUCCESS!
    echo Standalone executable created at:
    echo %~dp0OmniMouse.exe
    echo =======================================================
) else (
    echo.
    echo Build failed. Check errors above.
    exit /b 1
)

endlocal
