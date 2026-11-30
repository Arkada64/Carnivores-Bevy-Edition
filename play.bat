@echo off
setlocal
cd /d "%~dp0"

echo Building Open Carnivores...
cargo build
if errorlevel 1 (
    echo.
    echo Build failed - see the errors above.
    pause
    exit /b 1
)

rem Keep the console open if the game crashes on startup.
target\debug\open-carnivores.exe
if errorlevel 1 pause
