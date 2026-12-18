// Torq-i™ by <>SA-iLabs™: theme, connection test, module scan and the
// new-vehicle setup wizard. Everything here talks to the real adapter.
const { listen, emit } = window.__TAURI__.event;
import { addNotification } from "./features.js";

const $ = (id) => document.getElementById(id);
const esc = (s) =>
  String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

const PROTOCOLS = {
  0: "Automatic",
  1: "SAE J1850 PWM (41.6 kbaud)",
  2: "SAE J1850 VPW (10.4 kbaud)",
  3: "ISO 9141-2 (5 baud init)",
  4: "ISO 14230-4 KWP (5 baud init)",
  5: "ISO 14230-4 KWP (fast init)",
  6: "ISO 15765-4 CAN (11 bit, 500 kbaud)",
  7: "ISO 15765-4 CAN (29 bit, 500 kbaud)",
  8: "ISO 15765-4 CAN (11 bit, 250 kbaud)",
  9: "ISO 15765-4 CAN (29 bit, 250 kbaud)",
};

// ---------------------------------------------------------------- theme

function setTheme(theme) {
  document.documentElement.dataset.theme = theme;
  localStorage.setItem("torqi.theme", theme);
  const box = $("theme-light");
  if (box) box.checked = theme === "light";
  const btn = $("tq-theme-toggle");
  if (btn) btn.title = theme === "light" ? "Switch to dark mode" : "Switch to light mode";
  window.dispatchEvent(new CustomEvent("torqi-theme", { detail: theme }));
}

function addThemeButton() {
  const sidebar = document.querySelector(".sidebar");
  if (!sidebar || $("tq-theme-toggle")) return;
  const btn = document.createElement("button");
  btn.id = "tq-theme-toggle";
  btn.className = "tq-theme-toggle";
  btn.innerHTML =
    '<svg class="tq-sun" viewBox="0 0 24 24" width="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg>' +
    '<svg class="tq-moon" viewBox="0 0 24 24" width="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/></svg>';
  btn.addEventListener("click", () =>
    setTheme(document.documentElement.dataset.theme === "light" ? "dark" : "light"),
  );
  sidebar.appendChild(btn);
}

// ---------------------------------------------------------------- helpers

function linkReportHtml(r) {
  const ok = r.vehicleResponding && r.stability >= 90;
  const warn = r.vehicleResponding && !ok;
  const cls = ok ? "tq-good" : warn ? "tq-warn" : "tq-bad";
  return `
    <div class="tq-verdict ${cls}">${esc(r.verdict)}</div>
    <div class="tq-kv">
      <span>Adapter</span><b>${esc(r.adapter || "unknown")}</b>
      <span>Port</span><b>${esc(r.port)}</b>
      <span>Battery voltage</span><b>${esc(r.voltage || "n/a")}</b>
      <span>Protocol</span><b>${esc(r.protocol || "n/a")}</b>
      <span>Requests answered</span><b>${r.succeeded} / ${r.rounds} (${r.stability.toFixed(0)}%)</b>
      <span>Response time</span><b>${r.succeeded ? `${r.minMs} / ${r.avgMs} / ${r.maxMs} ms (min / avg / max)` : "n/a"}</b>
    </div>`;
}

function moduleCodesHtml(codes) {
  if (!codes.length) return '<div class="tq-clean">No fault codes stored.</div>';
  return (
    '<table class="tq-codes"><thead><tr><th>Code</th><th>Status</th><th>Description</th></tr></thead><tbody>' +
    codes
      .map(
        (c) => `<tr class="${c.active ? "tq-active" : ""}">
          <td><b>${esc(c.code)}</b>${c.failureType ? `<span class="tq-ft">-${esc(c.failureType)}</span>` : ""}</td>
          <td>${esc(c.status)}</td>
          <td>${esc(c.description || "Manufacturer specific: see the service information for this module.")}</td>
        </tr>`,
      )
      .join("") +
    "</tbody></table>"
  );
}

