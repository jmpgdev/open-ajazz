# Aplicación oficial: análisis de la interfaz

> Fuente: captura de pantalla de "Stream Dock AJAZZ" (Windows), 2026-12-21. Se cruza con las capturas de tráfico de [../protocol.md](../protocol.md).

## Dispositivo

- El desplegable "Device" muestra **`AJAZZ AKP153E _5529`**. La unidad de referencia es un **AKP153E**; según ajazz-sdk sería el PID `0x1010`, pero en la captura aparece como `0x0300/0x3010`. El sufijo `_5529` puede ser parte del número de serie (*hipótesis*).
- El esquema de la esquina inferior izquierda reproduce el hardware: matriz de 3 × 5 y una franja vertical a la derecha.
- La barra de título muestra "Device Not Detected !" cuando se pierde la conexión HID.

## Disposición y mapeo a índices

| Posición en la UI | Índice | Contenido en la captura | Tráfico observado |
|---|---|---|---|
| Fila 1: col 1 … col 5 | 13, 10, 7, 4, 1 | Chrome, calculadora, ajustes, ?, ? | 10 y 7 animadas |
| Fila 2: col 1 … col 5 | 14, 11, 8, 5, 2 | Netflix, campana, documento, ?, ? | 11 y 8 animadas |
| Fila 3: col 1 … col 5 | 15, 12, 9, 6, 3 | Prime Video, monitor/luna, carpeta, ?, icono verde | 12, 9 y 3 animadas |
| Franja: arriba / centro / abajo | 16 / 17 / 18 | Calendario "Dec 21" / tiempo ("Timeout") / reloj "10:42" | 18 se refresca ~1 vez/s |

- Las teclas 10 y 12 se reenvían a ~30 fps: son GIFs animados. Es la mayor fuente de tráfico USB y de consumo.
- Los "?" son acciones cuyo plugin no está instalado o no carga (*hipótesis*).
- La franja vertical son tres imágenes independientes (16–18) que el software compone como si fueran un único widget.

## Modelo de datos de la aplicación

- **Perfiles**: Windows Controller, Favorite Web, Info. Board, Music Console. Uno activo cada vez.
- **Páginas** dentro de cada perfil (1, 2, +).
- **Acciones** arrastrables desde el panel derecho, agrupadas por plugin: Stream Dock AJAZZ, Toolbox, Audio Player, Operation Flow, OBS Studio, Useful notes, calendar, Switch audio devices, Time Options, Weather query.
- Pestañas **Key** (todas las acciones) e **Info board**. Info board es un **subconjunto filtrado**: solo los plugins que generan un icono informativo (Useful notes, calendar, Time Options, Weather query). Probablemente son las únicas acciones que se pueden poner en la franja (16–18), que no tiene botón (*hipótesis*). En el `manifest.json` de cada plugin habrá un indicador de "apto para info board".
- Los plugins son procesos aparte (`node20.exe`, `app.exe`) que se comunican con la aplicación por WebSocket (`SDWebsocketServer`), con un modelo parecido al SDK del Elgato Stream Deck (`manifest.json`, `.streamDockProfile`).

## Acciones integradas ("Stream Dock AJAZZ")

Acciones propias de la app (sin plugin externo). Son el conjunto mínimo que el driver debería replicar:

| Acción | Qué hace (interpretación) | Tráfico HID esperado |
|---|---|---|
| Create Folder | Una tecla que abre una subpágina con sus propias teclas y un botón de volver. | Redibujado de las 18 imágenes (`BAT`×N + `STP`). |
| Scene Shift | Cambia a otra escena (perfil). | Redibujado completo. |
| Previous Page / Next Page | Navega por las páginas de la escena. | Redibujado completo. |
| Go to Page | Salta a una página concreta. | Redibujado completo. |
| Page Indicator | Tecla que muestra la página actual (`n/m`). | Una imagen generada al cambiar de página. |
| Brightness | Sube, baja o fija el brillo. | `CRT..LIG` + valor (*patrón*). |
| devsleep | Apaga la pantalla del dispositivo ("dormir"). | Probablemente `CRT..HAN` (screen off) y, al pulsar una tecla, `CRT..DIS` (*hipótesis*, por capturar). |

Todo salvo Brightness y devsleep es lógica del host: el dispositivo solo recibe imágenes. **Brightness y devsleep son buenos candidatos para la próxima captura**, porque se disparan desde una tecla y generan muy pocos paquetes.

