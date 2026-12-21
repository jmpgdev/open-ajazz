# SDLibrary1.dll: mapa de la API

> Binario: `SDLibrary1.dll` (x86-64, 3.7 MB, SHA-256 `bb9b3df91d34dc4f…`), con `SDLibrary1.pdb`.
> Fuente: nombres de los símbolos C++ exportados (**verificado (estático)**, solo los nombres). Lo que hace cada método es una *hipótesis* deducida de su nombre hasta que se descompile.

## Clases

| Clase | Papel aparente |
|---|---|
| `SDController` | Singleton: lista de dispositivos conectados, conexión/desconexión y llaves en el llavero del sistema |
| `SDDevice` | **Dispositivo HID**: construye y envía los comandos del protocolo |
| `SDGeneralDevice` | Envoltorio genérico de hidapi: abrir/cerrar, VID, PID, serie, report ID, feature/input reports |
| `SDGeneralReadThread` / `SDGeneralWriteThread` | Hilos de lectura y escritura HID (`setMaxPacket`, `setMaxOutputPacket`, `setMaxFeaturePacket`, `setDeviceReportID`) |
| `SDDeviceWinUSB` / `SDWinUSB` | Transporte alternativo por **WinUSB, endpoints bulk** (`readFromBulkEndpoint`, `writeToBulkEndpoint`) |
| `DataFormatConversion` | `QImageToQByteArray(QImage, formato, calidad, …)`: codificación de imágenes |
| `SDGIFTool`, `ImageProcessingThread` | GIF y procesado de imágenes |
| `SDTcpServer`, `SDWebsocketServer` | Servidor de plugins (API WebSocket, al estilo del Stream Deck) |

## `SDDevice`: comandos (candidatos a funciones del protocolo)

Agrupados por la función que sugiere su nombre. El siguiente paso es descompilar cada uno para obtener los bytes exactos.

| Grupo | Métodos | Comando de la comunidad que podría corresponder |
|---|---|---|
| Conexión | `addHandshakePack`, `sendHandshakePack`, `sendDisconnectCommand` | `DIS`, `CLE\0\0DC` |
| Keep-alive | `addHeartbeatPack`, `sendHeartbeatPack`, `setHeartbeatEnable`, `isHeartbeatEnable` | `CONNECT` |
| Brillo | `addAdjustBrightnessPack`, `sendAdjustBrightnessPack`, `increaseBrightness`, `decreaseBrightness`, `setDefaultBrightness`, `getCurrentBrightness` | `LIG` |
| Pantalla / sueño | `addScreenOffPack`, `sendScreenOffPack`, `addWakeUpScreenPack`, `sendWakeUpScreenPack`, `setScreenOffTime`, `isDeviceSleeping`, `setInterceptKeyEventsDuringSleepEnable` | `HAN` |
| Borrado | `addClearCommand`, `sendClearCommand`, `addClearAllCommand`, `sendClearAllCommand` | `CLE` + índice / `0xFF` |
| Imágenes | `sendPicSizeCommand`, `sendSettingsPackHead`, `insertSettings(QList<ImageStruct>)`, `sendTransparentBackground`, `sendGIFToJPGInfo` | `BAT` |
| Confirmar | `addFinishCommand`, `getUploadFinishedCommand` | `STP` |
| Logo | `sendLogoSizeCommand`, `updateUploadLogoState`, `setSupportDisplayLogoAfterUpload` | `LOG` |
| Pantalla secundaria | `sendSecondaryScreenPicInfo`, `getSecondaryScreenPicInfo` | ? (¿modelos con franja táctil?) |
| Orientación | `sendChangeDirectionCommand` | ? (¿rotación de la imagen?) |
| Firmware | `sendGetHardwareFirmwareVersion`, `getHardwareFirmwareVersion`, `getFirmwareVersion`, `setSupportGetDeviceVersion` | feature report `0x01` |
| Otros | `addQUCMDCommand`, `sendQUCMDCommand`, `addModeChangedCommand`, `addKeyboardDownCommand`, `addKeyboardUpCommand`, `addLampControlCommand`, `setIsLampControlDevice` | ? (`QUCMD`, iluminación y modo teclado: probablemente otros modelos) |
| Compatibilidad | `isOld293Version`, `isUnsupportedDevice`, `getMaxPacket`, `setMaxPacketSubtractLenght` | Diferencias de versión de protocolo / tamaño de paquete |
| Entrada | `readDataFromHidDevice`, `sigReadData`, `sigHandleKeyEvents`, `sigOnDeviceWakeUp` | Informe de entrada (byte 9 = tecla) |

