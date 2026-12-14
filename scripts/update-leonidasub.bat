@echo off
chcp 65001 >nul
setlocal EnableExtensions DisableDelayedExpansion

set "SCRIPT_DIR=%~dp0"
if "%SCRIPT_DIR:~-1%"=="\" set "SCRIPT_DIR=%SCRIPT_DIR:~0,-1%"
set "PACK_EXE=%SCRIPT_DIR%\leonidasub-pack.exe"

if not exist "%PACK_EXE%" (
    echo [ERROR] 缺少更新程序，请将 leonidasub-pack.exe 与此脚本放在同一目录。
    echo Place leonidasub-pack.exe next to this script.
    pause
    exit /b 1
)

echo   LeonidaSub   检查并安装更新 / Check and install updates
echo   保留配置和字幕库 / Keeps your settings and subtitle database
(
    "%PACK_EXE%" update "%SCRIPT_DIR%"
    if errorlevel 1 (
        echo [ERROR] 更新失败，请检查上方错误。 / Update failed. Check the error above.
        pause
        exit /b 1
    ) else (
        echo.
        pause
        exit /b 0
    )
)
