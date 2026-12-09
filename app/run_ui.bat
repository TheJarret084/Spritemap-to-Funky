@echo off
setlocal
cd /d "%~dp0"

if exist "%~dp0spritemap_funky.exe" (
  "%~dp0spritemap_funky.exe" ui %*
  goto :end
)
if exist "%~dp0target\release\spritemap_funky.exe" (
  "%~dp0target\release\spritemap_funky.exe" ui %*
  goto :end
)
if exist "%~dp0target\debug\spritemap_funky.exe" (
  "%~dp0target\debug\spritemap_funky.exe" ui %*
  goto :end
)
python "%~dp0ui\server.py" %*

:end
endlocal
