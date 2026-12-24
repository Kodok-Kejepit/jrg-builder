@echo off
rem Pembuka JRG IDE++ di Windows: jendela hitam ini pelayannya, dan tertutup sendiri sesudah IDE ditutup.
title JRG IDE++
setlocal DisableDelayedExpansion
set "AKAR=%~dp0"
set "PATH=%AKAR%bin;%PATH%"
set "JRG_JRGC=%AKAR%bin\jrgc.exe"
set "JRG_IDE_KOMPUTER=1"
set "JRG_SOPAN=1"
set "JRG_BAHASA=id"
cd /d "%AKAR%ide"
"%AKAR%bin\jrgc.exe" src\main.jrg
if errorlevel 1 pause
