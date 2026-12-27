// BryDock's own updates: a button, an "update automatically" switch, and the
// start-up work the intro waits for.
const tauri = window.__TAURI__?.core;
const AUTO = "brydock-auto-update";
const EVERY = 3 * 60 * 60 * 1000;

/** What the intro's loading line shows. */
export const loading = { text: "Getting everything ready" };

const button = document.getElementById("dock-update");
const auto = document.getElementById("auto-update");
const gear = document.querySelector(".gear");
let offered = null;

function offer(version) {
  offered = version;
  button.textContent = version ? `Update to ${version}` : "Check for updates";
  button.classList.toggle("ready", Boolean(version));
  // A dot on the gear says there is something waiting in Settings.
  gear.classList.toggle("ready", Boolean(version));
}

// A slow or absent network must not hold up the start.
const within = (ms, work) =>
  Promise.race([work, new Promise((_, reject) => setTimeout(() => reject(new Error("timed out")), ms))]);

async function look() {
  offer(await within(6000, tauri.invoke("check_dock_update")));
}

async function install() {
  button.disabled = true;
  const progress = new tauri.Channel();
  progress.onmessage = (percent) => {
    loading.text = `Updating BryDock ${percent}%`;
    button.textContent = `Updating ${percent}%`;
  };
  try {
    await tauri.invoke("update_dock", { progress });
  } catch (error) {
    console.error(error);
    button.disabled = false;
    button.textContent = "Update failed, try again";
    button.title = String(error);
  }
}

async function start() {
  gear.hidden = false;
  auto.checked = localStorage.getItem(AUTO) === "on";
  auto.addEventListener("change", () => {
    localStorage.setItem(AUTO, auto.checked ? "on" : "off");
    // Switching it on takes a waiting update straight away.
    if (auto.checked && offered) install();
  });
  button.addEventListener("click", async () => {
    if (offered) return install();
    button.disabled = true;
    button.textContent = "Checking…";
    try {
      await look();
      if (!offered) button.textContent = "Up to date";
    } catch (error) {
      console.warn(error);
      button.textContent = "Could not check";
    }
    button.disabled = false;
  });
  // Later checks only offer the update: restarting mid-use would be rude.
  setInterval(() => look().catch(console.warn), EVERY);

  const version = await window.__TAURI__.app.getVersion();
  document.getElementById("dock-version").textContent = `BryDock ${version}`;
  loading.text = "Checking for updates";
  try {
    await look();
    if (offered && auto.checked) {
      loading.text = "Updating BryDock";
      await install();
    }
  } catch (error) {
    console.warn(error);
  }
  loading.text = "Getting your library ready";
}

export const ready = tauri ? start() : Promise.resolve();
