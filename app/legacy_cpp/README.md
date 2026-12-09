# Código C++ original

Esta carpeta conserva la implementación original (SDL2 + Dear ImGui) como
referencia histórica. **No se compila** con los scripts actuales del proyecto.

El proyecto activo es el backend Rust que está en `../src/` y la UI web en
`../ui/`.

Si necesitas compilar esta versión antigua, revisa `CMakeLists.txt`; las rutas
de `assets/` y `third_party/` pueden requerir ajustes porque el árbol fue
movido desde la raíz de `app/`.

Archivos:

- `src/`: lógica, GUI, parser y exportadores C++.
- `include/`: headers del núcleo.
- `third_party/`: Dear ImGui, stb y nlohmann/json.
- `CMakeLists.txt`: build original.
