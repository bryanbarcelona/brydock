import { art } from "/art.js";
import { installControls, fact } from "/launcher.js";

const make = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};
const icon = (brand) => make("img", { src: brand.icon, alt: "" });
const word = (brand) =>
  make("span", { className: brand.serif ? "word serif" : "word" }, make("b", { textContent: brand.strong }), brand.light);
const picture = (src, className) => make("img", { src, alt: "", className });
// The banner slot prefers widescreen art, then poster art beside a blurred copy
// of itself, then the division's moving art.
function backdrop(title, brand) {
  if (title.banner) return [picture(title.banner, "full")];
  if (title.cover) return [picture(title.cover, "wash"), picture(title.cover, "key-art")];
  return [art(brand.id)];
}

// `action` overrides the label of a title that cannot be fetched; "" drops it.
function action(title) {
  if (!title.url && title.action === "") return "";
  const link = make("a", { className: "action", textContent: title.url ? "Download" : (title.action ?? "Coming soon") });
  if (title.url) link.href = title.url;
  else link.setAttribute("aria-disabled", "true");
  return link;
}

const slug = (title) => title.name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
const page = (title) => `#title/${slug(title)}`;
// A package is installed from a terminal: each way is a bar that copies itself.
function commandBar(command, label = "") {
  const hint = make("small", { textContent: "Copy" });
  const bar = make(
    "button",
    { type: "button", className: "command" },
    ...(label ? [make("span", { textContent: label })] : []),
    make("code", { textContent: command }),
    hint,
  );
  bar.addEventListener("click", async () => {
    await navigator.clipboard.writeText(command);
    hint.textContent = "Copied";
    setTimeout(() => (hint.textContent = "Copy"), 2000);
  });
  return bar;
}
const controls = (title, className = "action") =>
  title.install ? "" : (installControls(title, className) ?? action(title));
const external = ({ label, url }) => {
  const link = make("a", { href: url, textContent: label, target: "_blank", rel: "noopener" });
  link.dataset.external = "";
  return link;
};

function product(title, brand) {
  const about = (title.about ?? [title.summary]).map((text) => make("p", { textContent: text }));
  const facts = [
    ["Studio", `${brand.strong}${brand.light}`],
    ["Price", title.price],
    ["Platform", fact(title, "platform")],
    ["Version", fact(title, "version")],
    ["Download", fact(title, "size")],
    ["Installed", fact(title, "disk")],
    ["Status", fact(title, "status")],
  ].filter(([, value]) => value);
  const zoom = document.querySelector(".zoom");
  const shots = (title.screenshots ?? []).map((shot) => {
    const button = make("button", { type: "button", title: shot.caption }, picture(shot.src, ""));
    button.addEventListener("click", () => {
      zoom.replaceChildren(picture(shot.src, ""));
      zoom.showModal();
    });
    return make("figure", {}, button, make("figcaption", { textContent: shot.caption }));
  });
  return [
    make("a", { className: "back", href: "#home", textContent: "← Back to the store" }),
    make(
      "div",
      { className: "stage" },
      make(
        "article",
        { className: "slide on" },
        ...backdrop(title, brand),
        make(
          "div",
          { className: "copy" },
          make("p", { className: "studio" }, icon(brand), word(brand)),
          make("h1", { textContent: title.name }),
          make("p", { className: "summary", textContent: title.summary }),
          controls(title),
        ),
      ),
    ),
    make(
      "div",
      { className: "details" },
      make(
        "div",
        {},
        ...(title.install
          ? [
              make("h2", { textContent: "Install" }),
              ...title.install.map((way) => commandBar(way.command, way.label)),
              make("p", { className: "links" }, ...title.links.map(external)),
            ]
          : []),
        ...(title.skill
          ? [
              make("h2", { textContent: "Claude Code skill" }),
              make("p", { textContent: title.skill.note }),
              ...title.skill.commands.map((command) => commandBar(command)),
            ]
          : []),
        make("h2", { textContent: "About" }),
        ...about,
        ...(title.features
          ? [make("h2", { textContent: "What it does" }), make("ul", {}, ...title.features.map((text) => make("li", { textContent: text })))]
          : []),
      ),
      make("dl", {}, ...facts.flatMap(([term, value]) => [make("dt", { textContent: term }), make("dd", {}, value)])),
    ),
    ...(shots.length ? [make("h2", { textContent: "Screenshots" }), make("div", { className: "shots" }, ...shots)] : []),
  ];
}

