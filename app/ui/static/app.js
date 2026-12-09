const FALLBACK = {
  es: {
    app_title: "Spritemap to Funky",
    app_subtitle: "Backend Rust · UI web local",
    menu_language: "Idioma",
    btn_reset: "Limpiar",
    section_inputs: "Entradas",
    hint_inputs: "Sube una carpeta o carga archivos sueltos.",
    open_folder: "Abrir carpeta",
    open_files: "Abrir archivos",
    local_path_placeholder: "/ruta/al/proyecto (opcional)",
    scan: "Escanear",
    section_anims: "Animaciones",
    label_filter: "Filtro",
    button_all: "Seleccionar todo",
    button_none: "Deseleccionar todo",
    hint_no_anims: "Sin animaciones todavía. Carga un proyecto para empezar.",
    hint_no_matches: "Ninguna animación coincide con el filtro.",
    section_preview: "Preview",
    text_no_preview: "Sin preview cargado.",
    section_export: "Exportar",
    hint_export: "La salida se guarda dentro de ui/.work y se puede descargar en ZIP.",
    label_out: "Salida",
    label_outputs: "Salidas",
    label_export_frames: "Exportar frames PNG",
    label_export_ase: "Exportar .ase",
    label_aseprite_cli: "Aseprite CLI",
    btn_export: "Exportar",
    btn_download: "Descargar ZIP",
    section_log: "Log",
    label_anim_json: "Animation.json",
    label_atlas_json: "spritemap1.json",
    label_atlas_png: "Atlas PNG",
    label_anims_xml: "anims.xml",
    label_anims_json: "anims.json",
    label_exporting: "Exportando",
    log_no_anim_selected: "Selecciona al menos una animación.",
    log_no_preview_atlas_json: "No pude leer spritemap1.json para preview.",
    log_no_preview_both: "No hay atlas PNG ni spritemap1.json para preview.",
    log_no_preview_load: "No pude cargar atlas para preview.",
    log_export_running: "Export en progreso...",
    log_export_failed_code: "Export falló con código: ",
    log_export_done: "Exportación terminada.",
    log_ready: "Listo.",
    log_uploading: "Subiendo archivos...",
    log_uploaded: "Archivos subidos",
    log_scanning: "Escaneando...",
    log_detected: "Animaciones detectadas",
    log_no_project: "Carga Animation.json y spritemap1.json primero.",
    log_missing_outputs: "Activa al menos una salida (PNG o .ase).",
    log_backend_error: "Error del backend: ",
    log_upload_error: "No pude subir los archivos: ",
    log_reset: "Espacio de trabajo limpio.",
    log_selected: "seleccionadas",
  },
  en: {
    app_title: "Spritemap to Funky",
    app_subtitle: "Rust backend · local web UI",
    menu_language: "Language",
    btn_reset: "Clear",
    section_inputs: "Inputs",
    hint_inputs: "Upload a folder or pick individual files.",
    open_folder: "Open folder",
    open_files: "Open files",
    local_path_placeholder: "/path/to/project (optional)",
    scan: "Scan",
    section_anims: "Animations",
    label_filter: "Filter",
    button_all: "Select all",
    button_none: "Deselect all",
    hint_no_anims: "No animations yet. Load a project to start.",
    hint_no_matches: "No animations match the filter.",
    section_preview: "Preview",
    text_no_preview: "No preview loaded.",
    section_export: "Export",
    hint_export: "Output is saved inside ui/.work and can be downloaded as ZIP.",
    label_out: "Output",
    label_outputs: "Outputs",
    label_export_frames: "Export PNG frames",
    label_export_ase: "Export .ase",
    label_aseprite_cli: "Aseprite CLI",
    btn_export: "Export",
    btn_download: "Download ZIP",
    section_log: "Log",
    label_anim_json: "Animation.json",
    label_atlas_json: "spritemap1.json",
    label_atlas_png: "Atlas PNG",
    label_anims_xml: "anims.xml",
    label_anims_json: "anims.json",
    label_exporting: "Exporting",
    log_no_anim_selected: "Select at least one animation.",
    log_no_preview_atlas_json: "Could not read spritemap1.json for preview.",
    log_no_preview_both: "No atlas PNG or spritemap1.json for preview.",
    log_no_preview_load: "Could not load atlas for preview.",
    log_export_running: "Export in progress...",
    log_export_failed_code: "Export failed with code: ",
    log_export_done: "Export finished.",
    log_ready: "Ready.",
    log_uploading: "Uploading files...",
    log_uploaded: "Files uploaded",
    log_scanning: "Scanning...",
    log_detected: "Animations detected",
    log_no_project: "Load Animation.json and spritemap1.json first.",
    log_missing_outputs: "Enable at least one output (PNG or .ase).",
    log_backend_error: "Backend error: ",
    log_upload_error: "Could not upload files: ",
    log_reset: "Workspace cleared.",
    log_selected: "selected",
  },
};

