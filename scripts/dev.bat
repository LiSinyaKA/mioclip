@echo off
rem Run the debug build with its console, so the log is visible.
rem
rem Ctrl+C here to quit, or use the tray menu. Arguments pass through:
rem   dev.bat -Example demo
rem   dev.bat -Log trace
setlocal
chcp 65001 >nul

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0dev.ps1" %*
set rc=%errorlevel%

echo.
if not "%rc%"=="0" echo [failed] exit code %rc%
pause
endlocal
