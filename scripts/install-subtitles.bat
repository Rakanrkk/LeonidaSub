@echo off
chcp 65001 >nul
setlocal

set "SCRIPT_DIR=%~dp0"
set "PACK_EXE=%SCRIPT_DIR%leonidasub-pack.exe"
set "DB_DIR=%SCRIPT_DIR%LeonidaSub\db"

if not exist "%PACK_EXE%" (
    echo [ERROR] leonidasub-pack.exe not found next to this script.
    echo Please extract the complete LeonidaSub-windows-x64.zip into your game's mods\ folder.
    pause
    exit /b 1
)

echo ====================================================================
echo   LeonidaSub Pure-Subtitle Database Installer
echo   Fetches SQLite subtitles via HTTP Range (skips ~1.9 GB fingerprints)
echo ====================================================================
echo.
echo   Target directory: %DB_DIR%
echo.
echo   [1] Full 4-Channel Pack (Music + Radio + NPC + Police, ~165 MB download)
echo   [2] Fast 3-Channel Pack (Music + Radio + NPC only, ~30 MB download)
echo   [Q] Cancel
echo.
set /p "CHOICE=Select option [1/2/Q] (default 1): "
if /i "%CHOICE%"=="Q" exit /b 0
if "%CHOICE%"=="" set "CHOICE=1"

echo.
if "%CHOICE%"=="2" (
    "%PACK_EXE%" fetch "%DB_DIR%" --no-police
) else (
    "%PACK_EXE%" fetch "%DB_DIR%"
)

if errorlevel 1 (
    echo.
    echo [ERROR] Download failed. Check your network connection or proxy and re-run this script.
    echo Existing completed files are automatically skipped on retry.
    pause
    exit /b 1
)

echo.
echo ====================================================================
echo   Done! Launch Grand Theft Auto VI to use LeonidaSub.
echo   Hotkeys: PageUp (toggle) ^| PageDown (bilingual) ^| End (preview)
echo ====================================================================
pause
