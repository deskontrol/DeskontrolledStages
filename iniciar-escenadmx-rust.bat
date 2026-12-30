@echo off
title EscenaDMX - Consola de Escritorio (Rust + egui)
cd /d "%~dp0"

set "BIN=rust\target\release\escenadmx-desktop.exe"
if not exist "%BIN%" (
  where cargo >nul 2>nul
  if errorlevel 1 (
    echo No se encontro Cargo/Rust. Instalalo desde https://rustup.rs
    pause
    exit /b 1
  )
  echo Compilando consola nativa EscenaDMX - Rust + egui...
  cargo build --release --manifest-path rust\Cargo.toml
  if errorlevel 1 (
    echo Error compilando la aplicacion de escritorio Rust.
    pause
    exit /b 1
  )
)

echo Iniciando EscenaDMX...
start "" "%BIN%"
exit /b 0
