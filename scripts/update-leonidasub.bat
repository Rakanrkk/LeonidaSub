@echo off
chcp 65001 >nul
setlocal

set "SCRIPT_DIR=%~dp0"
if "%SCRIPT_DIR:~-1%"=="\" set "SCRIPT_DIR=%SCRIPT_DIR:~0,-1%"
set "PACK_EXE=%SCRIPT_DIR%\leonidasub-pack.exe"

if not exist "%PACK_EXE%" (
    echo [ERROR] leonidasub-pack.exe not found next to this script.
    pause
    exit /b 1
)

"%PACK_EXE%" update "%SCRIPT_DIR%"
echo.
pause
