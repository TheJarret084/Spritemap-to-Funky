@echo off
setlocal

set ROOT=%~dp0
cd /d %ROOT%

set BIN=target\release\spritemap_funky.exe
if not exist "%BIN%" (
  echo Binary not found: %BIN%
  echo Run build_windows.bat first.
  exit /b 1
)

set OUT_DIR=dist\Spritemap_to_Funky-windows-x64
if exist "%OUT_DIR%" rmdir /s /q "%OUT_DIR%"
mkdir "%OUT_DIR%"

copy /Y "%BIN%" "%OUT_DIR%\spritemap_funky.exe" >nul
if exist "target\release\spritemap_export.exe" copy /Y "target\release\spritemap_export.exe" "%OUT_DIR%\spritemap_export.exe" >nul
xcopy /E /I /Y ui "%OUT_DIR%\ui" >nul
if exist "%OUT_DIR%\ui\.work" rmdir /s /q "%OUT_DIR%\ui\.work"
if exist "%OUT_DIR%\ui\__pycache__" rmdir /s /q "%OUT_DIR%\ui\__pycache__"
xcopy /E /I /Y assets "%OUT_DIR%\assets" >nul
copy /Y README.md "%OUT_DIR%\README.md" >nul
copy /Y run_ui.bat "%OUT_DIR%\run_ui.bat" >nul
copy /Y how_use_ase_extencion_es.md "%OUT_DIR%\how_use_ase_extencion_es.md" >nul
copy /Y how_use_ase_extencion_en.md "%OUT_DIR%\how_use_ase_extencion_en.md" >nul
if exist "..\LICENSE" copy /Y "..\LICENSE" "%OUT_DIR%\LICENSE" >nul

set ZIP=dist\Spritemap_to_Funky-windows-x64.zip
if exist "%ZIP%" del /f /q "%ZIP%"

powershell -Command "Compress-Archive -Path '%OUT_DIR%' -DestinationPath '%ZIP%'"

echo Release package created: %ZIP%
endlocal
