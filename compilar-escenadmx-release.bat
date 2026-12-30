@echo off
title EscenaDMX - Compilar y Ejecutar Release (Rust + egui)
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
  echo No se encontro Cargo/Rust. Instalalo desde https://rustup.rs
  pause
  exit /b 1
)

echo Ejecutando tests...
cargo test --manifest-path rust\Cargo.toml
if errorlevel 1 (
  echo Los tests han fallado. Revisa los errores antes de generar la version final.
  pause
  exit /b 1
)

echo Compilando version final optimizada (release)...
cargo build --release --manifest-path rust\Cargo.toml
if errorlevel 1 (
  echo Error compilando la version release de Rust.
  pause
  exit /b 1
)

set "BIN=rust\target\release\escenadmx-desktop.exe"
if exist "%BIN%" (
  echo Iniciando version release...
  start "" "%BIN%"
) else (
  echo No se encontro el ejecutable generado en %BIN%.
  pause
  exit /b 1
)

exit /b 0
