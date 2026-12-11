@echo off
setlocal EnableExtensions
cd /d "%~dp0"

set "MODE=release"
set "AUTO_RUN=0"
set "NO_PAUSE=0"

:parse_args
if "%~1"=="" goto :run_build
if /i "%~1"=="debug" set "MODE=debug"
if /i "%~1"=="release" set "MODE=release"
if /i "%~1"=="run" set "AUTO_RUN=1"
if /i "%~1"=="test" set "MODE=test"
if /i "%~1"=="--no-pause" set "NO_PAUSE=1"
shift
goto :parse_args

:run_build
where cargo >nul 2>&1
if errorlevel 1 (
    echo [ERROR] cargo was not found on PATH. Install Rust via https://rustup.rs
    if "%NO_PAUSE%"=="0" pause
    exit /b 1
)

if "%MODE%"=="test" (
    echo === Running dankui workspace tests ===
    cargo test --workspace
    if errorlevel 1 goto :build_failed
    echo.
    echo [OK] All tests passed.
    if "%NO_PAUSE%"=="0" pause
    exit /b 0
)

if "%MODE%"=="debug" (
    echo === Building dankui [DEBUG] ===
    cargo build --workspace
    if errorlevel 1 goto :build_failed
    set "OUT_EXE=%~dp0target\debug\dankui.exe"
    set "OUT_DLL=%~dp0target\debug\dank.dll"
) else (
    echo === Building dankui [RELEASE] ===
    cargo build --workspace --release
    if errorlevel 1 goto :build_failed
    set "OUT_EXE=%~dp0target\release\dankui.exe"
    set "OUT_DLL=%~dp0target\release\dank.dll"
)

echo.
echo [OK] Build succeeded:
echo      %OUT_EXE%
echo      %OUT_DLL%
echo.

if "%AUTO_RUN%"=="1" (
    start "" "%OUT_EXE%"
    exit /b 0
)

if "%NO_PAUSE%"=="1" exit /b 0

set "LAUNCH="
set /p "LAUNCH=Press [R] + Enter to launch now, or Enter to exit: "
if /i "%LAUNCH%"=="R" (
    start "" "%OUT_EXE%"
)
exit /b 0

:build_failed
echo.
echo [FAILED] Build exited with error %ERRORLEVEL%.
if "%NO_PAUSE%"=="0" pause
exit /b 1
