#!/usr/bin/env python3
"""Prueba end-to-end de la UI HTTP + backend Rust.

Uso:
    python3 tests/smoke_ui.py
    python3 tests/smoke_ui.py --binary target/release/spritemap_funky
    python3 tests/smoke_ui.py --runner embedded --binary target/release/spritemap_funky
    python3 tests/smoke_ui.py --app-dir /ruta/al/paquete --data-dir /ruta/source_test
    python3 tests/smoke_ui.py --keep-work

Necesita que el binario exista (por ejemplo tras `cargo build --release`) o
que se pase `--binary` / `SPRITEMAP_FUNKY_BIN`. Solo usa la librería estándar.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import traceback
import uuid
from pathlib import Path
from urllib.error import URLError
from urllib.parse import quote
from urllib.request import Request, urlopen

APP = Path(__file__).resolve().parents[1]


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def post(base: str, command: str, payload: dict | None = None, timeout: float = 120):
    body = json.dumps(payload or {}).encode("utf-8")
    req = Request(
        f"{base}/api/{command}",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urlopen(req, timeout=timeout) as response:
        return json.load(response)


def get(base: str, path: str, timeout: float = 120):
    with urlopen(base + path, timeout=timeout) as response:
        return response.status, response.read(), dict(response.headers)


def multipart_upload(base: str, files: list[tuple[str, Path]], timeout: float = 180) -> dict:
    boundary = "----stf" + uuid.uuid4().hex
    body = bytearray()
    for filename, path in files:
        data = Path(path).read_bytes()
        body.extend(f"--{boundary}\r\n".encode("utf-8"))
        body.extend(
            f'Content-Disposition: form-data; name="files"; filename="{filename}"\r\n'.encode(
                "utf-8"
            )
        )
        body.extend(b"Content-Type: application/octet-stream\r\n\r\n")
        body.extend(data)
        body.extend(b"\r\n")
    body.extend(f"--{boundary}--\r\n".encode("utf-8"))

    req = Request(
        f"{base}/api/upload",
        data=bytes(body),
        headers={"Content-Type": f"multipart/form-data; boundary={boundary}"},
        method="POST",
    )
    with urlopen(req, timeout=timeout) as response:
        return json.load(response)


def wait_ready(base: str, proc: subprocess.Popen, timeout: float = 25.0) -> None:
    deadline = time.time() + timeout
    last_error: Exception | None = None
    while time.time() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"el servidor terminó con código {proc.returncode}")
        try:
            if post(base, "ping", {}, timeout=2).get("ok"):
                return
        except (URLError, OSError, ValueError) as exc:
            last_error = exc
        time.sleep(0.2)
    raise RuntimeError(f"el servidor no respondió: {last_error}")


def run(base: str, app_dir: Path, data_dir: Path) -> str:
    status, html, _ = get(base, "/")
    assert status == 200 and b"Spritemap to Funky" in html, "la página principal no cargó"

    status, css, _ = get(base, "/style.css")
    assert status == 200 and len(css) > 100, "style.css no se sirvió"
    status, js, _ = get(base, "/app.js")
    assert status == 200 and b"uploadFiles" in js, "app.js no se sirvió"

    lang = post(base, "lang", {"path": str(app_dir / "assets" / "lang" / "es.xml")})
    assert lang["ok"] and lang["strings"].get("btn_export") == "Exportar", "i18n roto"

    scan = post(
        base,
        "scan",
        {
            "paths": [
                str(data_dir / "sprite" / "gf"),
                str(data_dir / "data" / "gf.xml"),
            ]
        },
    )
    assert scan["ok"], scan
    paths = scan["paths"]
    assert paths["anim_json"] and paths["atlas_json"] and paths["atlas_png"] and paths["xml"], paths
    assert len(scan["anims"]) == 11, f"se esperaban 11 animaciones, hay {len(scan['anims'])}"

    upload = multipart_upload(
        base,
        [
            ("Animation.json", data_dir / "sprite" / "gf" / "Animation.json"),
            ("spritemap1.json", data_dir / "sprite" / "gf" / "spritemap1.json"),
            ("spritemap1.png", data_dir / "sprite" / "gf" / "spritemap1.png"),
            ("gf.xml", data_dir / "data" / "gf.xml"),
        ],
    )
    assert upload["ok"] and len(upload["files"]) == 4, upload
    uploaded_paths = [
        f if isinstance(f, str) else f["path"] for f in upload["files"]
    ]
    uploaded_scan = post(base, "scan", {"paths": uploaded_paths})
    assert uploaded_scan["ok"], uploaded_scan
    paths = uploaded_scan["paths"]
    assert paths["anim_json"] and paths["atlas_json"] and paths["atlas_png"] and paths["xml"], paths
    anims = uploaded_scan["anims"]
    assert len(anims) == 11, f"tras subir, se esperaban 11 animaciones, hay {len(anims)}"

    preview = post(base, "preview", {"atlas_json": paths["atlas_json"]})
    assert preview["ok"], preview
    assert preview["width"] > 0 and preview["height"] > 0, preview
    assert preview["image"].startswith("data:image/png;base64,"), "preview sin data URL"

    cheer = next(a for a in anims if a["name"] == "cheer")
    started = post(
        base,
        "export_start",
        {
            "animation_path": paths["anim_json"],
            "atlas_json": paths["atlas_json"],
            "xml": paths["xml"],
            "anims": [{"name": "smoke", "source": cheer["source"], "indices": "0"}],
            "out_dir": "smoke",
            "export_frames": True,
        },
    )
    assert started["ok"] and started["started"], started

    deadline = time.time() + 90
    status_payload = {}
    while time.time() < deadline:
        status_payload = post(base, "export_status", {})
        if status_payload.get("done"):
            break
        time.sleep(0.2)
    else:
        raise RuntimeError(f"la exportación no terminó: {status_payload}")

    assert status_payload["code"] == 0, status_payload.get("log")
    assert status_payload["current"] == 1 and status_payload["total"] == 1, status_payload

    out_dir = Path(started["out_dir"])
    png = out_dir / "smoke" / "smoke_0000.png"
    assert png.is_file() and png.stat().st_size > 0, f"no se generó {png}"

    status_code, zip_data, _ = get(base, "/api/download?path=" + quote(started["out_dir"]))
    assert status_code == 200 and zip_data[:2] == b"PK", "descarga ZIP inválida"
    assert len(zip_data) > 100, "ZIP demasiado pequeño"

    return (
        f"{len(anims)} animaciones, preview {preview['width']}x{preview['height']}, "
        f"{png.name} ({png.stat().st_size} bytes), ZIP {len(zip_data)} bytes"
    )


def find_binary(app_dir: Path) -> Path | None:
    names = ["spritemap_funky.exe", "spritemap_funky"]
    for name in names:
        p = app_dir / name
        if p.is_file() and os.access(p, os.X_OK):
            return p
    roots = [app_dir / "target"]
    env_target = os.environ.get("CARGO_TARGET_DIR", "").strip()
    if env_target:
        roots.insert(0, Path(env_target))
    prefix = os.environ.get("PREFIX", "/data/data/com.termux/files/usr")
    roots.append(Path(prefix) / "tmp" / "spritemap-to-funky-target")
    for root in roots:
        for profile in ("release", "debug"):
            for name in names:
                p = root / profile / name
                if p.is_file() and os.access(p, os.X_OK):
                    return p
    found = shutil.which("spritemap_funky")
    return Path(found) if found else None


def main() -> int:
    parser = argparse.ArgumentParser(description="Smoke test de la UI de Spritemap to Funky")
    parser.add_argument("--port", type=int, default=0, help="0 = elegir uno libre")
    parser.add_argument("--binary", help="ruta a spritemap_funky (si se omite, se autodetecta)")
    parser.add_argument("--app-dir", help="raíz de la app o paquete (por defecto, este repo)")
    parser.add_argument("--data-dir", help="carpeta source_test (por defecto, APP/source_test)")
    parser.add_argument("--runner", choices=["python", "embedded"], default="python", help="python=ui/server.py, embedded=spritemap_funky ui")
    parser.add_argument("--keep-work", action="store_true", help="no borrar ui/.work")
    args = parser.parse_args()

    app_dir = Path(args.app_dir).resolve() if args.app_dir else APP
    data_dir = Path(args.data_dir).resolve() if args.data_dir else app_dir / "source_test"
    work_dir = app_dir / "ui" / ".work"

    if not (data_dir / "sprite" / "gf").is_dir():
        parser.error(f"no encuentro datos de prueba en {data_dir}")

    env = os.environ.copy()
    binary = Path(args.binary).resolve() if args.binary else find_binary(app_dir)
    if args.binary:
        env["SPRITEMAP_FUNKY_BIN"] = str(binary)

    port = args.port or free_port()
    base = f"http://127.0.0.1:{port}"

    if not args.keep_work:
        shutil.rmtree(work_dir, ignore_errors=True)

    log_path = Path(tempfile.gettempdir()) / f"spritemap_ui_smoke_{os.getpid()}.log"
    log_file = open(log_path, "w", encoding="utf-8")

    if args.runner == "embedded":
        if not binary:
            parser.error("--runner embedded requiere --binary o un binario autodetectable")
        cmd = [str(binary), "ui", "--host", "127.0.0.1", "--port", str(port), "--no-browser", "--work-dir", str(work_dir)]
        cwd = str(app_dir)
    else:
        cmd = [sys.executable, str(app_dir / "ui" / "server.py"), "--port", str(port), "--no-browser"]
        cwd = str(app_dir)

    proc = subprocess.Popen(
        cmd,
        cwd=cwd,
        env=env,
        stdout=log_file,
        stderr=subprocess.STDOUT,
    )

    ok = False
    try:
        wait_ready(base, proc)
        summary = run(base, app_dir, data_dir)
        ok = True
        print(f"OK: {summary}")
        return 0
    except Exception:
        traceback.print_exc()
        return 1
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=8)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
        log_file.close()

        if not ok and log_path.exists():
            print("\n--- log del servidor ---", file=sys.stderr)
            print(log_path.read_text(encoding="utf-8", errors="replace")[-4000:], file=sys.stderr)

        if not args.keep_work:
            shutil.rmtree(work_dir, ignore_errors=True)
        if ok:
            log_path.unlink(missing_ok=True)


if __name__ == "__main__":
    sys.exit(main())
