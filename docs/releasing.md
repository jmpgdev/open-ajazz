# Cómo publicar una versión

Las releases las genera GitHub Actions ([`.github/workflows/release.yml`](../.github/workflows/release.yml)) al subir una etiqueta `vX.Y.Z`.

## Pasos

1. Actualiza la versión en `[workspace.package]` de `Cargo.toml` y ejecuta `cargo build` para refrescar `Cargo.lock`.
2. En `CHANGELOG.md`, mueve lo de **[Sin publicar]** a una sección `## [X.Y.Z] - AAAA-MM-DD`. El texto de esa sección será la nota de la release.
3. Comprueba que todo pasa:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

4. Haz commit y crea la etiqueta:

   ```bash
   git commit -am "Versión X.Y.Z"
   git tag -a vX.Y.Z -m "open-ajazz vX.Y.Z"
   git push origin main vX.Y.Z
   ```

5. El workflow:
   - comprueba que la etiqueta coincide con `Cargo.toml`;
   - compila `ajazzd` para Linux x86_64, macOS arm64, macOS x86_64 y Windows x86_64;
   - empaqueta cada binario con `config.toml` de ejemplo, `README.md`, `CHANGELOG.md` y la licencia;
   - crea un **borrador** de release con los paquetes y `SHA256SUMS.txt`. Las versiones `0.x` y las que llevan sufijo (`-rc.1`) se marcan como *pre-release*.
6. Revisa el borrador en GitHub (*Releases*) y pulsa **Publish release**.

Para recompilar una etiqueta ya existente: *Actions → Release → Run workflow* e indica la etiqueta. Los paquetes se sustituyen en la release.

## Paquetes

| Plataforma | Fichero |
|---|---|
| Linux x86_64 (glibc ≥ 2.35) | `ajazzd-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `ajazzd-vX.Y.Z-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `ajazzd-vX.Y.Z-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `ajazzd-vX.Y.Z-x86_64-pc-windows-msvc.zip` |

Los binarios de macOS no están firmados ni notarizados: la primera vez hay que abrirlos con clic derecho → *Abrir*, o ejecutar `xattr -d com.apple.quarantine ajazzd`. En Linux, para usarlo sin `sudo`, instala la regla udev incluida en el paquete (`70-ajazz.rules`; instrucciones dentro del fichero).
