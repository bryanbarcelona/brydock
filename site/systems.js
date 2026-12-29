// Offers the download for the visitor's system, with links to the other two.
// Without scripts, or on anything else, the page stays as written: Windows.
(() => {
  const release = "https://github.com/bryanbarcelona/brydock/releases/latest/download/";
  const systems = {
    windows: {
      name: "Windows",
      file: "BryDock-setup.exe",
      needs: "Windows 10 or 11",
      warning: "The installer is not code-signed yet. If Windows warns you, choose <b>More info</b>, then <b>Run anyway</b>.",
    },
    mac: {
      name: "macOS",
      file: "BryDock.dmg",
      needs: "macOS 10.15 or newer, Apple silicon or Intel",
      warning: "BryDock is not signed by Apple. If macOS blocks it, open <b>System Settings</b>, <b>Privacy &amp; Security</b>, then <b>Open Anyway</b>.",
    },
    linux: {
      name: "Linux",
      file: "BryDock.AppImage",
      needs: "64-bit Linux, as an AppImage",
      warning: "Allow the file to run as a program (in its properties, or <b>chmod +x</b>), then open it.",
    },
  };
  const agent = navigator.userAgent;
  // Phones and tablets name Linux or Mac too, and can run neither build.
  const touch = /Android|iPhone|iPad|Mobile/.test(agent) || navigator.maxTouchPoints > 1 && /Mac/.test(agent);
  const own = touch ? "windows" : /Mac OS X/.test(agent) ? "mac" : /Linux/.test(agent) ? "linux" : "windows";

  const system = systems[own];
  document.querySelector(".download").href = release + system.file;
  document.getElementById("system").textContent = `Download for ${system.name}`;
  document.getElementById("needs").textContent = system.needs;
  document.getElementById("warning").innerHTML = system.warning;

  const others = Object.keys(systems).filter((key) => key !== own);
  document.querySelectorAll(".others a").forEach((link, i) => {
    link.textContent = systems[others[i]].name;
    link.href = release + systems[others[i]].file;
  });
})();
