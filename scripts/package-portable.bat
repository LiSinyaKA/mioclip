@echo off
rem FlyClip Portable Package Builder
rem Double-click to run, or execute from terminal with arguments.
setlocal
chcp 65001 >nul
cd /d "%~dp0\.."

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0package-portable.ps1" %*
set rc=%errorlevel%

echo.
if not "%rc%"=="0" (
    echo [ERROR] Package build failed with exit code %rc%
)
pause
endlocal
