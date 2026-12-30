@echo off
title EscenaDMX - Desarrollo (Rust + egui)
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
  echo No se encontro Cargo/Rust. Instalalo desde https://rustup.rs
  pause
  exit /b 1
)

echo Compilando y ejecutando EscenaDMX en modo desarrollo...
cargo run --manifest-path rust\Cargo.toml
if errorlevel 1 (
  echo Error ejecutando la aplicacion de escritorio Rust.
  pause
  exit /b 1
)

exit /b 0
