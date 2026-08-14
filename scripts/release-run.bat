@echo off
rem Build a release flyclip and start it. The one to double-click when you just
rem want to try it.
rem
rem flyclip has no window at startup - look for the tray icon.
setlocal
chcp 65001 >nul

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0release.ps1" -Run %*
set rc=%errorlevel%

echo.
if not "%rc%"=="0" echo [failed] exit code %rc%
pause
endlocal
