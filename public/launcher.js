// Install, start and remove buttons. Inside the BryDock app they drive the Rust
// side; in a browser there is nothing to drive, and titles keep their links.
const tauri = window.__TAURI__?.core;
const apps = new Map();

const element = (tag, props) => Object.assign(document.createElement(tag), props);

function label(app) {
  if (app.doing) return app.doing;
  if (app.error) return "Try again";
  if (app.installed === undefined) return "Checking…";
  if (!app.installed && app.systems && !app.available) return `${app.systems.join(" and ")} only`;
  if (!app.installed) return app.unfinished ? "Resume download" : "Install";
  return app.latest && app.latest !== app.installed ? "Update" : "Play";
}

// Binary units, as Windows counts them, with a decimal only where it says something.
function measure(bytes) {
  const units = ["bytes", "KB", "MB", "GB"];
  let unit = 0;
  while (bytes >= 1023.95 && unit < units.length - 1) {
    bytes /= 1024;
    unit += 1;
  }
  return `${Math.round(bytes * 10) / 10} ${units[unit]}`;
}

// Figures and labels that follow the newest release. The catalogue's own stand in
// until that is known.
const facts = {
  size: (app) => (app.size ? measure(app.size) : app.listed.size),
  disk: (app) => (app.disk ? measure(app.disk) : ""),
  version: (app) => app.latest ?? "",
  platform: (app) => app.systems?.join(", ") || app.listed.platform,
  // Below 1.0 is a beta; from 1.0 a title needs no label.
  status: (app) => (app.latest ? (app.latest.startsWith("0.") ? "Beta" : "") : app.listed.status),
};

function draw(app) {
  for (const node of document.querySelectorAll("[data-fact]")) {
    if (node.dataset.of === app.name) node.textContent = facts[node.dataset.fact](app);
  }
  app.views = app.views.filter((view) => view.box.isConnected || !view.drawn);
  for (const view of app.views) {
    view.drawn = true;
    view.main.textContent = label(app);
    const unavailable = !app.installed && app.systems && !app.available;
    view.main.disabled = Boolean(app.doing) || app.installed === undefined || Boolean(unavailable);
    view.main.style.setProperty("--done", `${app.done}%`);
    view.main.title = app.error;
    const removable = app.installed || app.unfinished;
    view.remove.hidden = !removable || Boolean(app.doing);
    const verb = app.installed ? "uninstall" : "discard";
    const idle = app.installed ? "Uninstall" : "Discard download";
    view.remove.textContent = app.confirming ? `Click again to ${verb}` : idle;
    // Offered while confirming, and only where there is something to keep.
    view.keep.hidden = !app.confirming || !app.installed || !app.keeps;
    view.keep.querySelector("input").checked = app.keep;
  }
}

function set(app, changes) {
  Object.assign(app, changes);
  draw(app);
}

// The featured carousel holds still while something is being installed or removed.
function busy(app, doing, done = 0) {
  set(app, { doing, done, error: "", confirming: false });
  dispatchEvent(new CustomEvent("dock:busy", { detail: { name: app.name, busy: Boolean(doing) } }));
}

// Apps can be removed from Windows while the launcher is open, so keep looking.
async function refresh(app) {
  if (app.doing) return;
  const installed = await tauri.invoke("installed_version", { name: app.name });
  const unfinished = await tauri.invoke("unfinished", { name: app.name });
  if (app.doing) return;
  if (installed !== app.installed) set(app, { installed, unfinished, error: "", confirming: false });
  else if (unfinished !== app.unfinished) set(app, { unfinished });
}

async function fail(app, error) {
  console.error(error);
  busy(app, "");
  // A download that stopped can be resumed, so the button should say so.
  await refresh(app).catch(console.error);
  set(app, { error: String(error) });
}

async function press(app) {
  const name = app.name;
  try {
    const wanted = label(app);
    await refresh(app);
    // What was on the button may no longer be true; show that instead of acting.
    if (wanted !== "Try again" && label(app) !== wanted) return;
    if (wanted === "Play") {
      await tauri.invoke("launch", { name });
      return;
    }
    busy(app, "Starting…");
    const progress = new tauri.Channel();
    progress.onmessage = (message) => {
      if (message.step === "installing") return set(app, { doing: "Installing…", done: 100 });
      const checking = message.step === "checking";
      const done = Math.floor(((checking ? message.done : message.received) / message.total) * 100);
      set(app, { doing: `${checking ? "Checking" : "Downloading"} ${done}%`, done });
    };
    const installed = await tauri.invoke("install", { name, progress });
    Object.assign(app, { installed, latest: installed, unfinished: false });
    busy(app, "");
  } catch (error) {
    fail(app, error);
  }
}

