# EscenaDMX — Consola de Escritorio Nativa (Rust + egui)

Aplicación de escritorio nativa para Windows, macOS y Linux construida con **Rust**, **`eframe` / `egui`** y un backend embebido en **Tokio / Axum**, inspirada en el flujo de trabajo de grandMA3 y Wolfmix W1. **No requiere Node.js, npm ni navegador** para operar la consola local.

## Qué incluye la interfaz de escritorio (`src/ui/`)

- **Estética de consola grandMA3** (`theme.rs`): paleta grafito oscuro con acentos semánticos (ámbar, cian, verde, rojo, púrpura) y refresco fluido de 60 Hz cuando hay efectos o fades activos (4 Hz en reposo).
- **Controles hardware pintados por GPU** (`widgets.rs`):
  - **Faders verticales MA3** (`ma3_vslider`) con barra luminosa, marcas de calibración, **Shift + arrastre** para ajuste fino y **doble clic** para reiniciar.
  - **Encoders rotatorios Wolfmix W1** (`rotary_knob`) con arco de valor, ajuste fino con Shift y doble clic para reiniciar.
  - **Botones Flash momentáneos** (`flash_button`) de pulsar y mantener.
- **Escenario 2D interactivo en vivo** (`stage_plot.rs`): conos de luz volumétricos, halos en suelo, seguimiento Pan/Tilt en tiempo real, panel derecho redimensionable/plegable, **modo Edición** para arrastrar focos y puntos de puntería, y **ventana independiente multimonitor** (`Stage ↗`).
- **Vista de Escenas** (`scenes_view.rs`): cuadrícula con filtros (`Todas`, `Completas`, `Intensidad`, `Color`, `Posición`, `Óptica`, `Solo FX`), fades suaves a 60 Hz y modal para guardar escenas personalizadas con selección de parámetros.
- **Mixer Manual** (`manual_view.rs`): faders verticales por foco (`DIM`, `R`, `G`, `B`, `UV`, `SH`, `MC`, `MS` + canales GDTF extendidos), selector RGB y muestras teatrales rápidas.
- **Wolfmix W1 FX Studio** (`fx_view.rs`): racks *BEAM*, *COLOR*, *MOVE* y *OPTICS*, visualizador en vivo pintado por GPU (osciloscopio, trayectoria XY y gradiente de color), 4 encoders principales + `FLICK` / `SHIFT` / `FAN`, *Order*, *Linking*, paleta de hasta 16 colores y secuenciador interactivo de 16 pasos.
- **CueLists y Faders MA3** (`cues_view.rs`): modo de mezcla global (`HTP Dim + LTP Resto`, `LTP Estricto`, `Exclusivo`), transporte `BACK` / `GO` / `PAUSE` / `OFF`, tabla editable de cues y wing de faders asignables con botón `FLASH`.
- **Configuración, Patch y DMX 512** (`settings_view.rs`): ajuste Art-Net 4 UDP, **matriz heatmap DMX 512 (32×16)** con tooltips por canal, URLs de sincronización Wi-Fi LAN con botón copiar, tabla de patch editable y gestión de proyectos `.edmx.json`.

## Atajos de teclado

| Tecla | Acción |
| --- | --- |
| `F1` – `F5` | Cambiar de pestaña (`Escenas`, `Manual`, `FX`, `Cues / MA3`, `Patch / Art-Net`) |
| `1` – `9` | Disparar la escena con ese atajo |
| `Espacio` | Activar / desactivar **Blackout** |
| `G` / `B` | **GO** / **BACK** en la CueList activa |
| `T` | **TAP BPM** |
| `F11` | Alternar **pantalla completa** |

## Motor backend embebido (`src/`)

- **Art-Net 4 UDP nativo** (`dmx.rs`): paquetes `ArtDmx` (`OpCode 0x5000`, `ProtVer 14`) y empaquetado de 512 canales respetando perfiles GDTF.
- **Motor Wolfmix W1 FX** (`fx_engine.rs`) y **mezclador 30 Hz** (`mixer.rs`).
- **Persistencia atómica** (`state.rs`): `escenadmx-state.json` y proyectos `.edmx.json` en `projects/`, con volcado garantizado al cerrar la ventana.
- **Proxy GDTF Share + parser `.gdtf` nativo** (`gdtf.rs`).
- **Servidor HTTP/WebSocket `/ws` embebido** (`api.rs`, `ws.rs`): expone la API y sincronización en tiempo real por Wi-Fi/LAN para clientes externos usando el mismo estado en memoria (la aplicación es 100% Rust + egui, sin Node.js ni Vite).

## Compilar y ejecutar

1. Instala Rust desde `https://rustup.rs`.
2. Desde `rust/`:
   ```bash
   cargo test
   cargo build --release
   cargo run --release
   ```
   En Windows también puedes ejecutar directamente `iniciar-escenadmx-rust.bat` (no necesita Node.js ni Vite).

### Modo servidor sin ventana (`--headless`)

```bash
cargo run --release -- --headless
```

## Variables de entorno opcionales

- `PORT`: puerto HTTP/WebSocket para sincronización Wi-Fi (por defecto `3000`).
- `GDTF_SHARE_USER` / `GDTF_SHARE_PASS`: inicio de sesión opcional en GDTF Share al arrancar.
- `RUST_LOG`: nivel de logs (por defecto `escenadmx_desktop=info,tower_http=warn`).
