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

## Siguientes pasos

1. Abrir `SDLibrary1.dll` con su `.pdb` (rea, o Ghidra en una VM) y descompilar, en este orden: `addHandshakePack`, `addAdjustBrightnessPack`, `addClearCommand`, `sendPicSizeCommand`, `insertSettings`, `addFinishCommand`, `readDataFromHidDevice` y `getMaxPacket`.
2. Localizar la tabla de modelos (`AKP153`, `AKP153E`, …) y su relación con VID, PID, tamaño de paquete y número de teclas.
3. Documentar los bytes exactos en `docs/protocol.md`.
