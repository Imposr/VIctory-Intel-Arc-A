@echo off
rem Step 1: downloads the Microsoft and Intel runtime DLLs from their official sources (checked by SHA-256):
rem Agility SDK 1.620.2 -> D3D12\, DXC 1.9.2609 -> repository root, XeSS SDK 2.1.1 -> xess\.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\get-runtime.ps1"
pause