const state = {
  lang: "es",
  strings: {},
  paths: {},
  anims: [],
  selected: new Set(),
  polling: false,
  lastOut: "",
};

const $ = (id) => document.getElementById(id);

function tr(key) {
  return (
    state.strings[key] ||
    FALLBACK[state.lang]?.[key] ||
    FALLBACK.es[key] ||
    key
  );
}

function setLog(text) {
  const el = $("log");
  el.textContent = text || "";
  el.scrollTop = el.scrollHeight;
}

function appendLog(line) {
  const el = $("log");
  el.textContent += (el.textContent ? "\n" : "") + line;
  el.scrollTop = el.scrollHeight;
}

async function api(command, payload = {}) {
  try {
    const response = await fetch(`/api/${command}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    return await response.json();
  } catch (error) {
    return { ok: false, error: String(error) };
  }
}

function applyI18n() {
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = tr(el.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
    el.placeholder = tr(el.dataset.i18nPlaceholder);
  });
  document.documentElement.lang = state.lang;
  document.title = tr("app_title");
}

async function loadLang(lang) {
  state.lang = lang === "en" ? "en" : "es";
  state.strings = {};
  localStorage.setItem("stf_lang", state.lang);

  try {
    const response = await fetch(`/assets/lang/${state.lang}.xml`);
    if (response.ok) {
      const text = await response.text();
      const doc = new DOMParser().parseFromString(text, "application/xml");
      if (!doc.querySelector("parsererror")) {
        doc.querySelectorAll("string").forEach((node) => {
          const key = node.getAttribute("key");
          if (key) {
            state.strings[key] = (node.textContent || "").trim();
          }
        });
      }
    }
  } catch (_) {
    // Los fallbacks cubren cualquier fallo.
  }

  applyI18n();
  renderPaths();
  renderAnims();
}

function suggestOut(paths) {
  let base = "";
  if (paths.anims_json) {
    base = paths.anims_json.split(/[\\/]/).pop().replace(/\.[^.]+$/, "");
  } else if (paths.xml) {
    base = paths.xml.split(/[\\/]/).pop().replace(/\.[^.]+$/, "");
  } else if (paths.anim_json) {
    const parts = paths.anim_json.split(/[\\/]/);
    base = parts[parts.length - 2] || "";
  }
  return base ? `out/${base}` : "out";
}

function applyProject(result) {
  state.paths = result.paths || {};
  state.anims = result.anims || [];
  state.selected = new Set(state.anims.map((_, index) => index));
  state.lastOut = "";

  $("btnDownload").classList.add("hidden");
  $("outDir").value = suggestOut(state.paths);

  renderPaths();
  renderAnims();
  loadPreview();
}

function renderPaths() {
  const container = $("paths");
  container.innerHTML = "";

  const labels = [
    ["anim_json", "label_anim_json"],
    ["atlas_json", "label_atlas_json"],
    ["atlas_png", "label_atlas_png"],
    ["xml", "label_anims_xml"],
    ["anims_json", "label_anims_json"],
  ];

  let found = 0;
  for (const [key, labelKey] of labels) {
    const value = state.paths[key];
    if (!value) continue;
    found += 1;
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.title = value;

    const label = document.createElement("b");
    label.textContent = tr(labelKey);
    const text = document.createElement("span");
    text.textContent = value.split(/[\\/]/).pop() || value;

    chip.append(label, text);
    container.appendChild(chip);
  }

  if (!found) {
    const empty = document.createElement("span");
    empty.className = "empty";
    empty.textContent = tr("hint_inputs");
    container.appendChild(empty);
  }
}

function renderAnims() {
  const container = $("animList");
  const filter = ($("filter").value || "").toLowerCase();
  container.innerHTML = "";

  const visible = [];
  state.anims.forEach((anim, index) => {
    const haystack = `${anim.name} ${anim.source}`.toLowerCase();
    if (!filter || haystack.includes(filter)) visible.push([anim, index]);
  });

  if (!visible.length) {
    const empty = document.createElement("p");
    empty.className = "empty";
    empty.textContent = state.anims.length ? tr("hint_no_matches") : tr("hint_no_anims");
    container.appendChild(empty);
  }

  for (const [anim, index] of visible) {
    const row = document.createElement("label");
    row.className = "anim-item";

    const check = document.createElement("input");
    check.type = "checkbox";
    check.checked = state.selected.has(index);
    check.addEventListener("change", () => {
      if (check.checked) state.selected.add(index);
      else state.selected.delete(index);
      updateAnimCount();
    });

    const name = document.createElement("span");
    name.className = "name";
    name.textContent = anim.name;

    const source = document.createElement("span");
    source.className = "source";
    source.textContent = `→ ${anim.source}`;

    row.append(check, name, source);

    if (anim.indices) {
      const indices = document.createElement("span");
      indices.className = "indices";
      indices.textContent = anim.indices;
      row.appendChild(indices);
    }

    container.appendChild(row);
  }

  updateAnimCount();
}

function updateAnimCount() {
  const total = state.anims.length;
  const selected = state.selected.size;
  $("animCount").textContent = total
    ? `${selected}/${total} ${tr("log_selected")}`
    : "";
}

async function loadPreview() {
  const container = $("preview");
  const info = $("previewInfo");
  info.textContent = "";
  container.innerHTML = "";

  const placeholder = document.createElement("span");
  placeholder.textContent = tr("text_no_preview");
  container.appendChild(placeholder);

  if (!state.paths.atlas_png && !state.paths.atlas_json) {
    return;
  }

  const result = await api("preview", {
    atlas_json: state.paths.atlas_json || "",
    atlas_png: state.paths.atlas_png || "",
  });

  if (result.ok && result.image) {
    const img = document.createElement("img");
    img.src = result.image;
    img.alt = "atlas";
    container.innerHTML = "";
    container.appendChild(img);
    info.textContent = `${result.width}×${result.height}`;
    return;
  }

  const reasonKey =
    result.reason === "atlas_json_error"
      ? "log_no_preview_atlas_json"
      : result.reason === "load_error"
        ? "log_no_preview_load"
        : "log_no_preview_both";
  placeholder.textContent = tr(reasonKey);
}

async function uploadFiles(fileList) {
  if (!fileList || !fileList.length) return;

  const form = new FormData();
  for (const file of fileList) {
    form.append("files", file, file.webkitRelativePath || file.name);
  }

  setLog(tr("log_uploading"));
  let result;
  try {
    const response = await fetch("/api/upload", { method: "POST", body: form });
    result = await response.json();
  } catch (error) {
    setLog(tr("log_upload_error") + error);
    return;
  }

  if (!result.ok) {
    setLog(tr("log_upload_error") + (result.error || ""));
    return;
  }

  applyProject(result);
  setLog(
    `${tr("log_uploaded")}: ${(result.files || []).length} · ` +
      `${tr("log_detected")}: ${state.anims.length}`,
  );
}

async function scanLocalPath() {
  const path = $("localPath").value.trim();
  if (!path) return;

  setLog(tr("log_scanning"));
  const result = await api("scan", { paths: [path] });
  if (!result.ok) {
    setLog(tr("log_backend_error") + (result.error || ""));
    return;
  }

  applyProject(result);
  setLog(`${tr("log_detected")}: ${state.anims.length}`);
}

function selectedAnims() {
  return [...state.selected]
    .sort((a, b) => a - b)
    .map((index) => state.anims[index])
    .filter(Boolean)
    .map((anim) => ({
      name: anim.name,
      source: anim.source,
      indices: anim.indices || "",
    }));
}

async function startExport() {
  if (state.polling) return;

  if (!state.paths.anim_json || !state.paths.atlas_json) {
    setLog(tr("log_no_project"));
    return;
  }

  const anims = selectedAnims();
  if (!anims.length) {
    setLog(tr("log_no_anim_selected"));
    return;
  }

  const exportFrames = $("exportFrames").checked;
  const exportAse = $("exportAse").checked;
  if (!exportFrames && !exportAse) {
    setLog(tr("log_missing_outputs"));
    return;
  }

  $("btnDownload").classList.add("hidden");
  $("progressWrap").classList.remove("hidden");
  $("progressBar").style.width = "0%";
  $("progressText").textContent = tr("log_export_running");
  setLog(tr("log_export_running"));

  const result = await api("export_start", {
    animation_path: state.paths.anim_json,
    atlas_json: state.paths.atlas_json,
    atlas_png: state.paths.atlas_png || "",
    xml: state.paths.xml || "",
    anims,
    out_dir: $("outDir").value.trim() || "out",
    export_frames: exportFrames,
    export_ase: exportAse,
    aseprite_path: $("aseprite").value.trim() || "aseprite",
  });

  if (!result.ok) {
    setLog(tr("log_backend_error") + (result.error || ""));
    $("progressWrap").classList.add("hidden");
    return;
  }

  state.lastOut = result.out_dir || "";
  state.polling = true;
  $("btnExport").disabled = true;
  pollExport();
}

async function pollExport() {
  const status = await api("export_status");

  if (!status.ok) {
    state.polling = false;
    $("btnExport").disabled = false;
    setLog(tr("log_backend_error") + (status.error || ""));
    return;
  }

  const total = status.total || 0;
  const current = status.current || 0;
  const percent = total > 0 ? Math.min(100, (current / total) * 100) : 0;
  $("progressBar").style.width = `${percent}%`;

  const label = status.anim
    ? `${tr("label_exporting")}: ${status.anim} ${current}/${total}`
    : `${tr("label_exporting")} ${current}/${total}`;
  $("progressText").textContent = label;

  if (!status.done) {
    setTimeout(pollExport, 350);
    return;
  }

  state.polling = false;
  $("btnExport").disabled = false;

  const log = status.log || "";
  if (status.code === 0) {
    const extra = `${tr("log_export_done")}\n${log}`.trim();
    setLog(extra);

    if (state.lastOut) {
      const download = $("btnDownload");
      download.href = `/api/download?path=${encodeURIComponent(state.lastOut)}`;
      download.classList.remove("hidden");
    }
  } else {
    setLog(
      `${tr("log_export_failed_code")}${status.code}\n${log}`.trim(),
    );
  }
}

async function resetWorkspace() {
  await fetch("/api/reset", { method: "POST" });
  state.paths = {};
  state.anims = [];
  state.selected = new Set();
  state.lastOut = "";
  $("outDir").value = "out";
  $("localPath").value = "";
  $("btnDownload").classList.add("hidden");
  $("progressWrap").classList.add("hidden");
  $("animList").innerHTML = "";
  const empty = document.createElement("p");
  empty.className = "empty";
  empty.textContent = tr("hint_no_anims");
  $("animList").appendChild(empty);
  renderPaths();
  updateAnimCount();
  $("previewInfo").textContent = "";
  $("preview").innerHTML = `<span>${tr("text_no_preview")}</span>`;
  setLog(tr("log_reset"));
}

function bindEvents() {
  $("btnFolder").addEventListener("click", () => $("dirInput").click());
  $("btnFiles").addEventListener("click", () => $("fileInput").click());

  $("dirInput").addEventListener("change", (event) => {
    uploadFiles(event.target.files);
    event.target.value = "";
  });
  $("fileInput").addEventListener("change", (event) => {
    uploadFiles(event.target.files);
    event.target.value = "";
  });

  $("btnScan").addEventListener("click", scanLocalPath);
  $("localPath").addEventListener("keydown", (event) => {
    if (event.key === "Enter") scanLocalPath();
  });

  $("filter").addEventListener("input", renderAnims);

  $("btnAll").addEventListener("click", () => {
    state.selected = new Set(state.anims.map((_, index) => index));
    renderAnims();
  });
  $("btnNone").addEventListener("click", () => {
    state.selected = new Set();
    renderAnims();
  });

  $("btnExport").addEventListener("click", startExport);
  $("btnReset").addEventListener("click", resetWorkspace);

  $("langSelect").addEventListener("change", (event) => {
    loadLang(event.target.value);
  });
}

async function init() {
  bindEvents();

  const stored = localStorage.getItem("stf_lang");
  const browserLang = (navigator.language || "es").toLowerCase().startsWith("en")
    ? "en"
    : "es";
  const lang = stored || browserLang;
  $("langSelect").value = lang;
  await loadLang(lang);

  const ping = await api("ping");
  if (ping.ok) {
    setLog(`${tr("log_ready")} · backend ${ping.version}`);
  } else {
    setLog(tr("log_backend_error") + (ping.error || ""));
  }
}

document.addEventListener("DOMContentLoaded", init);
