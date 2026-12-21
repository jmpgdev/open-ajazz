# Protocolo USB HID del AJAZZ AKP153

> Especificación propia y fuente de verdad del driver. Fecha: 2026-12-21.
> Binario de referencia: `SDLibrary1.dll` v1.0.25.609 (SHA-256 `bb9b3df9…`), del instalador v3.10.200.0420.

**Estados:** `captura` = observado en tráfico real (Frida sobre el software oficial) · `estático` = leído en el binario (ensamblado o descompilado) · `patrón` = deducido por analogía con funciones verificadas · `comunidad` = solo lo afirman terceros · `hipótesis`.

## 0. Unidad de referencia (captura, 2026-12-21)

| Dato | Valor |
|---|---|
| VID / PID | **`0x0300` / `0x3010`** (interfaz `MI_00`) |
| Cadena de producto | `HOTSPOTEKUSB HID DEMO` (genérica de Mirabox/HotSpot) |
| Modelo (según la app) | **AKP153E**, firmware **`V3.AKP153E.01.002`** (UI) |
| Pantalla | **854 × 480** (UI: "Replace the boot logo") |
| Software | "Stream Dock AJAZZ Global" 3.10.195.0902 instalado (su `SDLibrary1.dll` difiere del del instalador analizado, 3.10.200.0420) |
| Salida (host → disp.) | 1 B de report ID `0x00` + **1024 B** |
| Entrada (disp. → host) | **512 B** |
| Botones | 15 con pantalla (3 × 5) + franja vertical a la derecha, sin botón |

> Esta unidad **no** es el AKP153 original (`0x5548/0x6674`, paquetes de 512 B). El driver debe tratar el tamaño de paquete como parámetro de cada modelo.

## 1. Transporte

| Dato | Valor | Estado |
|---|---|---|
| Biblioteca del fabricante | hidapi (`hid_read_timeout`, `hid_write`, `hid_error`) | estático |
| Tamaño útil de paquete (`maxPacket`) | 512 B en el AKP153; el código exige ≥ 64 | estático (mínimo) / comunidad (512) |
| Trama de salida | `[report_id] + maxPacket bytes` (513 B en total) | estático |
| Report ID | Campo del dispositivo (`this+0xa8`); se espera `0x00` | estático (campo) / hipótesis (valor) |
| Lectura | `hid_read_timeout(…, maxPacket+1, 3000 ms)` | estático |
| VID/PID | `0x5548` / `0x6674` (AKP153), `0x1010` (E), `0x1020` (R) | comunidad |
| Identificación del modelo | Por **cadena de producto USB**: `AKP153`, `AKP153E`, `AKP153R`… (lista blanca de 121 nombres en `FUN_18003ee70`) | estático |

En el resto del documento, los **offsets se cuentan sin el report ID**: el byte 0 es el primero después del report ID, así que en el cable cada offset es +1.

### Troceado

Todo mensaje se divide en bloques de `maxPacket` bytes. El último bloque se rellena con `0x00`, y cada bloque sale como una escritura HID independiente precedida del report ID (`SDDevice::writeDataToHidDevice`). **Estado: estático.**

## 2. Comandos (host → dispositivo)

Formato general: un búfer de `maxPacket` bytes a cero, con la cabecera `43 52 54` (`"CRT"`) en los bytes 0–2, los bytes 3–4 a `00` y el verbo ASCII a partir del byte 5.

```
off: 0  1  2  3  4  5  6  7  8  9  10 11 12 13 …
     C  R  T  00 00 V  V  V  .. .. ..  ..  ..  ..
```

