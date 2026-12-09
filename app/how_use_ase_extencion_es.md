# How to Use Aseprite Extension (CLI)

Este documento explica como configurar y usar la salida `.ase` desde la app.

## Preview

![Preview 1](assets/page/ase_screenshoot.jpg)

## 1) Ruta del ejecutable (Aseprite CLI)
El campo **Aseprite CLI** debe apuntar al ejecutable real de Aseprite (modo consola).

Ejemplo en Linux:
```
/home/jarret/apps/asesprite/build/bin/aseprite
```

Verifica que exista y sea ejecutable:
```
ls -l /home/jarret/apps/asesprite/build/bin/
/home/jarret/apps/asesprite/build/bin/aseprite -v
```

Si no es ejecutable:
```
chmod +x /home/jarret/apps/asesprite/build/bin/aseprite
```

## 2) Exportar solo .ase (sin frames PNG)
Para evitar que genere los PNG por frame (lento):

1. Desmarca **Exportar frames PNG**.
2. Marca **Exportar .ase**.
3. Ejecuta **Exportar**.

Esto genera solo el `.ase` final.

## 3) Donde se guarda el .ase
El `.ase` se guarda en la carpeta de salida que elijas, con el nombre de la animacion:

```
out/<anim_name>.ase
```

## 4) Errores y logs
Si el export falla, el detalle aparece en el panel **Log** de la UI
(y también queda en el campo `log` de `export_status` si usas el protocolo
JSON directamente).

Verás el comando exacto que falló, por ejemplo:
```
comando fallo (126): /home/jarret/apps/asesprite/build/bin/aseprite -b --script out/cheer/_layers/_build_ase.lua
```

El código exacto depende del sistema; en Linux suele ser `126` (no se pudo
ejecutar) o `-1` si el programa no existe.

## 5) Solución rápida a "comando fallo"
Normalmente significa que la ruta del ejecutable no existe, no es ejecutable
o el nombre `aseprite` no está en el `PATH`.

Revisa el campo **Aseprite CLI** y usa la ruta real (ver sección 1).
