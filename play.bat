@echo off
setlocal
cd /d "%~dp0"

echo Building Carnivores: Bevy Edition...
cargo build
if errorlevel 1 (
    echo.
    echo Build failed - see the errors above.
    pause
    exit /b 1
)

rem Keep the console open if the game crashes on startup.
target\debug\carnivores-bevy.exe
if errorlevel 1 pause