| Comando | Bytes (offset: valor) | Función origen | Estado |
|---|---|---|---|
| **Handshake** | 0–2 `HAN`, **sin `CRT`** (todos los modelos salvo `StreamDock[296]`) | `addHandshakePack` | estático |
| **Despertar pantalla** | `CRT` · 5–7 `DIS` · (10 `01` solo en el modelo "LMA") | `addWakeUpScreenPack` | estático (verbo) / patrón (offsets) |
| **Apagar pantalla** | `CRT` · 5–7 `HAN` · (10 `01` solo en el modelo "LMA") | `addScreenOffPack` | estático |
| **Keep-alive** | `CRT` · 5–11 `CONNECT` | `addHeartbeatPack` | estático (letras) / patrón (offsets) |
| **Brillo** | `CRT` · 5–7 `LIG` · **10** = 0–100 (se recorta a ese rango) | `addAdjustBrightnessPack` | estático |
| **Borrar tecla** | `CRT` · 5–7 `CLE` · **11** = índice de tecla | `addClearCommand` | estático |
| **Borrar todo** | `CRT` · 5–7 `CLE` · 11 = `FF` | `addClearAllCommand` | estático (valor) / patrón (offset) |
| **Anunciar imagen** | `CRT` · 5–7 `BAT` · 10–11 = tamaño del JPEG (u16 **big-endian**) · **12** = índice de tecla | `sendPicSizeCommand` | estático |
| **Confirmar (flush)** | `CRT` · 5–7 `STP` (los modelos 321D, H3 y 0108D añaden 9 = `21/22/23`) | `addFinishCommand` | estático |
| Desconectar | `sendDisconnectCommand` | — | pendiente |
| Logo | `sendLogoSizeCommand` (`LOG`, según la comunidad) | — | pendiente |
| Imagen de fondo / icono | `CRT` · `ICO` / `DEV` · u16 BE de tamaño · página · tecla | `sendSettingsPackHead` | estático (otros modelos; posiblemente no aplica al AKP153) |

> Nota sobre `sendPicSizeCommand` y `sendSettingsPackHead`: construyen el búfer con el report ID en la posición 0 (`maxPacket+1` bytes) y lo escriben directamente, sin pasar por la cola. Por eso en el ensamblado aparecen offsets +1 respecto a esta tabla (`BAT` en 6–8, tamaño en 11–12, tecla en 13). El log interno del fabricante lo confirma: *«enviar tamaño de los datos del icono — n.º de tecla, tamaño, byte alto, byte bajo»*.

### 2.1 `QUCMD` (estático + captura)

- `SDDevice::getQUCMDCommand(u8 a, u8 b, u8 c, u8 d, u8 e)` (`0x18001dd00`, SDLibrary1 v1.0.25.609) construye `CRT\0\0QUCMD` y coloca los 5 parámetros en los **bytes 10–14**. Mensaje de log: «发送 QUCMD 命令» («enviar comando QUCMD»). Solo se invoca desde la metallamada Qt (`qt_static_metacall`), es decir, es un *slot* que la aplicación dispara por señal (**estático**).
- En la captura hay **6** bytes no nulos tras `QUCMD` (`11 11 00 11 00 11`, bytes 10–15) (**captura**). La `SDLibrary1.dll` **instalada** (misma versión 1.0.25.0609, otra compilación, SHA-256 `85e572c6…`) construye el comando exactamente igual, con **5** parámetros en 10–14 (`0x18001de80`) (**estático**). El byte 15 lo pone otro emisor: probablemente el ejecutable principal instalado, que no está analizado (*hipótesis*).
- El ejecutable principal también monta a mano `CRT\0\0QUCMD` con **un solo byte** (byte 10 = booleano) en el código de ajustes de LED, junto a «Led Switch» y `DeviceLedOn/%1` (`0x1400270e0`). Esa vía es para modelos con tira RGB, no para el AKP153E (**estático**).
- **Significado de cada byte: pendiente.** Hipótesis: banderas de configuración del dispositivo (`0x11` = activado, `0x00` = desactivado).
- **Para el driver:** repetir exactamente `11 11 00 11 00 11` en el arranque, como hace el software oficial. Probar a omitirlo o a cambiar valores solo con aprobación explícita y documentándolo antes (regla 4).

### Secuencia para poner una imagen en una tecla (estático + patrón)

1. `CRT BAT` con el tamaño N del JPEG y el índice de la tecla.
2. Los N bytes del JPEG, troceados en bloques de `maxPacket` y rellenando el último con ceros.
3. `CRT STP` para aplicar los cambios (puede agrupar varias imágenes).

Pendiente: si hay que esperar un `ACK` entre los pasos y cuál es el formato exacto del JPEG. Según la comunidad: unos 96 px, rotado 90° y sin EXIF.

### Secuencia de arranque observada (captura)

Al abrir el dispositivo (`hid_open_path`), el software envía, sin esperar respuestas:

1. `CRT..DIS`
2. `CRT..LIG` + `19` (brillo 25)
3. **`CRT..QUCMD` + `11 11 00 11 00 11`** (bytes 5–9 = `QUCMD`, 10–15 = parámetros; ver §2.1)
4. `CRT..LIG` + `19`
5. `CRT..CLE` + `FF`
6. 18 × (`CRT..BAT` + tamaño + tecla, y el JPEG en trozos), en orden 13,10,7,4,1,14,11,8,5,2,15,12,9,6,3,16,17,18
7. **Un único `CRT..STP`** para las 18 imágenes

