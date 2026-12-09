# Spritemap to Funky — backend Rust + UI web local

[![CI](https://github.com/TheJarret084/Spritemap-to-Funky/actions/workflows/ci.yml/badge.svg)](https://github.com/TheJarret084/Spritemap-to-Funky/actions/workflows/ci.yml)
[![Release](https://github.com/TheJarret084/Spritemap-to-Funky/actions/workflows/release.yml/badge.svg)](https://github.com/TheJarret084/Spritemap-to-Funky/actions/workflows/release.yml)

Este directorio contiene el port del proyecto original (C++ + SDL2 + Dear ImGui)
a un **backend en Rust** con una **UI web local incluida en el mismo ejecutable**.

La forma más fácil de usarlo es un solo binario: `spritemap_funky ui`.
También conserva el modo CLI y el servidor JSON por líneas para integraciones.
El puente Python (`ui/server.py`) queda como opción alternativa/legacy.

## Requisitos

- Rust / Cargo (probado con Rust 1.100).
- Opcional: Python 3.10+ solo si quieres usar el puente `ui/server.py`.
- Opcional: Aseprite CLI para exportar `.ase`.

## Compilar

Linux / macOS / Termux:

```bash
cd app
bash build_Unix.sh
```

En un sistema de archivos normal también puedes hacer `chmod +x build_Unix.sh`
y ejecutarlo con `./build_Unix.sh`; en Termux el almacenamiento compartido no
guarda permisos de ejecución, así que usa `bash`.

Windows:

```bat
cd app
build_windows.bat
```

En Termux el almacenamiento compartido (`/storage/...`) suele estar montado
sin permiso de ejecución. `build_Unix.sh` detecta Termux y compila en
`$PREFIX/tmp/spritemap-to-funky-target` para que el binario se pueda ejecutar.

## Ejecutar la UI (un solo ejecutable)

La forma fácil (no necesita Python ni carpeta `ui/`):

```bash
# paquete de release (binario junto a este README)
./spritemap_funky ui

# árbol de desarrollo: usa el binario compilado
cargo run --release -- ui
# o
./target/release/spritemap_funky ui
```

En Termux el binario se compila en `$PREFIX/tmp/spritemap-to-funky-target`:

```bash
"$PREFIX/tmp/spritemap-to-funky-target/release/spritemap_funky" ui
```

También puedes usar el lanzador, que busca el binario y cae al puente Python
si no lo encuentra:

```bash
bash run_ui.sh
```

Opciones:

```bash
spritemap_funky ui --host 127.0.0.1 --port 8765 --no-browser --work-dir ./work
```

Abre `http://127.0.0.1:8765/`. La UI (HTML/CSS/JS) va embebida en el binario y
la salida se guarda en el directorio de trabajo (`$TMPDIR/spritemap-to-funky-work`
por defecto, o el que pases con `--work-dir`).

### Modo alternativo (puente Python)

Sigue disponible para compatibilidad/debug:

```bash
python3 ui/server.py
# o
bash run_ui.sh
```

### Qué hace la UI

- Abrir una carpeta del proyecto o archivos sueltos (se suben a `ui/.work`).
- También permite escanear una ruta local sin subir nada.
- Detecta `Animation.json`, `spritemap1.json`, `spritemap1.png`,
  `anims.xml` y `anims.json`.
- Lista y filtra animaciones, con selección múltiple.
- Muestra el atlas como preview.
- Exporta frames PNG y/o `.ase`, con barra de progreso y log.
- Descarga la salida como ZIP.
- Idiomas: Español / English (`assets/lang/*.xml`).

La salida se guarda en el directorio de trabajo (`ui/.work/...` en el puente
Python, o `--work-dir` en el modo de un solo ejecutable) y se puede descargar
desde la UI.

## CLI

El crate produce dos binarios equivalentes:

- `spritemap_funky`
- `spritemap_export` (compatibilidad con el nombre anterior)

Uso:

```bash
spritemap_funky ui
spritemap_funky <Animation.json> <spritemap1.json> [out_dir] [anims.xml]
spritemap_funky export <Animation.json> <spritemap1.json> [out_dir] [anims.xml]
spritemap_funky serve
```

`ui` abre la interfaz web embebida (un solo ejecutable). `serve` inicia el
protocolo JSON por stdin/stdout para integraciones.

Ejemplo:

```bash
spritemap_export source_test/sprite/gf/Animation.json \
  source_test/sprite/gf/spritemap1.json \
  out source_test/data/gf.xml
```

## Pruebas

```bash
cd app
cargo test --all-targets

# UI embebida (recomendado)
python3 tests/smoke_ui.py --runner embedded --binary target/release/spritemap_funky

# Puente Python
python3 tests/smoke_ui.py        # requiere cargo build --release

# También se puede probar un paquete ya extraído:
python3 tests/smoke_ui.py --runner embedded \
  --binary /ruta/Spritemap_to_Funky-linux-x64/spritemap_funky \
  --app-dir /ruta/Spritemap_to_Funky-linux-x64 \
  --data-dir /ruta/app/source_test
```

- `tests/export_test.rs`: exporta un proyecto mínimo, selección por XML y el
  error cuando falta el atlas PNG.
- `tests/scan_test.rs`: escaneo del proyecto de prueba, prioridad de
  `anims.json`, XML temporal y utilidades.
- `tests/smoke_ui.py`: levanta la UI, sube archivos por multipart, escanea
  `source_test`, genera el preview, exporta un frame y descarga el ZIP. Con
  `--runner embedded` prueba la UI incluida en el binario; sin ese flag prueba
  el puente `ui/server.py`.

## CI y releases (GitHub Actions)

- `.github/workflows/ci.yml`: se ejecuta en push y pull requests que toquen
  `app/**`. Corre `fmt`, `clippy`, tests, build release y empaquetado en Linux
  y Windows; en Linux además valida Python y hace smoke tests del puente y de
  la UI embebida (incluido el paquete extraído).
- `.github/workflows/release.yml`: se ejecuta al empujar un tag `v-pc*`
  (por ejemplo `v-pc0.2.0`) o manualmente desde Actions. Compila y empaqueta
  Linux/Windows, sube los artifacts y crea el release con los `.tar.gz`/`.zip`.

```bash
git tag v-pc0.2.0
git push origin v-pc0.2.0
```

Los paquetes incluyen los binarios, `ui/`, `assets/`, `run_ui.*` y la
documentación. El ZIP de Windows contiene la carpeta
`Spritemap_to_Funky-windows-x64/`; el tar.gz de Linux contiene
`Spritemap_to_Funky-linux-x64/`.

## Protocolo JSON (para otra UI)

Cada petición es una línea JSON; cada respuesta es una línea JSON.

```json
{"id": 1, "cmd": "ping"}
{"id": 1, "ok": true, "pong": true, "version": "0.2.0"}
```

Comandos:

| Comando | Campos | Respuesta |
| --- | --- | --- |
| `ping` | — | `pong`, `version` |
| `scan` | `paths: [string]` (o `path`) | `paths`, `anims` |
| `list_anims` | `anim_json`, `atlas_json`, `xml`, `anims_json` | `anims` |
| `preview` | `atlas_json`, `atlas_png` | `image` (data URL), `width`, `height` |
| `export_start` | ver abajo | `started`, `out_dir` |
| `export_status` | — | `running`, `done`, `current`, `total`, `anim`, `log`, `code` |
| `lang` | `path` | `strings` |

`export_start` acepta:

```json
{
  "cmd": "export_start",
  "animation_path": "ruta/Animation.json",
  "atlas_json": "ruta/spritemap1.json",
  "atlas_png": "ruta/spritemap1.png",
  "xml": "ruta/anims.xml",
  "anims": [{"name": "cheer", "source": "GF Cheer", "indices": ""}],
  "out_dir": "ruta/salida",
  "export_frames": true,
  "export_ase": false,
  "aseprite_path": "aseprite"
}
```

Si envías `anims`, el backend escribe un XML temporal con esa selección.
`export_start` responde de inmediato; hay que consultar `export_status` hasta
que `done` sea `true`. `code` es 0 en éxito.

Desde HTTP (la UI incluida) los endpoints son `POST /api/<comando>` con el
mismo JSON, más `POST /api/upload` (multipart) y
`GET /api/download?path=...`.

## Estructura

```
app/
  Cargo.toml
  src/
    lib.rs            núcleo
    types.rs          Transform, Sprite, Image, timelines...
    math.rs           matrices afines
    parser.rs         Animation.json / anims.xml
    render.rs         composición de frames
    exporter.rs       exportación PNG / orquestación
    exporter_ase.rs   exportación .ase vía Aseprite CLI
    animlist.rs       detección de proyecto y listas de animaciones
    i18n.rs           carga de assets/lang/*.xml
    api.rs            comandos JSON y servidor por líneas
    web.rs            UI web embebida (HTTP + estáticos + upload/ZIP)
    cli.rs            CLI compartida
    main.rs           binario spritemap_funky
    bin/              binario spritemap_export
  ui/
    server.py         puente HTTP alternativo (stdlib, opcional)
    static/           HTML/CSS/JS embebidos en el binario al compilar
    .work/            archivos subidos y salidas del puente Python
  tests/
    export_test.rs    pruebas de exportación
    scan_test.rs      pruebas de escaneo/parseo
    smoke_ui.py       prueba end-to-end HTTP
  assets/             iconos, idiomas y recursos
  source_test/        datos de prueba
  legacy_cpp/         código C++ original (referencia)
```

Los workflows viven en `.github/workflows/` del repositorio (`ci.yml` y
`release.yml`).

## Diferencias con el original

- Se eliminó la dependencia de SDL2/Dear ImGui; el render se hace a imagen y
  la UI es web.
- La UI web y los assets se embeben en el binario Rust: `spritemap_funky ui`
  funciona sin Python ni archivos externos. El puente `ui/server.py` queda como
  alternativa para desarrollo/integraciones.
- El render usa `image` (Rust) para leer/escribir PNG.
- La exportación `.ase` captura stdout/stderr de Aseprite para no contaminar
  el protocolo JSON.
- Los frames y capas generadas mantienen los mismos nombres y estructura
  (`<anim>/<anim>_0000.png`, `<anim>/_layers/...`).

## Código C++ original

Está conservado en `legacy_cpp/` solo como referencia. El proyecto activo es
el de Rust; los scripts de compilación ya no usan CMake ni SDL2.
