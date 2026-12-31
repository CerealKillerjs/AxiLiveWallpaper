@echo off
cd /d "%~dp0"
start "" /wait "%~dp0dist\AxiLiveWallpaper.exe" --self-test
