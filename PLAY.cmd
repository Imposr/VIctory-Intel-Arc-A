@echo off
rem Step 3: starts the title on an Intel Arc card (the launcher detects the card's VRAM). Drag
rem game_scarlett_master.exe onto this file the first time, or run it and paste the path when asked.
call "%~dp0find-game.cmd" %1 || exit /b 1
call "%~dp0launch_arc_a580.cmd" "%GAME%"
