#!/usr/bin/env python3
"""Puente entre la UI web y el backend Rust de Spritemap to Funky.

Solo usa la librería estándar. El backend se ejecuta como subproceso en modo
`serve` y habla JSON por líneas; este servidor traduce HTTP <-> JSON.

Uso:
    python3 ui/server.py [--port 8765] [--host 127.0.0.1] [--no-browser]

El binario Rust se busca en:
    1. $SPRITEMAP_FUNKY_BIN
    2. binario junto a ui/ (paquete de release)
    3. app/target/release/spritemap_funky (o debug)
    4. $CARGO_TARGET_DIR
    5. $PREFIX/tmp/spritemap-to-funky-target (Termux)
    6. PATH (spritemap_funky)
"""

from __future__ import annotations

import argparse
import io
import json
import mimetypes
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path, PurePosixPath
from urllib.parse import parse_qs, urlparse

UI_DIR = Path(__file__).resolve().parent
APP_DIR = UI_DIR.parent
STATIC_DIR = UI_DIR / "static"
ASSETS_DIR = APP_DIR / "assets"
WORK_DIR = UI_DIR / ".work"
DOWNLOADS_DIR = WORK_DIR / ".downloads"

API_COMMANDS = {
    "ping",
    "scan",
    "list_anims",
    "preview",
    "export_start",
    "export_status",
    "lang",
}


# ---------------------------------------------------------------------------
# Backend Rust
# ---------------------------------------------------------------------------


def find_binary() -> str:
    def runnable(path: Path) -> bool:
        # En Windows os.access(X_OK) comprueba existencia; en Unix, permiso real.
        return path.is_file() and os.access(path, os.X_OK)

    env = os.environ.get("SPRITEMAP_FUNKY_BIN", "").strip()
    if env and runnable(Path(env)):
        return env

    names = ["spritemap_funky.exe", "spritemap_funky"]

    # Paquete de release: el binario vive junto a ui/ (raíz de la app).
    for name in names:
        candidate = APP_DIR / name
        if runnable(candidate):
            return str(candidate)

    roots = [APP_DIR / "target"]
    cargo_target = os.environ.get("CARGO_TARGET_DIR", "").strip()
    if cargo_target:
        roots.insert(0, Path(cargo_target))
    prefix = os.environ.get("PREFIX", "/data/data/com.termux/files/usr")
    roots.append(Path(prefix) / "tmp" / "spritemap-to-funky-target")

    for root in roots:
        for profile in ("release", "debug"):
            for name in names:
                candidate = root / profile / name
                if runnable(candidate):
                    return str(candidate)

    found = shutil.which("spritemap_funky")
    if found:
        return found

    return ""