// The confirmation lapses, giving time to read the choice beside it.
function arm(app) {
  clearTimeout(app.timer);
  app.timer = setTimeout(() => set(app, { confirming: false }), 8000);
}

async function remove(app) {
  if (!app.confirming) {
    set(app, { confirming: true, keep: false });
    arm(app);
    return;
  }
  clearTimeout(app.timer);
  try {
    busy(app, "Uninstalling…");
    await tauri.invoke("uninstall", { name: app.name, keep: app.keep });
    Object.assign(app, { installed: null, unfinished: false });
    busy(app, "");
  } catch (error) {
    fail(app, error);
  }
}

function track(title) {
  const name = title.name;
  let app = apps.get(name);
  if (app) return app;
  app = { name, views: [], installed: undefined, latest: null, size: null, disk: null, listed: { size: title.size ?? "", status: title.status ?? "", platform: title.platform ?? "" }, systems: null, available: true, unfinished: false, doing: "", done: 0, error: "", keep: false };
  // What uninstalling could leave in place, if the player asks.
  app.keeps = title.game ? "Keep save games" : title.app.data?.length ? "Keep my settings" : "";
  apps.set(name, app);
  refresh(app).catch((error) => fail(app, error));
  const check = () =>
    tauri.invoke("latest_release", { name }).then(
      ({ version, size, disk, systems, available }) => set(app, { latest: version, size, disk, systems, available }),
      (error) => console.warn(error),
    );
  check();
  // New releases show up without restarting BryDock.
  setInterval(check, 3 * 60 * 60 * 1000);
  setInterval(() => refresh(app).catch(console.error), 2000);
  return app;
}

/** A span holding one of a title's facts, kept current inside the app. */
export function fact(title, name) {
  const node = element("span", { className: name, textContent: title[name] ?? "" });
  if (tauri && (title.app || title.game)) {
    Object.assign(node.dataset, { fact: name, of: title.name });
    node.textContent = facts[name](track(title));
  }
  return node;
}

/** Controls for a title the app can install, or null where it cannot. */
export function installControls(title, className) {
  if (!tauri || !(title.app || title.game)) return null;
  const app = track(title);
  const main = element("button", { type: "button", className });
  const removeButton = element("button", { type: "button", className: "remove" });
  const box = element("span", { className: "controls" });
  const input = element("input", { type: "checkbox" });
  const keep = element("label", { className: "keep toggle" });
  keep.append(input, element("i", {}), element("span", { textContent: app.keeps }));
  input.addEventListener("change", () => {
    set(app, { keep: input.checked });
    arm(app);
  });
  box.append(main, removeButton, keep);
  main.addEventListener("click", () => press(app));
  removeButton.addEventListener("click", () => remove(app));
  app.views.push({ box, main, remove: removeButton, keep, drawn: false });
  draw(app);
  return box;
}

// The launcher's header carries the window buttons and keeps the webview's menu out of sight.
if (tauri) {
  const frame = window.__TAURI__.window.getCurrentWindow();
  document.documentElement.classList.add("app");
  for (const button of document.querySelectorAll("[data-window]")) {
    button.hidden = false;
    button.addEventListener("click", () => frame[button.dataset.window]());
  }
  addEventListener("contextmenu", (event) => {
    if (!event.target.closest("input")) event.preventDefault();
  });
}

// Links to other sites open in the browser, not inside the launcher.
if (tauri) {
  addEventListener("click", (event) => {
    const link = event.target.closest("a[data-external]");
    if (!link) return;
    event.preventDefault();
    tauri.invoke("open_link", { url: link.href }).catch(console.error);
  });
}

// Offered only by an installed launcher.
const uninstallDock = document.getElementById("remove-dock");
if (tauri) {
  tauri.invoke("can_remove_dock").then((can) => (document.getElementById("remove-row").hidden = !can));
  uninstallDock.addEventListener("click", () => {
    if (uninstallDock.dataset.confirm) return tauri.invoke("remove_dock");
    uninstallDock.dataset.confirm = "yes";
    uninstallDock.textContent = "Click again to uninstall";
    setTimeout(() => {
      delete uninstallDock.dataset.confirm;
      uninstallDock.textContent = "Uninstall BryDock";
    }, 4000);
  });
}