## Acciones "Toolbox"

Acciones de sistema del host. No generan tráfico HID propio, salvo HotkeySwitch, que cambia el icono de la tecla.

| Acción | Interpretación | Prioridad en el driver |
|---|---|---|
| Website | Abre una URL en el navegador predeterminado. | MVP |
| Hotkey | Envía una combinación de teclas. | MVP |
| HotkeySwitch | Tecla de dos estados: alterna dos atajos y dos iconos (p. ej. silenciar/activar). | MVP (requiere estado por tecla) |
| Super Hotkeys | Secuencia o macro de atajos con retardos. | Después |
| Mouse event | Clic, rueda o movimiento del ratón simulado. | Después |
| Open | Abre un fichero o una carpeta. | MVP |
| Open an app | Lanza una aplicación. | MVP |
| Close | Cierra una aplicación. | Después |
| Text | Escribe un texto. | MVP |
| Password | Escribe un texto guardado como secreto. | Después, con almacenamiento seguro (llavero del sistema); **nunca en el TOML en claro** |
| Multimedia | Reproducir/pausa, siguiente, volumen, silencio. | MVP |

**Para el driver:** hacen falta un inyector de entrada multiplataforma (en Rust, `enigo`; en Linux, uinput/libei) y un lanzador (`open`/`xdg-open`). Todo esto pertenece a la capa `daemon`, no a `proto`.

## Acciones "Audio Player" y "Operation Flow"

| Categoría | Acción | Interpretación | Prioridad en el driver |
|---|---|---|---|
| Audio Player | Play Audio | Reproduce un fichero de sonido (efectos, *soundboard*). | Después |
| Audio Player | Stop Audio | Detiene lo que esté sonando. | Después |
| Operation Flow | Action flow | Ejecuta en secuencia varias acciones, con retardos. | Después (composición de acciones) |
| Operation Flow | Carousel | Cada pulsación ejecuta la siguiente acción de una lista, cíclicamente. | Después |
| Operation Flow | Action Toggle | Alterna entre dos acciones (A/B), como HotkeySwitch pero genérico. | MVP si se modela HotkeySwitch como caso particular |

Ninguna genera tráfico HID propio, salvo el cambio de icono en Carousel y Toggle.

**Para el modelo de datos del driver:**
- Una acción es un enum recursivo: `Action::Sequence(Vec<Step>)`, `Action::Cycle(Vec<Action>)`, `Action::Toggle(Action, Action)`, con un estado por tecla (índice actual, on/off).
- Es preferible a copiar la lista plana de la aplicación.

## Acciones "OBS Studio" (plugin)

Acciones: Record, Stream, Virtual camera, Scene, Source Visibility, Audio Mixer, Studio Mode, Screenshot, Transition, Green background image UP / DN.

- Casi seguro que hablan con OBS mediante **obs-websocket** (v5, puerto 4455), un protocolo abierto y documentado (*hipótesis*: no se ha mirado el plugin). Es un plugin Node aparte, no parte de `SDLibrary1`.
- Varias son de **estado** (grabando, emitiendo, cámara virtual, studio mode): el icono de la tecla refleja el estado de OBS y se actualiza aunque el cambio se haga desde el propio OBS. Hace falta que los plugins puedan **actualizar la imagen de una tecla de forma asíncrona**, no solo al pulsarla.
- "Green background image UP/DN" parece específico de AJAZZ: subir o bajar una imagen de fondo para croma (*hipótesis*).

**Para el driver:** no es MVP. Encaja como plugin o integración opcional con un cliente obs-websocket, y no requiere nada del protocolo USB. Lo que sí impone al diseño es una API interna `set_key_image(key, img)` utilizable desde cualquier integración en cualquier momento.

## Resto de plugins de teclas

| Plugin | Acciones | Interpretación | Tipo |
|---|---|---|---|
| Useful notes | Remember things, Record to-do | Notas y lista de tareas mostradas en la tecla. | Host + icono dinámico |
| calendar | calendar | Fecha en la tecla. Es lo que se ve en la celda 16 de la franja. | Icono dinámico (1/día) |
| Switch audio devices | Switch audio devices | Cambia la salida de audio predeterminada. Es el proceso `streamdockSwitchAudio.exe` visto en ejecución. | Host (API de audio del SO) |
| Time Options | World Time, Timer, Countdown | Reloj de otra zona horaria, cronómetro y cuenta atrás. "Timer" o la hora están en la celda 18. | Icono dinámico (1/s o 1/min) |
| Weather query | Weather query | Tiempo de una ubicación. Es la celda 17 ("Timeout": la consulta falló). | Icono dinámico + **red** |

