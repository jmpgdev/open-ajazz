#!/usr/bin/env python3
"""Extrae el MSI y el CAB de un bootstrapper de Advanced Installer (Stream Dock AJAZZ).

Formato observado (Advanced Installer 15.2):
  - Los ficheros embebidos van concatenados en el overlay del PE, con una tabla
    final terminada en la marca ``ADVINSTSFX``.
  - Los primeros 0x200 bytes de cada fichero embebido están ofuscados con XOR 0xFF.

En lugar de interpretar la tabla, el script localiza las firmas OLE (MSI) y MSCF
(CAB) ofuscadas y usa el campo cbCabinet de la cabecera CAB para saber su tamaño.

Uso:  python3 -I tools/extract_installer.py <installer.exe> <dir_salida>
Después:  7zz x -o<dir_salida>/files <dir_salida>/installer1.cab
"""
import struct
import sys
from pathlib import Path

XOR_LEN = 0x200
OLE_SIG = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"
CAB_SIG = b"MSCF\x00\x00\x00\x00"


def xor_ff(b: bytes) -> bytes:
    return bytes(x ^ 0xFF for x in b)


def unobfuscate(blob: bytes) -> bytes:
    return xor_ff(blob[:XOR_LEN]) + blob[XOR_LEN:]


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    data = Path(sys.argv[1]).read_bytes()
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)

    # La marca cierra el overlay; detrás puede ir la firma Authenticode.
    if data.rfind(b"ADVINSTSFX\x00") < 0:
        print("aviso: no se encontró la marca ADVINSTSFX", file=sys.stderr)

    msi_off = data.find(xor_ff(OLE_SIG))
    cab_off = data.find(xor_ff(CAB_SIG))
    if msi_off < 0 or cab_off < 0 or cab_off < msi_off:
        print("error: no se encontraron MSI/CAB ofuscados", file=sys.stderr)
        return 1

    msi = unobfuscate(data[msi_off:cab_off])
    cab_hdr = unobfuscate(data[cab_off:cab_off + XOR_LEN])
    cab_size = struct.unpack_from("<I", cab_hdr, 8)[0]
    cab = unobfuscate(data[cab_off:cab_off + cab_size])

    (out / "installer.msi").write_bytes(msi)
    (out / "installer1.cab").write_bytes(cab)
    print(f"MSI  @0x{msi_off:x}  {len(msi)} bytes -> {out / 'installer.msi'}")
    print(f"CAB  @0x{cab_off:x}  {len(cab)} bytes -> {out / 'installer1.cab'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