En esta versión **no se ve el handshake `HAN` suelto**. Después, `CRT..CONNECT` cada **10 s** como keep-alive. Las teclas animadas se refrescan con `BAT`+JPEG+`STP` por cada fotograma (hasta ~30 fps por tecla).

## 3. Mensajes de entrada (dispositivo → host)

### Mapa de teclas (captura)

Vista frontal; el índice es el byte 9 del evento:

```
┌────┬────┬────┬────┬────┐ ┌──┐
│ 13 │ 10 │  7 │  4 │  1 │ │16│
├────┼────┼────┼────┼────┤ ├──┤
│ 14 │ 11 │  8 │  5 │  2 │ │17│   16–18: franja vertical (solo imagen, sin botón)
├────┼────┼────┼────┼────┤ ├──┤
│ 15 │ 12 │  9 │  6 │  3 │ │18│
└────┴────┴────┴────┴────┘ └──┘
```

Los índices van **por columnas, de derecha a izquierda y de arriba abajo**. Se verificaron 12 de las 15 teclas; las otras 3 (10, 15 y 3) encajan con el patrón. Los índices de imagen (`BAT`) coinciden con los de evento.

- Byte 10: **`01` = pulsar, `00` = soltar** (captura). Al mantener pulsada una tecla no llegan eventos repetidos: solo se recibe la liberación al soltar.
- `hid_read_timeout` devuelve `-1` de forma intermitente y se pierde algún evento. El software lo tolera (lo trata como `ERROR_IO_PENDING` y reintenta). El driver debe tolerarlo también.

`SDDevice::readDataFromHidDevice` los distingue por su prefijo (offsets sin report ID):

| Prefijo | Significado | Campos | Estado |
|---|---|---|---|
| `ACK\0\0OK\0\0` + datos | **Evento de tecla** (caso por defecto) | **9 = tecla**, **10 = estado** → `sigHandleKeyEvents(tecla, estado)` | estático |
| `ACK\0\0OK…`, byte 9 = `00` | Confirmación sin tecla | — | estático |
| `ACK\0\0TF` | Capacidad o crédito del búfer de escritura | 9–13 combinados en base 100 y desplazados `<< 20` | estático (hipótesis sobre el significado) |
| `ACK\0\0CB\0\0OK` | Confirmación de una operación (¿logo?) | — | estático |
| `CRT\0\0MOD` | Cambio de modo | 10 = modo → `sigGetModeCmd` | estático |
| `HANLDER` | Evento de "handler" (sic) | — | estático (sin interpretar) |
| `error` | Error del dispositivo | — | estático |
| Prefijo de versión de firmware | Solo en `StreamDock[293]` con un serial concreto | — | no aplica |

Además:

- Cualquier entrada mientras el dispositivo está dormido genera `sigOnDeviceWakeUp`. El evento de tecla **no se propaga** (coincide con lo que dice pyajazz).
- Hay modelos con su propio parser (`StreamDock-300`, `XF-A3501`, `StreamDock[295]`) que no afectan al AKP153.
- Pendiente: qué valores de "estado" corresponden a pulsar y a soltar, y la correspondencia entre índice de tecla y posición física.

## 4. Preguntas abiertas

- [ ] De dónde sale `maxPacket` (¿`OutputReportByteLength - 1` de las capacidades HID?).
- [ ] Bytes exactos de `sendDisconnectCommand`, `sendLogoSizeCommand`, `sendChangeDirectionCommand`, `addQUCMDCommand` y `getHardwareFirmwareVersion` (feature report).
- [ ] Valores de pulsar y soltar en el byte 10 y mapa de índices de tecla.
- [ ] Control de flujo: ¿cuándo espera el software un `ACK` (QWaitCondition en `this+0xd8`)?
- [x] Verificado con captura (Frida): trama, `BAT`/`STP`, `CLE FF`, `LIG`, `DIS`, `CONNECT`, eventos de tecla, VID/PID.
- [ ] Significado de cada byte de `QUCMD` (estructura conocida, §2.1) y su emisor en la versión instalada.
- [ ] Flujo de apagado y encendido de pantalla (`HAN`/`DIS`) y de cierre del software.
- [ ] Confirmar las teclas 3, 10 y 15 en una captura sin pérdidas.

> **Lección aprendida:** enganchar `hid_write` con Frida mientras hay animaciones (~300 escrituras/s) frena el hilo de escritura y **cuelga el firmware**, que pasa a "Dispositivo USB desconocido" hasta que se desenchufa. Para ver el tráfico de salida conviene una captura pasiva (USBPcap) o quitar antes las teclas animadas.