Observaciones:
- **La franja vertical (16–18) se rellena con acciones de tecla normales** (calendario, tiempo, hora), no con un modo especial: es la misma API de "imagen por tecla".
- **Weather query** hace peticiones a un servicio externo de la app, que en la captura fallaba ("Timeout"). En un driver de bajo consumo, cualquier integración de red debe ser opcional y de muy baja frecuencia.
- Los **iconos dinámicos** son los que fijan el consumo en reposo. La pauta: regenerar solo cuando cambia el contenido visible (reloj sin segundos = 1 envío/min) y no reenviar si el JPEG es idéntico.

## Escena de ejemplo "Info. Board"

Escena predefinida con **6 páginas**. Página 1:

| | col 1 | col 2 | col 3 | col 4 | col 5 | franja |
|---|---|---|---|---|---|---|
| fila 1 | Tiempo ("Timeout") | Tiempo ("Timeout") | Tiempo ("Timeout") | Brillo (sol naranja) | Memo | ? |
| fila 2 | World Time Hong Kong | World Time London | World Time New York | Brillo (sol azul) | To-do | ? |
| fila 3 | Timer `00:00` | Countdown `01:00` | ? | ? | icono verde (app) | ? |

- Los dos soles son, casi seguro, **Brightness +/−** (la acción permite varios modos).
- En esta escena la franja aparece como **un único bloque alto** con tres "?". La UI puede tratarla como una unidad, pero en el protocolo siguen siendo las posiciones 16–18 (captura).
- Las tres consultas del tiempo fallan ("Timeout"): el servicio de la app no responde o está bloqueado.
- La escena entera es de iconos dinámicos (relojes por segundo y temporizadores): es el **peor caso de consumo** y un buen banco de pruebas para medir el tráfico de nuestro driver frente al oficial.

## Escena de ejemplo "Music Console"

Escena de 1 página:

| | col 1 | col 2 | col 3 | col 4 | col 5 | franja |
|---|---|---|---|---|---|---|
| fila 1 | miniatura negra (¿carátula / "now playing"?) | Volumen + | Volumen − | Silencio | vacía | 16: calendario |
| fila 2 | Stop | Anterior | Play/Pausa | Siguiente | vacía | 17: tiempo ("Timeout") |
| fila 3 | vacía | vacía | vacía | vacía | icono verde | 18: World Time (Hong Kong) |

- Todo es la acción **Multimedia** de Toolbox: teclas multimedia del sistema, sin tráfico HID propio.
- El **icono verde** está en la **posición 3** (abajo a la derecha) en las tres escenas vistas: parece una tecla fija de la app, probablemente un cambio de escena o "inicio" (*hipótesis*).
- La franja usa celdas de 3 alturas con diseño propio (calendario, tiempo, reloj), aunque sigan siendo las posiciones 16–18.
- Las teclas vacías también reciben imagen (fondo negro) en el arranque: los 18 `BAT` de la captura.

## Escena de ejemplo "Favorite Web"

Una página. La posición 13 lleva el logotipo de AJAZZ (probablemente su web). Hay 13 teclas **Website** con el mismo globo y el **título en texto** (Facebook, TikTok, Twitter, eBay, Netflix, YouTube, MTV, Starbucks, Google, Yahoo, Vimeo, Edition, BBC), y el icono verde vuelve a estar en la posición 3.

- **El título lo compone el host sobre la imagen**: el dispositivo solo recibe un JPEG ya renderizado. El driver necesita renderizar texto (una fuente embebida, p. ej. con `ab_glyph`/`cosmic-text`) antes de codificar.
- Un mismo icono base más títulos distintos supone generar un JPEG por tecla: se pueden cachear por `(icono, título, estilo)`.

**Conclusión de las escenas:** el MVP del driver cubre el 90 % de su uso con Multimedia, Hotkey, Open/Website, páginas y escenas, Brightness y 2–3 widgets locales (fecha, hora, temporizador).

## Ajustes → General

