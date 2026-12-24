@echo off
rem Double-click to install Clean Sweep. Any options are passed on to install.ps1.
if not exist "%~dp0install.ps1" (
    echo Please extract the whole zip first, then run install.cmd from the extracted folder.
    pause
    exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
set code=%errorlevel%
pause
exit /b %code%
