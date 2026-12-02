@echo off
setlocal
cd /d "%~dp0"

rem Assembles the standalone release folder and its zip: the exe, the port's
rem assets and the three games' data, laid out the way a Carnivores mod ships
rem its own folder. The data comes from the retail installs on this machine;
rem none of it is in git, which is what keeps the repository small.

set DIST=dist\CarnivoresBevyEdition
set C1Data=Carnivores1\HUNTDAT
set C2Data=extracted\carnivores2\HUNTDAT
set IAData=Carnivores_Ice_Age_V2\Carnivores Ice Age\HUNTDAT

echo Building Carnivores: Bevy Edition...
cargo build --release
if errorlevel 1 goto fail

if not exist assets\original (
    echo Converting the games' art...
    cargo run --release --bin import_assets
    if errorlevel 1 goto fail
)

if exist "%DIST%" rd /s /q "%DIST%"
mkdir "%DIST%"
copy /y target\release\carnivores-bevy.exe "%DIST%\" >nul

echo Copying assets...
xcopy assets "%DIST%\assets" /E /I /Q /Y >nul
if errorlevel 1 goto fail

echo Copying game data...
xcopy "%C1Data%" "%DIST%\data\c1\HUNTDAT" /E /I /Q /Y >nul
if errorlevel 1 goto fail
xcopy "%C2Data%" "%DIST%\data\c2\HUNTDAT" /E /I /Q /Y >nul
if errorlevel 1 goto fail
xcopy "%IAData%" "%DIST%\data\ia\HUNTDAT" /E /I /Q /Y >nul
if errorlevel 1 goto fail

echo Zipping...
powershell -NoProfile -Command "Compress-Archive -Path '%DIST%\*' -DestinationPath 'dist\CarnivoresBevyEdition.zip' -Force"
if errorlevel 1 goto fail

echo.
echo dist\CarnivoresBevyEdition.zip is ready.
exit /b 0

:fail
echo.
echo Packaging failed - see the errors above.
pause
exit /b 1
