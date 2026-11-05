@echo off
title CipherVeil Desktop Application
cd /d "%~dp0"

if not exist "frontend\node_modules\" (
    echo [CipherVeil] Initializing and installing dependencies...
    call npm --prefix frontend install
    if errorlevel 1 (
        echo [CipherVeil] Error installing dependencies.
        pause
        exit /b %errorlevel%
    )
)

echo [CipherVeil] Starting Tauri desktop application...
call npx --prefix frontend tauri dev

if errorlevel 1 (
    echo [CipherVeil] Application stopped with error.
    pause
)