class Backend:
    def __init__(self, binary: str):
        self.binary = binary
        self.lock = threading.Lock()
        self.proc = subprocess.Popen(
            [binary, "serve"],
            cwd=str(APP_DIR),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        threading.Thread(target=self._drain_stderr, daemon=True).start()

    def _drain_stderr(self) -> None:
        if not self.proc.stderr:
            return
        for line in self.proc.stderr:
            sys.stderr.write(line)
        sys.stderr.flush()

    def call(self, payload: dict) -> dict:
        with self.lock:
            if self.proc.poll() is not None:
                return {"ok": False, "error": "el backend Rust terminó inesperadamente"}

            try:
                assert self.proc.stdin is not None
                assert self.proc.stdout is not None
                self.proc.stdin.write(json.dumps(payload, ensure_ascii=False) + "\n")
                self.proc.stdin.flush()
                line = self.proc.stdout.readline()
            except (BrokenPipeError, OSError) as exc:
                return {"ok": False, "error": f"error hablando con el backend: {exc}"}

            if not line:
                return {"ok": False, "error": "el backend Rust no respondió"}

            try:
                return json.loads(line)
            except json.JSONDecodeError as exc:
                return {"ok": False, "error": f"respuesta inválida del backend: {exc}"}

    def close(self) -> None:
        try:
            if self.proc.stdin:
                self.proc.stdin.close()
            self.proc.terminate()
            self.proc.wait(timeout=3)
        except Exception:
            try:
                self.proc.kill()
            except Exception:
                pass


# ---------------------------------------------------------------------------
# Utilidades
# ---------------------------------------------------------------------------


def parse_multipart(content_type: str, body: bytes) -> list[tuple[str, bytes]]:
    match = re.search(r'boundary=(?:"([^"]+)"|([^;]+))', content_type)
    if not match:
        return []
    boundary = (match.group(1) or match.group(2)).strip()
    delimiter = b"--" + boundary.encode("utf-8")
    out: list[tuple[str, bytes]] = []

    for raw in body.split(delimiter)[1:]:
        if raw.startswith(b"--"):
            break
        raw = raw.lstrip(b"\r\n")
        header_bytes, sep, data = raw.partition(b"\r\n\r\n")
        if not sep:
            continue
        if data.endswith(b"\r\n"):
            data = data[:-2]

        header_text = header_bytes.decode("utf-8", "replace")
        filename_match = re.search(r'filename="([^"]*)"', header_text)
        if not filename_match:
            continue
        out.append((filename_match.group(1), data))

    return out


def safe_upload_path(name: str) -> Path | None:
    name = name.replace("\\", "/").lstrip("/")
    parts = [p for p in PurePosixPath(name).parts if p not in ("", ".", "..")]
    if not parts:
        return None
    dest = WORK_DIR.joinpath(*parts)
    try:
        dest.resolve().relative_to(WORK_DIR.resolve())
    except ValueError:
        return None
    dest.parent.mkdir(parents=True, exist_ok=True)
    return dest


def resolve_out_dir(payload: dict) -> str:
    out = str(payload.get("out_dir") or payload.get("output") or "").strip()
    if not out:
        base = ""
        anims_json = payload.get("anims_json") or ""
        xml = payload.get("xml") or payload.get("xml_path") or ""
        anim_json = payload.get("animation_path") or payload.get("anim_json") or ""
        if anims_json:
            base = Path(anims_json).stem
        elif xml:
            base = Path(xml).stem
        elif anim_json:
            base = Path(anim_json).parent.name
        out = str(Path("out") / (base or "project"))

    path = Path(out)
    if not path.is_absolute():
        path = WORK_DIR / path
    payload["out_dir"] = str(path)
    return str(path)


def reset_work_dir() -> None:
    if WORK_DIR.exists():
        for entry in WORK_DIR.iterdir():
            if entry.name == ".downloads":
                continue
            if entry.is_dir():
                shutil.rmtree(entry, ignore_errors=True)
            else:
                try:
                    entry.unlink()
                except OSError:
                    pass
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    DOWNLOADS_DIR.mkdir(parents=True, exist_ok=True)


def prepare_dirs() -> None:
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    DOWNLOADS_DIR.mkdir(parents=True, exist_ok=True)
    for old in DOWNLOADS_DIR.glob("*.zip"):
        try:
            old.unlink()
        except OSError:
            pass


# ---------------------------------------------------------------------------
# HTTP
# ---------------------------------------------------------------------------


class Handler(BaseHTTPRequestHandler):
    backend: Backend | None = None
    server_version = "SpritemapToFunky/0.2"

    def log_message(self, fmt: str, *args) -> None:
        if os.environ.get("SPRITEMAP_VERBOSE"):
            super().log_message(fmt, *args)

    # -- helpers ---------------------------------------------------------

    def send_bytes(self, data: bytes, status: int = 200, content_type: str = "application/octet-stream", extra_headers: dict | None = None) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        if extra_headers:
            for key, value in extra_headers.items():
                self.send_header(key, value)
        self.end_headers()
        self.wfile.write(data)

    def send_json(self, payload: dict, status: int = 200) -> None:
        data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_bytes(data, status=status, content_type="application/json; charset=utf-8")

    def read_body(self) -> bytes:
        length = int(self.headers.get("Content-Length", "0") or 0)
        return self.rfile.read(length) if length > 0 else b""

    def call_backend(self, payload: dict) -> dict:
        if self.backend is None:
            return {"ok": False, "error": "backend Rust no inicializado"}
        return self.backend.call(payload)

    # -- GET -------------------------------------------------------------

    def do_GET(self) -> None:
        parsed = urlparse(self.path)
        path = parsed.path
        query = parse_qs(parsed.query)

        if path == "/api/download":
            self.handle_download(query)
            return

        if path in ("", "/"):
            self.serve_static(STATIC_DIR / "index.html")
            return

        if path in ("/app.js", "/style.css", "/favicon.ico"):
            name = "index.html" if path == "/" else path.lstrip("/")
            if name == "favicon.ico":
                self.serve_static(ASSETS_DIR / "icon.png")
            else:
                self.serve_static(STATIC_DIR / name)
            return

        if path.startswith("/assets/"):
            rel = path[len("/assets/") :]
            candidate = (ASSETS_DIR / rel).resolve()
            try:
                candidate.relative_to(ASSETS_DIR.resolve())
            except ValueError:
                self.send_json({"ok": False, "error": "ruta inválida"}, status=403)
                return
            self.serve_static(candidate)
            return

        self.send_json({"ok": False, "error": "no encontrado"}, status=404)

    def serve_static(self, path: Path) -> None:
        if not path.is_file():
            self.send_json({"ok": False, "error": "no encontrado"}, status=404)
            return
        content_type, _ = mimetypes.guess_type(str(path))
        self.send_bytes(path.read_bytes(), content_type=content_type or "application/octet-stream")

    # -- POST ------------------------------------------------------------

    def do_POST(self) -> None:
        parsed = urlparse(self.path)
        path = parsed.path

        if path == "/api/upload":
            self.handle_upload()
            return

        if path == "/api/reset":
            reset_work_dir()
            self.send_json({"ok": True})
            return

        if not path.startswith("/api/"):
            self.send_json({"ok": False, "error": "no encontrado"}, status=404)
            return

        command = path[len("/api/") :]
        if command not in API_COMMANDS:
            self.send_json({"ok": False, "error": f"comando no permitido: {command}"}, status=404)
            return

        try:
            payload = json.loads(self.read_body() or b"{}")
            if not isinstance(payload, dict):
                raise ValueError("se esperaba un objeto JSON")
        except (ValueError, json.JSONDecodeError) as exc:
            self.send_json({"ok": False, "error": f"JSON inválido: {exc}"}, status=400)
            return

        payload["cmd"] = command

        if command == "export_start":
            out_dir = resolve_out_dir(payload)
            response = self.call_backend(payload)
            response.setdefault("out_dir", out_dir)
            self.send_json(response)
            return

        response = self.call_backend(payload)
        self.send_json(response)

    # -- endpoints -------------------------------------------------------

    def handle_upload(self) -> None:
        body = self.read_body()
        content_type = self.headers.get("Content-Type", "")
        files = parse_multipart(content_type, body)

        if not files:
            self.send_json({"ok": False, "error": "no se recibieron archivos"}, status=400)
            return

        saved: list[str] = []
        for name, data in files:
            dest = safe_upload_path(name)
            if dest is None:
                continue
            dest.write_bytes(data)
            saved.append(str(dest))

        if not saved:
            self.send_json({"ok": False, "error": "nombres de archivo inválidos"}, status=400)
            return

        response = self.call_backend({"cmd": "scan", "paths": saved})
        if response.get("ok"):
            response["files"] = saved
        self.send_json(response)

    def handle_download(self, query: dict) -> None:
        raw = (query.get("path") or [""])[0]
        if not raw:
            self.send_json({"ok": False, "error": "falta path"}, status=400)
            return

        target = Path(raw)
        if not target.is_absolute():
            target = WORK_DIR / target
        target = target.resolve()

        try:
            target.relative_to(WORK_DIR.resolve())
        except ValueError:
            self.send_json(
                {"ok": False, "error": "solo se pueden descargar salidas dentro de ui/.work"},
                status=403,
            )
            return

        if not target.exists():
            self.send_json({"ok": False, "error": "la salida no existe"}, status=404)
            return

        if target.is_file():
            content_type, _ = mimetypes.guess_type(str(target))
            self.send_bytes(target.read_bytes(), content_type=content_type or "application/octet-stream")
            return

        DOWNLOADS_DIR.mkdir(parents=True, exist_ok=True)
        fd, temp_name = tempfile.mkstemp(dir=str(DOWNLOADS_DIR), suffix=".zip")
        os.close(fd)
        temp_path = Path(temp_name)

        try:
            with zipfile.ZipFile(temp_path, "w", zipfile.ZIP_STORED) as archive:
                root_name = target.name or "out"
                for root, dirs, filenames in os.walk(target):
                    dirs[:] = [d for d in dirs if d not in ("_layers", ".downloads")]
                    for filename in filenames:
                        file_path = Path(root) / filename
                        arcname = Path(root_name) / file_path.relative_to(target)
                        archive.write(file_path, arcname.as_posix())

            data = temp_path.read_bytes()
            safe_name = re.sub(r"[^A-Za-z0-9._-]+", "_", target.name) or "out"
            self.send_bytes(
                data,
                content_type="application/zip",
                extra_headers={
                    "Content-Disposition": f'attachment; filename="{safe_name}.zip"'
                },
            )
        finally:
            try:
                temp_path.unlink()
            except OSError:
                pass


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def build_server(host: str, port: int) -> ThreadingHTTPServer:
    for candidate in range(port, port + 20):
        try:
            return ThreadingHTTPServer((host, candidate), Handler)
        except OSError:
            continue
    raise SystemExit(f"No pude abrir un puerto entre {port} y {port + 19}")


def main() -> int:
    parser = argparse.ArgumentParser(description="UI local de Spritemap to Funky")
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--no-browser", action="store_true")
    parser.add_argument("--keep-work", action="store_true", help="no borrar ui/.work al iniciar")
    args = parser.parse_args()

    binary = find_binary()
    if not binary:
        print(
            "No encontré el binario Rust (o no tiene permiso de ejecución).\n\n"
            "Compílalo primero:\n"
            "  cd app && cargo build --release\n\n"
            "Si estás usando un paquete, deja spritemap_funky junto a ui/ y dale\n"
            "permiso de ejecución (chmod +x spritemap_funky). En Termux extrae el\n"
            "paquete fuera de /storage (por ejemplo en $HOME).\n\n"
            "O define la ruta manualmente:\n"
            "  SPRITEMAP_FUNKY_BIN=/ruta/a/spritemap_funky python3 ui/server.py",
            file=sys.stderr,
        )
        return 1

    prepare_dirs()
    if not args.keep_work:
        reset_work_dir()

    Handler.backend = Backend(binary)
    server = build_server(args.host, args.port)
    host, port = server.server_address[:2]
    url = f"http://{host}:{port}/"

    print(f"Backend: {binary}")
    print(f"UI:      {url}")
    print("Ctrl+C para detener.")

    if not args.no_browser:
        def open_later() -> None:
            time.sleep(0.6)
            try:
                import webbrowser

                webbrowser.open(url)
            except Exception:
                pass

        threading.Thread(target=open_later, daemon=True).start()

    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
        if Handler.backend is not None:
            Handler.backend.close()

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