// `#title/<name>` shows that title's page in place of the store.
// The backdrop takes its colour from whichever division is in view.
const tint = (brand) => (document.documentElement.dataset.tint = brand);

function route(titles, brands) {
  const title = titles.find((t) => page(t) === location.hash);
  const view = document.querySelector(".product");
  view.replaceChildren(...(title ? product(title, brands[title.brand]) : []));
  view.hidden = !title;
  const settings = location.hash === "#settings";
  document.querySelector(".settings").hidden = !settings;
  document.querySelector(".gear").ariaCurrent = settings ? "page" : null;
  if (title) tint(title.brand);
  else dispatchEvent(new Event("dock:store"));
  document.querySelector(".hero").hidden = Boolean(title) || settings;
  document.querySelector(".shelves").hidden = Boolean(title) || settings;
  const section = !title && !settings && document.getElementById(location.hash.slice(1));
  if (section) section.scrollIntoView();
  else document.querySelector(".page").scrollTo({ top: 0, behavior: "instant" });
}

function hero(titles, brands) {
  const stage = document.querySelector(".stage");
  const picker = document.querySelector(".picker");
  const slides = [];
  const buttons = [];
  let current = 0;
  const show = (index) => {
    current = index;
    slides.forEach((slide, i) => slide.classList.toggle("on", i === index));
    buttons.forEach((button, i) => button.classList.toggle("on", i === index));
    if (!location.hash.startsWith("#title/")) tint(titles[index].brand);
  };
  titles.forEach((title, index) => {
    const brand = brands[title.brand];
    const slide = make(
      "article",
      { className: "slide" },
      ...backdrop(title, brand),
      make(
        "div",
        { className: "copy" },
        make("p", { className: "studio" }, icon(brand), word(brand)),
        make("h1", {}, make("a", { href: page(title), textContent: title.name })),
        make("p", { className: "summary", textContent: title.summary }),
        controls(title),
        make("a", { className: "more", href: page(title), textContent: "Details" }),
      ),
    );
    const button = make("button", { type: "button", title: title.name, ariaLabel: title.name }, make("i"));
    button.addEventListener("click", () => show(index));
    button.addEventListener("animationend", () => show((current + 1) % titles.length));
    slides.push(slide);
    buttons.push(button);
    stage.append(slide);
    picker.append(make("li", {}, button));
  });
  show(0);
  addEventListener("dock:store", () => show(current));
  addEventListener("dock:busy", ({ detail }) => {
    document.querySelector(".hero").classList.toggle("busy", detail.busy);
    const index = titles.findIndex((title) => title.name === detail.name);
    if (detail.busy && index >= 0) show(index);
  });
}

function tile(title, brand) {
  const cover = make(
    "div",
    { className: "cover" },
    title.cover ? picture(title.cover, "poster") : art(brand.id),
    icon(brand),
    ...(title.install ? [make("strong", { textContent: title.name })] : []),
    make("span", { className: "badge" }, fact(title, "status")),
  );
  cover.addEventListener("pointermove", (event) => {
    const box = cover.getBoundingClientRect();
    cover.style.setProperty("--ry", `${((event.clientX - box.left) / box.width - 0.5) * 12}deg`);
    cover.style.setProperty("--rx", `${(0.5 - (event.clientY - box.top) / box.height) * 12}deg`);
  });
  cover.addEventListener("pointerleave", () => cover.removeAttribute("style"));
  const node = make(
    "article",
    { className: "tile" },
    make("a", { href: page(title), ariaLabel: title.name }, cover),
    make("h3", {}, make("a", { href: page(title), textContent: title.name })),
    make("p", { className: "meta" }, fact(title, "platform"), fact(title, "size")),
  );
  const install = installControls(title, "action small");
  if (install) node.append(install);
  else if (title.url) node.append(make("a", { href: title.url, textContent: "Download" }));
  node.dataset.search = `${title.name} ${brand.strong}${brand.light} ${brand.nav}`.toLowerCase();
  return node;
}