let lastScan = null;

function renderModules(scan) {
  lastScan = scan;
  const list = $("modules-list");
  $("modules-progress").style.display = "none";
  $("btn-scan-modules").disabled = !window.connected;
  $("btn-export-modules").disabled = !scan || !scan.modules.length;
  $("modules-status").textContent = scan.message.toUpperCase();
  if (!scan.supported) {
    list.innerHTML = "";
    return;
  }
  if (!scan.modules.length) {
    list.innerHTML =
      '<div class="tq-panel">No module answered at the known addresses. Make sure the ignition is ON. Some manufacturers use addresses a generic tool cannot reach.</div>';
    return;
  }
  list.innerHTML = scan.modules
    .map(
      (m, i) => `
      <div class="tq-module ${m.codes.length ? "tq-has-codes" : ""}">
        <div class="tq-module-head">
          <div>
            <div class="tq-module-name">${esc(m.system)}</div>
            <div class="tq-module-sub">${esc(m.ecuName || "")} ${m.ecuName ? "·" : ""} ${m.bits29 ? "29 bit" : "11 bit"} ${esc(m.tx)} → ${esc(m.rx)} ${m.service ? "· " + esc(m.service) : ""}</div>
          </div>
          <div class="tq-module-count">${m.codes.length} code${m.codes.length === 1 ? "" : "s"}</div>
          <button class="btn tq-clear" data-i="${i}" ${m.service ? "" : "disabled"}>CLEAR CODES</button>
        </div>
        ${m.note ? `<div class="tq-note">${esc(m.note)}</div>` : moduleCodesHtml(m.codes)}
      </div>`,
    )
    .join("");
  list.querySelectorAll(".tq-clear").forEach((btn) =>
    btn.addEventListener("click", () => {
      const m = lastScan.modules[+btn.dataset.i];
      if (!confirm(`Clear all fault codes stored in "${m.system}"?\n\nOnly do this after the fault is repaired. Turn the engine OFF (ignition ON) first.`)) return;
      btn.disabled = true;
      btn.textContent = "CLEARING…";
      emit("clear-module-codes", { tx: m.tx, rx: m.rx, bits29: m.bits29, system: m.system });
    }),
  );
}

function startModuleScan() {
  if (!window.connected) {
    addNotification("NOT CONNECTED", "Connect to the vehicle first.");
    return;
  }
  $("btn-scan-modules").disabled = true;
  $("modules-progress").style.display = "flex";
  $("modules-progress-fill").style.width = "0%";
  $("modules-progress-label").textContent = "Starting…";
  emit("scan-modules");
}

// ---------------------------------------------------------------- wizard

const wiz = { step: 1, kind: null, port: null, active: false };

function showStep(n) {
  wiz.step = n;
  document.querySelectorAll(".tq-step").forEach((s) => (s.style.display = +s.dataset.step === n ? "block" : "none"));
  document.querySelectorAll("#tq-steps span").forEach((s) => {
    const k = +s.dataset.step;
    s.className = k < n ? "done" : k === n ? "current" : "";
  });
}

function openWizard() {
  wiz.active = true;
  $("tq-wizard").style.display = "flex";
  if (window.connected) {
    showStep(4);
    runWizardTest();
  } else showStep(1);
}

function closeWizard() {
  wiz.active = false;
  $("tq-wizard").style.display = "none";
}

function searchForAdapter() {
  $("tq-port-list").innerHTML = '<div class="tq-searching"><div class="tq-spinner small"></div>Searching USB, Bluetooth and WiFi…</div>';
  $("tq-use-port").disabled = true;
  wiz.port = null;
  emit("get-serial-ports", { wifiAddress: $("tq-wifi-address").value.trim() });
}

