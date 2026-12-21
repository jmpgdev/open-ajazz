# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/). El proyecto sigue [SemVer](https://semver.org/lang/es/); mientras la versión sea `0.x`, puede haber cambios incompatibles entre versiones menores.

## [Sin publicar]

## [0.1.0] - 2026-12-21

Primera versión de prueba de `ajazzd`. Aún **no está verificada en el dispositivo**: el tamaño y la orientación de las imágenes se ajustan con `ajazzd --calibrate`.

### Añadido

- `ajazz-proto`: codificación del protocolo HID del AKP153E (V3), sin E/S y con tests sobre paquetes reales capturados.
- `ajazz-hid`: transporte hidapi con manejadores separados de lectura y escritura.
- `ajazzd`:
  - Escenas, páginas, carpetas y cambio de escena o de página, configurados en TOML.
  - Acciones: atajos, secuencias de atajos, texto, multimedia, abrir web, archivo o aplicación, cerrar aplicación, brillo, dormir, secuencias, carrusel, alternar y reproducir sonido.
  - Widgets: reloj, hora mundial, fecha, cronómetro, cuenta atrás, nota e indicador de página.
  - Redibujado incremental (solo se reenvían las teclas que cambian), keep-alive y reconexión automática.
  - `--list`, `--check` y `--calibrate`.
- Binarios para Linux x86_64, macOS (Apple Silicon e Intel) y Windows x86_64.

### Conocido

- La acción **Dormir** usa el comando `HAN`, que todavía no se ha verificado con una captura.
- Aún sin cambio automático de escena por aplicación, tiempo, ratón, contraseñas ni OBS.
