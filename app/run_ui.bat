@echo off
setlocal
cd /d "%~dp0"
python ui\server.py %*
endlocal
