@echo off
setlocal

rem Build Spritemap to Funky (Rust + UI embebida) on Windows.
rem Requirements: Rust toolchain (cargo). Python es opcional para el puente UI.

cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
  echo cargo no esta instalado.
  echo Instala Rust desde https://rustup.rs y vuelve a intentarlo.
  exit /b 1
)

cargo build --release
if errorlevel 1 exit /b 1

echo.
echo Binario: %CD%\target\release\spritemap_funky.exe
echo UI:      %CD%\target\release\spritemap_funky.exe ui
endlocal
