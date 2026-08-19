@echo off
rem FlyClip Windows Installer Builder
rem Double-click to run, or execute from terminal with arguments.
setlocal
chcp 65001 >nul
cd /d "%~dp0\.."

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0package-installer.ps1" %*
set rc=%errorlevel%

echo.
if not "%rc%"=="0" (
    echo [ERROR] Installer build failed with exit code %rc%
)
pause
endlocal
