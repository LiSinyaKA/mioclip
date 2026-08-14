@echo off
rem Build a release flyclip. Double-click me, or run from a terminal with
rem arguments: release.bat -SkipChecks
setlocal
chcp 65001 >nul

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0release.ps1" %*
set rc=%errorlevel%

echo.
if not "%rc%"=="0" echo [failed] exit code %rc%
pause
endlocal
