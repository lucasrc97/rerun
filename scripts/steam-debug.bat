@echo off
rem Restarts Steam with -cef-enable-debugging (DevTools on 127.0.0.1:8080).
rem Pass --permanent to also create the marker file, so Steam always starts in debug mode.
setlocal
set "STEAM_DIR="
for /f "tokens=2,*" %%A in ('reg query "HKCU\Software\Valve\Steam" /v SteamPath 2^>nul ^| find "SteamPath"') do set "STEAM_DIR=%%B"
if not defined STEAM_DIR set "STEAM_DIR=%ProgramFiles(x86)%\Steam"
set "STEAM_DIR=%STEAM_DIR:/=\%"
if not exist "%STEAM_DIR%\steam.exe" (
  echo Steam not found in "%STEAM_DIR%".
  exit /b 1
)
if /i "%~1"=="--permanent" (
  type nul > "%STEAM_DIR%\.cef-enable-remote-debugging" && echo Created "%STEAM_DIR%\.cef-enable-remote-debugging".
)
tasklist /FI "IMAGENAME eq steam.exe" /NH | find /i "steam.exe" >nul
if not errorlevel 1 (
  echo Closing Steam...
  start "" "%STEAM_DIR%\steam.exe" -shutdown
  set /a WAITED=0
  goto wait
)
goto launch
:wait
timeout /t 1 /nobreak >nul
set /a WAITED+=1
tasklist /FI "IMAGENAME eq steam.exe" /NH | find /i "steam.exe" >nul
if errorlevel 1 goto closed
if %WAITED% GEQ 30 (
  echo Steam did not close within 30 seconds.
  exit /b 1
)
goto wait
:closed
timeout /t 2 /nobreak >nul
:launch
echo Starting Steam in debug mode...
start "" "%STEAM_DIR%\steam.exe" -cef-enable-debugging
endlocal