function render({ brands, titles }) {
  const byId = Object.fromEntries(brands.map((brand) => [brand.id, brand]));
  const nav = document.querySelector(".rail nav");
  const shelves = document.querySelector(".shelves");
  for (const brand of brands) {
    nav.append(make("a", { href: `#${brand.id}` }, icon(brand), brand.nav));
    shelves.append(
      make(
        "section",
        { className: "shelf", id: brand.id },
        make("header", {}, make("h2", {}, word(brand)), make("span", { textContent: brand.line })),
        make("div", { className: "grid" }, ...titles.filter((t) => t.brand === brand.id).map((t) => tile(t, brand))),
      ),
    );
  }
  hero(titles.filter((title) => title.featured !== false), byId);

  const mark = () => {
    for (const link of nav.children) link.ariaCurrent = link.hash === location.hash ? "page" : null;
  };
  addEventListener("hashchange", () => {
    mark();
    route(titles, byId);
  });
  mark();

  const empty = make("p", { className: "empty", textContent: "Nothing matches that search.", hidden: true });
  shelves.append(empty);
  route(titles, byId);
  document.getElementById("search").addEventListener("input", (event) => {
    const query = event.target.value.trim().toLowerCase();
    const away = location.hash.startsWith("#title/") || location.hash === "#settings";
    if (away) location.hash = "home";
    let found = 0;
    for (const shelf of shelves.querySelectorAll(".shelf")) {
      let shown = 0;
      for (const node of shelf.querySelectorAll(".tile")) {
        node.hidden = !node.dataset.search.includes(query);
        if (!node.hidden) shown++;
      }
      shelf.hidden = !shown;
      found += shown;
    }
    if (!away) document.querySelector(".hero").hidden = Boolean(query);
    empty.hidden = found > 0;
  });
}

// In the app the catalogue and its art come from the download site. The art this
// build carries is only for when the site cannot be reached.
async function load() {
  const tauri = window.__TAURI__?.core;
  let data;
  let site = "";
  let offline = "";
  if (tauri) {
    const store = await tauri.invoke("catalog");
    data = JSON.parse(store.json);
    if (store.fresh) site = store.site;
    else offline = store.site;
  } else {
    const response = await fetch("/catalog.json", { cache: "no-cache" });
    if (!response.ok) throw new Error(`catalog.json: ${response.status}`);
    data = await response.json();
  }
  const locate = async (path) => {
    if (!path) return path;
    if (site) return site + path;
    if (!offline) return path;
    const local = await fetch(path, { method: "HEAD" }).catch(() => null);
    return local?.ok && local.headers.get("content-type")?.startsWith("image/") ? path : offline + path;
  };
  await Promise.all([
    ...data.brands.map(async (brand) => (brand.icon = await locate(`/img/marks/${brand.mark}.svg`))),
    ...data.titles.flatMap((title) => [
      ...["cover", "banner"].map(async (key) => (title[key] = await locate(title[key]))),
      ...(title.screenshots ?? []).map(async (shot) => (shot.src = await locate(shot.src))),
    ]),
  ]);
  return data;
}

load()
  .then(render)
  .catch((error) => {
    console.error(error);
    document.querySelector(".shelves").textContent = "The store could not be loaded. Check your internet connection and restart BryDock.";
  });
