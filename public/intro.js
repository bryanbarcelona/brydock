// The BryDock mark assembles in 3D: the frame turns in, the bar slides under, the arrow docks.
import { loading, ready } from "/update.js";

const overlay = document.getElementById("intro");
const name = overlay.querySelector(".intro-name");
const SEEN = "brydock-intro-seen";
const LENGTH = 4.2;
const line = overlay.querySelector(".loading i");
const words = overlay.querySelector(".loading p");
let loaded = false;
ready.finally(() => (loaded = true));
let stop = null;

const clamp = (v) => Math.min(Math.max(v, 0), 1);
const span = (t, from, to) => 1 - (1 - clamp((t - from) / (to - from))) ** 4;

function finish() {
  sessionStorage.setItem(SEEN, "1");
  overlay.classList.add("leaving");
  setTimeout(() => {
    stop?.();
    stop = null;
    overlay.hidden = true;
  }, 600);
}

async function play() {
  stop?.();
  stop = null;
  overlay.hidden = false;
  overlay.classList.remove("leaving");
  name.classList.remove("shown");
  try {
    stop = await buildScene(overlay.querySelector("canvas"));
  } catch (error) {
    console.error("intro unavailable", error);
    finish();
  }
}

async function buildScene(canvas) {
  const THREE = await import("three");
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(30, 1, 0.1, 100);
  const key = new THREE.DirectionalLight(0xffffff, 2.2);
  key.position.set(-3, 4, 6);
  scene.add(key, new THREE.AmbientLight(0xffffff, 0.9));

  // Coordinates follow the 112 x 112 artwork: x right, y down.
  const X = (x) => x - 56;
  const Y = (y) => 56 - y;
  const rounded = (path, x, y, w, h, r) => {
    path.moveTo(X(x + r), Y(y));
    path.lineTo(X(x + w - r), Y(y));
    path.quadraticCurveTo(X(x + w), Y(y), X(x + w), Y(y + r));
    path.lineTo(X(x + w), Y(y + h - r));
    path.quadraticCurveTo(X(x + w), Y(y + h), X(x + w - r), Y(y + h));
    path.lineTo(X(x + r), Y(y + h));
    path.quadraticCurveTo(X(x), Y(y + h), X(x), Y(y + h - r));
    path.lineTo(X(x), Y(y + r));
    path.quadraticCurveTo(X(x), Y(y), X(x + r), Y(y));
    return path;
  };
  const emblem = new THREE.Group();
  emblem.scale.setScalar(0.025);
  emblem.position.y = 0.6;
  scene.add(emblem);
  const solid = (shape, color) => {
    const geometry = new THREE.ExtrudeGeometry(shape, {
      depth: 12, bevelThickness: 1, bevelSize: 0.8, bevelSegments: 3, curveSegments: 24,
    });
    geometry.translate(0, 0, -6);
    const mesh = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color, roughness: 0.45, metalness: 0.15 }));
    emblem.add(mesh);
    return mesh;
  };

  const ring = rounded(new THREE.Shape(), -5, -5, 122, 122, 29);
  ring.holes.push(rounded(new THREE.Path(), 5, 5, 102, 102, 19));
  const frame = solid(ring, 0x94a3b8);
  const bar = solid(rounded(new THREE.Shape(), 22, 76, 68, 14, 7), 0x64748b);
  const triangle = new THREE.Shape();
  triangle.moveTo(X(56), Y(26));
  triangle.lineTo(X(78), Y(58));
  triangle.lineTo(X(34), Y(58));
  const arrow = solid(triangle, 0xe2e8f0);

  const resize = () => {
    const { clientWidth: width, clientHeight: height } = overlay;
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.position.z = 14 * Math.max(1, 0.7 / camera.aspect);
    camera.updateProjectionMatrix();
  };
  resize();
  addEventListener("resize", resize);

  const clock = new THREE.Clock();
  let done = false;
  renderer.setAnimationLoop(() => {
    const t = clock.getElapsedTime();
    const f = span(t, 0, 1.4);
    frame.scale.setScalar(0.2 + 0.8 * f);
    frame.rotation.y = (1 - f) * -Math.PI;
    const b = span(t, 0.6, 1.5);
    bar.visible = t > 0.6;
    bar.position.x = (1 - b) * -260;
    const a = span(t, 1.1, 2.0);
    arrow.visible = t > 1.1;
    arrow.position.y = (1 - a) * 230;
    arrow.rotation.y = (1 - a) * Math.PI * 2;
    // the bar gives a little as the arrow lands
    bar.position.y = t > 1.6 ? -Math.sin(clamp((t - 1.6) / 0.5) * Math.PI) * 5 : 0;
    emblem.rotation.y = Math.sin(t * 0.8) * 0.18 * span(t, 1.8, 3);
    if (t > 2.0) name.classList.add("shown");
    renderer.render(scene, camera);
    // The line follows the intro but holds short of the end until the work is done.
    const share = clamp(t / LENGTH);
    line.style.transform = `scaleX(${loaded ? share : Math.min(share, 0.9)})`;
    words.textContent = loading.text;
    if (t > LENGTH && loaded && !done) {
      done = true;
      finish();
    }
  });

  return () => {
    renderer.setAnimationLoop(null);
    removeEventListener("resize", resize);
    scene.traverse((o) => {
      o.geometry?.dispose();
      o.material?.dispose();
    });
    renderer.dispose();
  };
}

// Nobody skips the start-up screen; `?debug` adds Skip, Escape and Replay.
const query = new URLSearchParams(location.search);
if (query.has("debug")) {
  const skip = overlay.querySelector(".intro-skip");
  skip.hidden = false;
  document.getElementById("replay").hidden = false;
  skip.addEventListener("click", finish);
  addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !overlay.hidden) finish();
  });
}
document.getElementById("replay").addEventListener("click", play);

const forced = query.has("intro");
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
if (forced || (!calm && !sessionStorage.getItem(SEEN))) play();