La lista completa de los 335 símbolos de estas clases se genera en `work/<fecha>-extract/sdlibrary1_methods.txt` (no versionado).

## Funciones ya analizadas (2026-12-21, Ghidra 12.1.4 vía rea)

| Dirección | Función | Resultado |
|---|---|---|
| `0x180018280` | `addHandshakePack` | `HAN` en 0–2, sin `CRT` |
| `0x1800183f0` | `addHeartbeatPack` | `CRT` + `CONNECT` |
| `0x180017a60` | `addAdjustBrightnessPack` | `CRT` + `LIG`, valor en 10 |
| `0x180017e30` | `addClearCommand` | `CRT` + `CLE`, tecla en 11 |
| `0x180017c80` | `addClearAllCommand` | `CRT` + `CLE` + `FF` |
| `0x180017ff0` | `addFinishCommand` | `CRT` + `STP` |
| `0x180019e60` / `0x18001a060` | `addScreenOffPack` / `addWakeUpScreenPack` | `CRT` + `HAN` / `CRT` + `DIS` |
| `0x180023c20` | `sendPicSizeCommand` | `CRT` + `BAT`, tamaño u16 BE, tecla |
| `0x180024ca0` | `sendSettingsPackHead` | `CRT` + `ICO`/`DEV` (otros modelos) |
| `0x1800210b0` | `readDataFromHidDevice` | Parser de entrada (tecla en 9, estado en 10) |
| `0x1800267c0` | `writeDataToHidDevice` | Troceado en bloques de `maxPacket` + report ID |
| `0x18003ee70` | `FUN_18003ee70` (sin símbolo) | Lista blanca de modelos por cadena de producto |
| `0x18001dd00` | `SDDevice::getQUCMDCommand` | `CRT..QUCMD` + 5 parámetros en los bytes 10–14 |
| `0x180019b60` | `SDDevice::addQUCMDCommand` | Encola el anterior (slot Qt, se invoca desde `qt_static_metacall` @ `0x18014c4ad`) |
| `0x180023f50` | `SDDevice::sendQUCMDCommand` | Envío inmediato (slot Qt, `0x18014c5e3`) |

El resultado está consolidado en [../protocol.md](../protocol.md).

Nota: Ghidra no llegó a cargar `SDLibrary1.pdb` ("load state unknown"). Los nombres vienen de las exportaciones de la DLL, así que las funciones internas aparecen como `FUN_…`.

## Siguientes pasos

1. Abrir `SDLibrary1.dll` con su `.pdb` (rea, o Ghidra en una VM) y descompilar, en este orden: `addHandshakePack`, `addAdjustBrightnessPack`, `addClearCommand`, `sendPicSizeCommand`, `insertSettings`, `addFinishCommand`, `readDataFromHidDevice` y `getMaxPacket`.
2. Localizar la tabla de modelos (`AKP153`, `AKP153E`, …) y su relación con VID, PID, tamaño de paquete y número de teclas.
3. Documentar los bytes exactos en `docs/protocol.md`.

## Versión instalada (3.10.195)

- `SDLibrary1.dll` instalada: misma `FileVersion` 1.0.25.0609, pero otra compilación (SHA-256 `85e572c63743966b…`, PDB GUID `4734c666-…`, age 8). Ambas exportan los mismos métodos `add*/send*/get*` de `SDDevice`.
- `getQUCMDCommand` @ `0x18001de80`, `addQUCMDCommand` @ `0x180019d70` y `sendQUCMDCommand` @ `0x180024190`: el código es idéntico al de la versión del instalador, con las direcciones desplazadas.

