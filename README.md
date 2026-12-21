# custom-ajazz

> Controlador abierto y ligero para el **AJAZZ AKP153** (y clones Mirabox), construido por ingeniería inversa del software oficial.

**Estado:** fase 0, investigación. Todavía no hay código.

---

## ¿Qué es el AJAZZ AKP153?

El AKP153 es un "stream dock", un controlador de escritorio parecido al Elgato Stream Deck, fabricado por AJAZZ sobre hardware de **Mirabox**. El modelo equivalente de Mirabox es el HSV293S.

| Característica | Valor conocido | Fuente / confianza |
|---|---|---|
| Teclas con pantalla | 15 (matriz 3 × 5), más una 6.ª columna de 3 posiciones de display | pyajazz, *por verificar* |
| Pantalla física | 854 × 480, una sola pantalla detrás de las teclas | pyajazz |
| Imagen por tecla | JPEG, ~96 px, lados múltiplos de 16, ≤ ~10 kB, sin metadatos EXIF, **rotada 90°** | pyajazz, *por verificar* |
| Logo de arranque | JPEG 480 × 854, ≤ 512 kB | pyajazz |
| Transporte | USB HID, paquetes de **512 bytes** (en mirajazz, "protocol v1") | mirajazz, ajazz-sdk |
| USB VID | `0x5548` (Mirabox v1) / `0x0300` (Mirabox v2) | ajazz-sdk, *falta saber qué VID usa cada variante* |
| USB PID | `0x6674` AKP153 · `0x1010` AKP153E · `0x1020` AKP153R | ajazz-sdk |

### Comandos conocidos por la comunidad

Todas las peticiones empiezan por la cabecera `00 'CRT' 00 00`, seguida de un comando ASCII:

| Comando | Significado (según la comunidad) |
|---|---|
| `DIS` | Inicializar / despertar pantalla |
| `LIG` | Brillo (0–100) |
| `CONNECT` | Keep-alive |
| `CLE` + índice / `0xFF` | Borrar una tecla / todas |
| `CLE\0\0DC` | Apagado |
| `HAN` | Suspender |
| `BAT` | Anuncia una imagen (después llegan los datos en trozos) |
| `STP` | Flush: aplica los cambios |
| `LOG` | Cambia el logo de arranque |
| `ACK\0\0OK` | Respuesta del dispositivo |

En los informes de entrada, el byte 9 lleva el código de tecla o acción. La correspondencia exacta para el AKP153 y la diferencia entre pulsar y soltar **están por verificar**: las fuentes no coinciden.

> ⚠️ Esta tabla se ha sacado de proyectos de terceros. Una de las tareas del proyecto es contrastarla con el binario oficial y con capturas USB reales.

## El software oficial (lo que vamos a analizar)

El instalador `Stream-Dock-AJAZZ-Installer_Windows_global.exe` (v3.10.200.0420, SHA-256 `8e91648f…11abe9`, ~560 MB) va en `vendor/`. **No se versiona**, porque es software propietario; cada colaborador debe descargarlo por su cuenta y extraerlo con `tools/extract_installer.py`. Inventario completo en [docs/installer.md](docs/installer.md).

Primer análisis del instalador:

- **Empaquetado:** bootstrapper de *Advanced Installer* (PE32) con un MSI y un payload de ~559 MB.
- **Interfaz:** Qt 5 (`Qt5Multimedia`, `Qt5WebSockets`, `Qt5WinExtras`) más **QCefView/CEF**, es decir, una interfaz web embebida. Esto explica gran parte del tamaño y del consumo.
- **Acceso al dispositivo:** `SDLibrary1.dll` (v1.0.25.609, **incluye su `.pdb`**), `libusb-1.0.dll` y una referencia a `hidapi`.
- **Plugins:** API compatible con la del Stream Deck (`manifest.json`, `sdpi.css`, `.streamDockProfile`), runtime Node con módulos nativos (`robotjs.node`, `libnut2.node`, `win_audio_capture.node`) y FFmpeg.
- **Otros:** `FirmwareUpgradeTool.exe`, `ScreenCaptureTool.exe`, `SplashScreen.exe` y logs de desarrollo que se olvidaron dentro del instalador (`2025.5.28.log`, …).

Las piezas clave son `SDLibrary1.dll` y su `.pdb` (los símbolos facilitan mucho la ingeniería inversa) y `FirmwareUpgradeTool.exe`. El objetivo **no** es la interfaz Qt/CEF.

## Objetivo

1. **Documentar** el protocolo USB/HID completo del AKP153 en una especificación abierta (`docs/protocol.md`).
2. **Reimplementarlo** en un daemon de bajo consumo. El candidato principal es **Rust**, aún sin confirmar.
3. Ofrecer una alternativa **multiplataforma** (Linux, macOS, Windows) sin CEF, Node ni Qt.