| Elemento | Interpretación | Relevancia para el driver |
|---|---|---|
| Software version **3.10.195.0902** | Versión instalada. Es **anterior** a la del instalador analizado (3.10.200.0420), aunque su `SDLibrary1.dll` es mayor (13 MB). El sufijo podría ser una fecha (MMDD) y no un número de compilación (*hipótesis*). | Hay que reanalizar el `SDLibrary1.dll` instalado: es el que generó el tráfico capturado (`QUCMD`, 1024 B). |
| Check for updates… | Actualizador del software (y quizá del firmware). | **No pulsar** (regla 4 de AGENTS.md). |
| Language | Idioma de la interfaz. | — |
| Power on / Minimize | Arranque con Windows, minimizado en la bandeja. | El daemon debería arrancar con la sesión, sin ventana. |
| User Guide | Abre el manual. | — |
| Reset the current device / Reset all devices | Restablece la configuración. Puede ser solo local (perfiles) o enviar un comando al dispositivo (*hipótesis*). | Ver con estático o captura si emite algún comando HID. **No pulsar** sin captura preparada. |
| Open application folder | Abre la carpeta de datos (perfiles, plugins). | Ahí estarán los perfiles en formato propio: útil para un importador. |

## Ajustes → Device

| Elemento | Valor / interpretación | Relevancia para el driver |
|---|---|---|
| Serial Number | 12 caracteres hex (`4250D278….`, se omite el resto). Los 4 últimos coinciden con el sufijo del desplegable (`AKP153E _5529`), así que la app nombra el dispositivo como modelo + `_` + últimos 4 del serie. | Se lee con `hid_get_serial_number_string` (*hipótesis*). Sirve como clave estable de perfil por unidad. |
| Firmware version | **`V3.AKP153E.01.002`**. "V3" encaja con *protocol v3* de la comunidad (paquetes de 1024 B). | Con un comando de consulta, o con `hid_get_feature_report`, pendiente de identificar (*hipótesis*). Se usaría para elegir el tamaño de paquete. |
| Automatic screen off | Desplegable con "Follow the system" (sigue el reposo de Windows); el resto de opciones no se ven. | Al suspenderse el sistema enviaría `CRT..HAN` (apagar) y al despertar `CRT..DIS` (*hipótesis*, por verificar con captura). |
| Brightness | Deslizador hacia el 25 % (coincide con `CRT..LIG 0x19` del arranque). | `LIG` 0–100, **verificado (captura)**. |
| Replace the boot logo (Resolution 854*480) | Sube una imagen de arranque de **854 × 480**. Confirma la resolución total de la pantalla. | **Escribe en la flash del dispositivo.** Se trata como comando de firmware: **solo análisis estático**, nunca probarlo en el dispositivo (regla 4). |

## Ajustes → Scenes

- Las "escenas" son los **perfiles** de la pantalla principal (Windows Controller, Favorite Web, Info. Board, Music Console), aquí reordenables con un tirador (≡).
- Botones: añadir (+), borrar (−), renombrar o editar, **importar** y **exportar**. Lo más probable es que exporten el formato `.streamDockProfile` (*hipótesis*).
- El panel derecho muestra el detalle de la escena seleccionada: **cambio automático de escena según la aplicación en primer plano** (verificado en UI). Cada escena admite hasta **3 aplicaciones** (App 1–3, desplegables con "None" por defecto). Solo actúa **con la ventana de Stream Dock cerrada**, para no cambiar de escena mientras se edita.
- Es configuración solo del host: no implica tráfico HID, salvo el redibujado de las 18 imágenes al cambiar de escena.

**Para el driver:** perfil = escena. Sería útil un importador de `.streamDockProfile` y el cambio automático de perfil según la aplicación en primer plano (en macOS, `NSWorkspace` didActivateApplication; en Linux, depende del compositor). Mejor una lista sin límite que las 3 apps fijas del oficial.

## Implicaciones para nuestro driver

1. **Núcleo mínimo**: perfiles → páginas → 15 teclas + 3 celdas de franja, cada una con imagen y acción.
2. **Consumo**: las animaciones a 30 fps cuestan unos 300 KB/s de USB y CPU para recodificar JPEG. Conviene limitarlas a pocos fps o desactivarlas por defecto, y no redibujar si la imagen no cambia.
3. **Franja informativa**: widgets sencillos (reloj, fecha) renderizados localmente y enviados solo cuando cambian (el reloj, una vez por minuto).
4. **Acciones** iniciales: atajo de teclado, abrir app/URL, cambiar de página o perfil, multimedia. Los plugins vendrían después; la compatibilidad con los plugins oficiales sigue fuera de alcance.