function renderWizardPorts(payload) {
  if (!wiz.active || wiz.step !== 2 || !payload) return;
  const ports = payload.ports || [];
  const preferred = ports.filter((p) => !wiz.kind || p.kind === wiz.kind || (wiz.kind !== "WIFI" && p.kind === "SERIAL"));
  const shown = preferred.length ? preferred : ports;
  const list = $("tq-port-list");
  if (!shown.length) {
    list.innerHTML = payload.scanning
      ? '<div class="tq-searching"><div class="tq-spinner small"></div>Searching…</div>'
      : `<div class="tq-empty">No adapter found. ${
          wiz.kind === "BLUETOOTH"
            ? "Pair it in Bluetooth settings first."
            : wiz.kind === "WIFI"
              ? "Join the adapter's WiFi network, check the address, then search again."
              : "Check the cable and that the adapter's driver is installed (CH340 / FTDI / CP210x)."
        }</div>`;
    return;
  }
  list.innerHTML = shown
    .map(
      (p, i) => `<label class="tq-port ${p.isElm ? "elm" : ""}">
        <input type="radio" name="tq-port" value="${i}" ${p.isElm && !wiz.port ? "checked" : ""} />
        <span class="tq-tag">${esc(p.kind)}</span>
        <b>${esc(p.name)}</b>
        <span class="tq-port-state">${payload.scanning ? "checking…" : p.isElm ? `ELM327 answered${p.baudRate ? " at " + p.baudRate + " baud" : ""}` : "no ELM327 reply"}</span>
      </label>`,
    )
    .join("");
  const pick = () => {
    const sel = list.querySelector("input:checked");
    wiz.port = sel ? shown[+sel.value] : null;
    $("tq-use-port").disabled = !wiz.port;
  };
  list.querySelectorAll("input").forEach((r) => r.addEventListener("change", pick));
  pick();
}

function connectFromWizard() {
  if (!wiz.port) return;
  showStep(3);
  $("tq-connect-retry").style.display = "none";
  $("tq-connect-status").textContent =
    "Opening " + wiz.port.name + " and trying every OBD-II protocol. This can take up to a minute on older cars.";
  document.querySelector('.tq-step[data-step="3"] .tq-spinner').style.display = "block";
  const sel = $("serial-port-selected");
  sel.textContent = wiz.port.name;
  sel.dataset.value = wiz.port.name;
  const baud = wiz.port.baudRate || 38400;
  $("baud-rate-selected").textContent = baud;
  $("btn-connect").disabled = true;
  emit("connect-elm", { serialPort: wiz.port.name, baudRate: baud, protocol: 0 });
}

function runWizardTest() {
  $("tq-test-spinner").style.display = "block";
  $("tq-test-report").innerHTML = "<p class='tq-live'>Sending 10 requests to the vehicle and timing each answer…</p>";
  $("tq-test-next").disabled = true;
  emit("run-link-test", "10");
}

function renderVehicle() {
  const v = window.torqiVehicle;
  const s = window.torqiStatus || {};
  $("tq-vehicle").innerHTML = `
    <div class="tq-kv">
      <span>Vehicle</span><b>${v ? esc(`${v.year || ""} ${v.make} ${v.model}`.trim()) : "Not reported by the vehicle"}</b>
      <span>VIN</span><b>${v ? esc(v.vin) : "Not reported (common on pre-2005 vehicles)"}</b>
      <span>Protocol</span><b>${esc(PROTOCOLS[s.protocol] || "Detected automatically")}</b>
      <span>Adapter port</span><b>${esc(s.serialPort || "")}</b>
    </div>
    <p class="tq-note">${
      s.protocol >= 6
        ? "This is a CAN vehicle: Torq-i can read the engine, transmission, ABS, ESP, airbag and other modules directly."
        : "This vehicle does not use CAN. Engine and emissions codes are read through standard OBD-II; other modules need a manufacturer tool."
    }</p>`;
}

// ---------------------------------------------------------------- wiring

