@echo off
chcp 65001 >nul
setlocal EnableExtensions DisableDelayedExpansion

set "SCRIPT_DIR=%~dp0"
set "PACK_EXE=%SCRIPT_DIR%leonidasub-pack.exe"
set "DB_DIR=%SCRIPT_DIR%LeonidaSub\db"

if not exist "%PACK_EXE%" (
    echo [ERROR] 缺少安装程序，请将 leonidasub-pack.exe 与此脚本放在同一目录。
    echo Place leonidasub-pack.exe next to this script.
    pause
    exit /b 1
)

echo ====================================================================
echo   LeonidaSub   字幕安装 / Install subtitles
echo   来源 / Source   Veyra-LocalizationPlus 2026.12.7 ^(GitHub Releases^)
echo ====================================================================
echo.
echo   目录 / Folder   "%DB_DIR%"
echo.
echo   [1] 歌词、电台、路人、警频   Full pack      ~165 MiB   预留 / Free 3 GiB
echo   [2] 歌词、电台、路人         No police       ~30 MiB   预留 / Free 200 MiB
echo   [Q] 取消 / Cancel
echo.
:select
set "CHOICE=1"
set /p "CHOICE=选择 / Select [1/2/Q]  默认 / Default 1  "
setlocal EnableDelayedExpansion
if /i "!CHOICE!"=="Q" exit /b 0
if "!CHOICE!"=="1" goto full
if "!CHOICE!"=="2" goto fast
endlocal
goto select

:full
endlocal
"%PACK_EXE%" fetch "%DB_DIR%"
goto result

:fast
endlocal
"%PACK_EXE%" fetch "%DB_DIR%" --no-police

:result

if errorlevel 1 (
    echo.
    echo [ERROR] 请检查上方错误后重试，已完成的文件会自动跳过。
    echo Check the error above and retry. Completed files will be skipped.
    pause
    exit /b 1
)

echo.
echo ====================================================================
echo   安装完成 / Subtitles installed
echo   PageUp 显隐 / Toggle   PageDown 双语 / Bilingual   End 预览 / Preview
echo ====================================================================
pause
exit /b 0
