# Capturas USB pasivas (USBPcap)

Las capturas con Frida enganchadas a `hid_write` cuelgan el firmware cuando hay animaciones. Para el tráfico de salida usamos **USBPcap**, que es pasivo: no inyecta nada en el software oficial. Las capturas (`.pcapng`) van a `work/captures/` y **no se versionan**. Aquí solo se describe el procedimiento y, en `../protocol.md`, los resultados.

## Preparación (Windows, una vez)

1. Instalar **Wireshark** marcando el componente **USBPcap** y reiniciar.
2. Averiguar en qué controlador está el AJAZZ: en Wireshark aparecen interfaces `USBPcap1`, `USBPcap2`… Hay que elegir la que muestre tráfico al pulsar una tecla.

## Sesión de captura

1. En el software oficial, dejar una escena **sin animaciones** (para que el log no se llene de JPEG).
2. Empezar a capturar en la interfaz `USBPcapN`.
3. Hacer las acciones de una en una, con **~5 s de pausa** entre ellas, y apuntar la hora de cada una:
   1. Brillo: 0 → 50 → 100 → 25 (deslizador de *Device*).
   2. Pulsar una tecla con la acción **devsleep** (se apaga la pantalla) y despertarla pulsando otra tecla.
   3. Cambiar de escena (redibujado completo).
   4. Cerrar el software oficial (secuencia de desconexión).
   5. Volver a abrirlo (secuencia de arranque completa, incluido `QUCMD`).
4. Parar y guardar como `.pcapng`.

**No pulsar:** "Replace the boot logo", "Check for updates", "Reset device" ni nada de firmware.

## Filtro útil en Wireshark

```
usb.transfer_type == 0x01 && usb.data_len > 0
```

Las salidas son *interrupt OUT* de 1024 B que empiezan por `43 52 54 00 00` (`CRT\0\0`).