window.addEventListener("DOMContentLoaded", () => {
  addThemeButton();
  setTheme(localStorage.getItem("torqi.theme") || "dark");
  $("theme-light")?.addEventListener("change", (e) => setTheme(e.target.checked ? "light" : "dark"));

  $("btn-bt-pair").addEventListener("click", () => emit("open-bluetooth-settings"));
  $("tq-bt-pair").addEventListener("click", () => emit("open-bluetooth-settings"));
  $("btn-wifi-add").addEventListener("click", () => {
    document.querySelector("#refresh-serial-ports svg")?.classList.add("spinning");
    emit("get-serial-ports", { wifiAddress: $("wifi-address").value.trim() });
  });

  $("btn-link-test").addEventListener("click", () => {
    $("btn-link-test").disabled = true;
    const panel = $("link-test-panel");
    panel.style.display = "block";
    panel.innerHTML = "<p class='tq-live'>Testing the connection: 10 timed requests…</p>";
    emit("run-link-test", "10");
  });

  $("btn-scan-modules").addEventListener("click", startModuleScan);
  $("btn-export-modules").addEventListener("click", async () => {
    if (!lastScan) return;
    const { save } = window.__TAURI__.dialog;
    const { writeFile } = window.__TAURI__.fs;
    const path = await save({
      title: "Save module report",
      defaultPath: "torqi-module-report.json",
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!path) return;
    const report = { app: "Torq-i™ by <>SA-iLabs™", date: new Date().toISOString(), vehicle: window.torqiVehicle || null, ...lastScan };
    await writeFile(path, new TextEncoder().encode(JSON.stringify(report, null, 2)));
    addNotification("REPORT SAVED", path);
  });

  // Wizard
  $("btn-onboard").addEventListener("click", openWizard);
  $("tq-wizard-close").addEventListener("click", closeWizard);
  document.querySelectorAll(".tq-choice").forEach((b) =>
    b.addEventListener("click", () => {
      wiz.kind = b.dataset.kind;
      $("tq-find-title").textContent =
        { USB: "Finding your USB adapter", BLUETOOTH: "Finding your Bluetooth adapter", WIFI: "Finding your WiFi adapter" }[wiz.kind];
      $("tq-bt-help").style.display = wiz.kind === "BLUETOOTH" ? "flex" : "none";
      $("tq-wifi-help").style.display = wiz.kind === "WIFI" ? "flex" : "none";
      showStep(2);
      searchForAdapter();
    }),
  );
  $("tq-search").addEventListener("click", searchForAdapter);
  $("tq-use-port").addEventListener("click", connectFromWizard);
  $("tq-connect-retry").addEventListener("click", connectFromWizard);
  $("tq-test-again").addEventListener("click", runWizardTest);
  $("tq-test-next").addEventListener("click", () => {
    showStep(5);
    renderVehicle();
  });
  $("tq-vehicle-next").addEventListener("click", () => {
    showStep(6);
    $("tq-scan-fill").style.width = "0%";
    $("tq-scan-label").textContent = "Starting…";
    $("tq-scan-summary").innerHTML = "";
    $("tq-finish").disabled = true;
    startModuleScan();
  });
  $("tq-finish").addEventListener("click", () => {
    closeWizard();
    document.querySelector('.sidebar-button[data-screen="modules"]')?.click();
  });

  // First run: offer the setup.
  if (!localStorage.getItem("torqi.onboarded")) {
    localStorage.setItem("torqi.onboarded", "1");
    setTimeout(openWizard, 600);
  }
});

listen("update-serial-ports", (e) => renderWizardPorts(e.payload));

listen("connection-status", (e) => {
  const p = e.payload;
  if (p.connected) window.torqiStatus = p;
  if (!wiz.active || wiz.step !== 3) return;
  if (p.connected) {
    showStep(4);
    setTimeout(runWizardTest, 1500);
  } else if (p.message) {
    document.querySelector('.tq-step[data-step="3"] .tq-spinner').style.display = "none";
    $("tq-connect-status").textContent = p.message;
    $("tq-connect-retry").style.display = "inline-block";
  }
});

listen("vehicle-details", (e) => {
  window.torqiVehicle = e.payload;
  if (wiz.active && wiz.step === 5) renderVehicle();
});

listen("link-test-result", (e) => {
  const r = e.payload;
  $("btn-link-test").disabled = !window.connected;
  const panel = $("link-test-panel");
  panel.style.display = "block";
  panel.innerHTML = linkReportHtml(r);
  if (wiz.active && wiz.step === 4) {
    $("tq-test-spinner").style.display = "none";
    $("tq-test-report").innerHTML = linkReportHtml(r);
    $("tq-test-next").disabled = !r.vehicleResponding;
  }
});

listen("module-scan-progress", (e) => {
  const { done, total, system } = e.payload;
  const pct = total ? Math.round((done / total) * 100) : 0;
  const label = done >= total ? "Finishing…" : `Checking ${system} (${done + 1} of ${total})`;
  $("modules-progress").style.display = "flex";
  $("modules-progress-fill").style.width = pct + "%";
  $("modules-progress-label").textContent = label;
  if (wiz.active && wiz.step === 6) {
    $("tq-scan-fill").style.width = pct + "%";
    $("tq-scan-label").textContent = label;
  }
});

listen("module-scan-result", (e) => {
  const scan = e.payload;
  renderModules(scan);
  if (wiz.active && wiz.step === 6) {
    $("tq-scan-fill").style.width = "100%";
    $("tq-scan-label").textContent = "Done";
    $("tq-scan-summary").innerHTML = `<div class="tq-verdict ${scan.supported ? "tq-good" : "tq-warn"}">${esc(scan.message)}</div>
      <div class="tq-kv">${scan.modules
        .map((m) => `<span>${esc(m.system)}</span><b>${m.codes.length ? m.codes.map((c) => esc(c.code)).join(", ") : "no codes"}</b>`)
        .join("")}</div>`;
    $("tq-finish").disabled = false;
  }
  emit("get-dtcs");
});

listen("clear-module-result", (e) => {
  addNotification(e.payload.ok ? "CODES CLEARED" : "CLEAR FAILED", e.payload.message);
  if (e.payload.ok) startModuleScan();
  else renderModules(lastScan);
});

listen("clear-dtcs-result", (e) => {
  addNotification(e.payload.ok ? "CODES CLEARED" : "CLEAR FAILED", e.payload.message);
  if (e.payload.ok) setTimeout(() => emit("get-dtcs"), 800);
});

// ---------------------------------------------------------------- updates
// New versions are published as GitHub Releases. The download is signed and
// checked against the key built into the app before it is installed.

async function checkForUpdates(manual) {
  const status = $("tq-update-status");
  const updater = window.__TAURI__.updater;
  if (!updater) return;
  if (manual && status) status.textContent = "Checking…";
  try {
    const update = await updater.check();
    if (!update) {
      if (manual && status) status.textContent = "You have the latest version.";
      return;
    }
    if (status) status.textContent = `Version ${update.version} is available.`;
    const go = confirm(
      `Torq-i™ ${update.version} is available (you have ${update.currentVersion}).\n\n` +
        (update.body ? update.body.slice(0, 600) + "\n\n" : "") +
        "Download and install it now? Torq-i will restart.",
    );
    if (!go) return;
    if (status) status.textContent = "Downloading…";
    await update.downloadAndInstall();
    await window.__TAURI__.process.relaunch();
  } catch (err) {
    console.warn("update check failed", err);
    if (manual && status) status.textContent = "Could not reach the update server. Check your internet connection.";
  }
}

window.addEventListener("DOMContentLoaded", async () => {
  try {
    const v = await window.__TAURI__.app.getVersion();
    if ($("tq-version")) $("tq-version").textContent = "VERSION " + v;
  } catch {}
  $("tq-check-update")?.addEventListener("click", () => checkForUpdates(true));
  setTimeout(() => checkForUpdates(false), 10000);
});
