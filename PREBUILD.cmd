@echo off
rem Step 2 (once, and again after an update): builds every shader ahead of time so the title does not stall to
rem compile them in the world. Takes a while (about 20 minutes on an Arc A750); it resumes where it stopped.
rem Drag game_scarlett_master.exe onto this file the first time; the path is remembered in game-path.txt.
call "%~dp0find-game.cmd" %1 || exit /b 1
set "VICTORY_NO_PAUSE=1"
call "%~dp0launch_arc_a580.cmd" --prebuild-all "%GAME%"
pause
