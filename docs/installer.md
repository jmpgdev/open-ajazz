# Inventario del instalador oficial

> Fase 1, extracción. Fecha: 2026-12-21. Todo lo que aparece aquí es **verificado (estático)**, salvo lo que se indique.

## Fichero analizado

| Campo | Valor |
|---|---|
| Nombre | `Stream-Dock-AJAZZ-Installer_Windows_global.exe` |
| SHA-256 | `8e91648f6498bfe4212af753cc1661e15e92115192a5d09675a60ab56211abe9` |
| Tipo | PE32 (i386), bootstrapper de **Advanced Installer 15.2**, firmado (Authenticode) |
| Producto | "Stream Dock AJAZZ Global" **v3.10.200.0420**, autor del MSI: *HotSpot* (Mirabox) |
| GUID del paquete | `{BF42AEFA-3D4A-48E0-BF2F-6987CEBE133E}` |

## Cómo se extrae

El overlay del PE contiene los ficheros embebidos uno detrás de otro y termina en una tabla con la marca `ADVINSTSFX`. Los **primeros 0x200 bytes de cada fichero están ofuscados con XOR 0xFF**.

| Fichero embebido | Offset en el `.exe` | Tamaño |
|---|---|---|
| `Stream-Dock-AJAZZ-Installer_Windows_global.msi` | `0x456800` | 3 342 848 B |
| `Stream-Dock-AJAZZ-Installer_Windows_global1.cab` | `0x786a00` | 553 011 377 B (2933 ficheros, MSZIP) |
| `…global.ini` y varias DLL auxiliares del bootstrapper | — | (sin interés) |

```bash
python3 -I tools/extract_installer.py vendor/Stream-Dock-AJAZZ-Installer_Windows_global.exe work/<fecha>-extract
7zz x -owork/<fecha>-extract/files work/<fecha>-extract/installer1.cab
```

Los nombres de fichero dentro del CAB son las claves de la tabla `File` del MSI: a veces llevan sufijos `_1`, `_2`… y no conservan la estructura de carpetas. Para reconstruir las rutas hay que leer las tablas `File`, `Component` y `Directory` del MSI (pendiente; requiere `msitools` u `olefile`).

## Binarios relevantes (todos x86-64)

| Fichero | Tamaño | SHA-256 (16 primeros) | Símbolos | Papel |
|---|---|---|---|---|
| `SDLibrary1.dll` | 3.7 MB | `bb9b3df91d34dc4f` | **`SDLibrary1.pdb` (14.6 MB)** | **Protocolo del dispositivo.** Prioridad 1 |
| `StreamDockAJAZZ.exe` | 53 MB | `578c1c2a3d4abfe7` | **`StreamDockAJAZZ.pdb` (75 MB)**, además de `.lib` y `.exp` | Aplicación principal (Qt 5.15.2) |
| `FirmwareUpgradeTool.exe` | 1.8 MB | `2862f1d1262762bf` | no | Actualización de firmware. **Solo análisis estático** |
| `libusb1.0.dll` | 183 KB | `c0cdb9410aba57ec` | no | libusb 1.0.27 (biblioteca estándar) |
| `Watcher.exe` | 66 KB | `b3e5edaa5278eb2f` | no | Consola; probablemente vigila el proceso principal (*hipótesis*) |
| `app.exe` | 38 MB | `33800c1a42a768b4` | no | Consola; probablemente el runtime de Node de los plugins (*hipótesis*) |
| `node20.exe` | — | — | no | Runtime de Node 20 de los plugins |
| `SplashScreen.exe`, `ScreenCaptureTool.exe`, `streamdockSwitchAudio.exe`, `clipboard_*.exe` | — | — | no | Utilidades que no afectan al protocolo |
| `QCefView.pdb`, `CefViewWing.pdb`, `win_audio_capture.pdb` | — | — | sí | Interfaz CEF y captura de audio (fuera de alcance) |

Otros ficheros:

- `hidapi.txt`: licencia de hidapi (Alan Ott, Signal 11). Confirma que el acceso HID se hace con **hidapi**.
- `StreamDock.txt`: declara Qt 5.15.2 y enlaza el código fuente de Qt que publica Mirabox.
- `debug.log`: log de CEF/Chromium (errores de GPU). No contiene nada del protocolo.
- Cientos de `*.streamDockProfile`, `manifest.json`, `index.js`, PNG, GIF, etc.: perfiles y plugins por defecto.

## Modelos que reconoce el software

Encontrados como cadenas en `SDLibrary1.dll` y `StreamDockAJAZZ.exe` (**verificado (estático)**; falta asociarlos a VID/PID):

`AKP153`, `AKP153E`, `AKP153R`, `AKP153EV3`, `293S`, `293S-R`, `293SV3`, `INTCOMEX293SV3`, `HSV293-ARA`, `HSV293S-ARA`, `HSV293_O`, `HSV298_BE`.

`SDLibrary1` extrae el VID y el PID del *instance ID* de Windows con la regex `VID_([0-9A-Fa-f]{4})&PID_([0-9A-Fa-f]{4})`.

## Conclusiones de la fase 1

- Lo que hay que analizar es **`SDLibrary1.dll` junto con su `.pdb`**: contiene las clases `SDDevice`, `SDGeneralDevice`, `SDDeviceWinUSB` y otras, con nombres de métodos que describen el protocolo. Mapa en [analysis/SDLibrary1.md](analysis/SDLibrary1.md).
- Hay **dos transportes**: HID (hidapi), usado por el AKP153 según la comunidad, y **WinUSB/bulk** (`SDDeviceWinUSB`), usado por otros modelos (*hipótesis*: los v3).
- La interfaz (Qt + CEF + Node) ocupa más del 90 % del instalador y no hace falta para el driver.
