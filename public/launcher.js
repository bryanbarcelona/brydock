// Install, start and remove buttons. Inside the BryDock app they drive the Rust
// side; in a browser there is nothing to drive, and titles keep their links.
const tauri = window.__TAURI__?.core;
const apps = new Map();

const element = (tag, props) => Object.assign(document.createElement(tag), props);

function label(app) {
  if (app.doing) return app.doing;
  if (app.error) return "Try again";
  if (app.installed === undefined) return "Checking…";
  if (!app.installed) return "Install";
  return app.latest && app.latest !== app.installed ? "Update" : "Play";
}

function draw(app) {
  app.views = app.views.filter((view) => view.box.isConnected || !view.drawn);
  for (const view of app.views) {
    view.drawn = true;
    view.main.textContent = label(app);
    view.main.disabled = Boolean(app.doing) || app.installed === undefined;
    view.main.style.setProperty("--done", `${app.done}%`);
    view.main.title = app.error;
    view.remove.hidden = !app.installed || Boolean(app.doing);
    view.remove.textContent = app.confirming ? "Click again to uninstall" : "Uninstall";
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
  if (!app.doing && installed !== app.installed) set(app, { installed, error: "", confirming: false });
}

async function fail(app, error) {
  console.error(error);
  busy(app, "");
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
      const done = Math.floor((message.received / message.total) * 100);
      set(app, { doing: `Downloading ${done}%`, done });
    };
    const installed = await tauri.invoke("install", { name, progress });
    Object.assign(app, { installed, latest: installed });
    busy(app, "");
  } catch (error) {
    fail(app, error);
  }
}

async function remove(app) {
  if (!app.confirming) {
    set(app, { confirming: true });
    setTimeout(() => set(app, { confirming: false }), 4000);
    return;
  }
  try {
    busy(app, "Uninstalling…");
    await tauri.invoke("uninstall", { name: app.name });
    app.installed = null;
    busy(app, "");
  } catch (error) {
    fail(app, error);
  }
}

function track(name) {
  let app = apps.get(name);
  if (app) return app;
  app = { name, views: [], installed: undefined, latest: null, doing: "", done: 0, error: "" };
  apps.set(name, app);
  refresh(app).catch((error) => fail(app, error));
  const check = () =>
    tauri.invoke("latest_version", { name }).then(
      (latest) => set(app, { latest }),
      (error) => console.warn(error),
    );
  check();
  // New releases show up without restarting BryDock.
  setInterval(check, 3 * 60 * 60 * 1000);
  setInterval(() => refresh(app).catch(console.error), 2000);
  return app;
}

/** Controls for a title the app can install, or null where it cannot. */
export function installControls(title, className) {
  if (!tauri || !title.app) return null;
  const app = track(title.name);
  const main = element("button", { type: "button", className });
  const removeButton = element("button", { type: "button", className: "remove" });
  const box = element("span", { className: "controls" });
  box.append(main, removeButton);
  main.addEventListener("click", () => press(app));
  removeButton.addEventListener("click", () => remove(app));
  app.views.push({ box, main, remove: removeButton, drawn: false });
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