### Fuera de alcance (por ahora)

- Actualizar firmware: el riesgo de dejar el dispositivo inutilizable es alto. Primero solo se documenta.
- Compatibilidad binaria con los plugins oficiales.
- Redistribuir binarios o recursos del fabricante.

## Plan por fases

| Fase | Entregable |
|---|---|
| 0. Investigación ✅ | Este README, el AGENTS.md y una revisión del trabajo previo |
| 1. Extracción ✅ | Desempaquetar el MSI e inventariar binarios, versiones y símbolos |
| 2. Análisis estático 🟡 | `SDLibrary1.dll`: funciones de enumeración, framing, comandos e imágenes |
| 3. Análisis dinámico 🟡 | Capturas USB (Wireshark/USBPcap) del software oficial contrastadas con el análisis estático |
| 4. Especificación | `docs/protocol.md`, con cada campo marcado como *verificado* o *hipótesis* |
| 5. Prototipo | CLI mínima: enumerar, brillo, poner imagen, leer teclas |
| 6. Daemon | Servicio residente con perfiles, acciones y configuración en ficheros |

## Descargas

Los binarios para Linux, macOS y Windows se publican en [Releases](https://github.com/jmpgdev/open-ajazz/releases). Cómo se genera una versión: [docs/releasing.md](docs/releasing.md). Cambios: [CHANGELOG.md](CHANGELOG.md).

## Compilar y usar

Requiere Rust estable (`rustup`). En macOS con el `rustup` de Homebrew, añade `/opt/homebrew/opt/rustup/bin` al `PATH`.

```bash
cargo build --release
cargo test --workspace
```

```bash
./target/release/ajazzd --list                     # ¿se detecta el dispositivo?
./target/release/ajazzd --calibrate                # número en cada tecla, para ajustar tamaño y rotación
./target/release/ajazzd crates/ajazz-daemon/examples/config.toml
```

Compilación para Windows desde macOS (requiere `rustup target add x86_64-pc-windows-gnu` y `brew install mingw-w64`; el enlazador ya está en `.cargo/config.toml`):

```bash
cargo build --release --target x86_64-pc-windows-gnu -p ajazz-daemon
```

Por defecto la configuración se lee de `~/.config/ajazz/config.toml` (en Windows, `%APPDATA%\ajazz\config.toml`; hay un ejemplo en `examples/config-windows.toml`). En Windows hay que cerrar antes la app oficial. El ejemplo comentado está en [crates/ajazz-daemon/examples/config.toml](crates/ajazz-daemon/examples/config.toml). En macOS, los atajos de teclado necesitan permiso de **Accesibilidad** para el terminal o el binario.

| Crate | Función |
|---|---|
| `ajazz-proto` | Codificación del protocolo, sin E/S (probada con paquetes capturados) |
| `ajazz-hid` | Transporte hidapi: un manejador para escribir y otro para leer |
| `ajazz-daemon` (`ajazzd`) | Escenas, páginas, carpetas, acciones, widgets y redibujado incremental |

## Trabajo previo (créditos)

Este proyecto se apoya en el trabajo de la comunidad. Revisaremos sus licencias antes de reutilizar nada:

- [mirajazz](https://docs.rs/crate/mirajazz/latest): crate de Rust (async) para Mirabox/Ajazz, derivado de [elgato-streamdeck](https://github.com/streamduck-org/elgato-streamdeck)
- [opendeck-akp153](https://github.com/4ndv/opendeck-akp153): plugin de OpenDeck para AKP153 / HSV293S
- [ajazz-sdk](https://docs.rs/crate/ajazz-sdk/latest/source/src/protocol/codes.rs): constantes del protocolo y PIDs
- [pyajazz](https://github.com/superdeee/pyajazz): biblioteca en Python (MIT) con notas sobre imágenes y rotación
- [Manual del AKP153](https://manuals.plus/ajazz-nacodex/akp153-desktop-studio-controller-manual)

## Aviso legal

Proyecto independiente, sin relación con AJAZZ ni Mirabox. La ingeniería inversa se hace con fines de **interoperabilidad**. El repositorio no contiene código, binarios ni recursos del fabricante, solo documentación propia y código escrito desde cero.

## Licencia

Doble licencia, a tu elección:

- MIT ([LICENSE-MIT](LICENSE-MIT))
- Apache-2.0 ([LICENSE-APACHE](LICENSE-APACHE))

Salvo que indiques lo contrario, cualquier contribución que envíes para su inclusión en el proyecto se licencia de la misma forma, sin términos adicionales.

La licencia cubre solo el código y la documentación propios del repositorio, no el software ni el firmware de AJAZZ.
