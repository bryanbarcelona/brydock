// Points of light that drift upward and link up when they pass close to each
// other or to the pointer.
const canvas = document.getElementById("field");
const paint = canvas.getContext("2d");
const still = matchMedia("(prefers-reduced-motion: reduce)");
const COLOURS = ["34, 211, 238", "139, 92, 246", "248, 250, 252"];
const REACH = 130;
const pointer = { x: -1000, y: -1000 };
let points = [];
let previous = 0;

const point = () => ({
  x: Math.random() * innerWidth,
  y: Math.random() * innerHeight,
  dx: (Math.random() - 0.5) * 22,
  dy: -8 - Math.random() * 22,
  size: 1 + Math.random() * 1.8,
  colour: COLOURS[Math.floor(Math.random() * COLOURS.length)],
});

function resize() {
  const scale = devicePixelRatio;
  canvas.width = innerWidth * scale;
  canvas.height = innerHeight * scale;
  paint.setTransform(scale, 0, 0, scale, 0, 0);
  // As dense on a phone as on a wide screen, within reason.
  points = Array.from({ length: Math.min(110, Math.round((innerWidth * innerHeight) / 14000)) }, point);
  draw(0);
}

function line(from, to, strength) {
  paint.strokeStyle = `rgba(${from.colour}, ${strength})`;
  paint.beginPath();
  paint.moveTo(from.x, from.y);
  paint.lineTo(to.x, to.y);
  paint.stroke();
}

function draw(seconds) {
  paint.clearRect(0, 0, innerWidth, innerHeight);
  points.forEach((a, index) => {
    a.x = (a.x + a.dx * seconds + innerWidth) % innerWidth;
    a.y = (a.y + a.dy * seconds + innerHeight) % innerHeight;
    paint.fillStyle = `rgba(${a.colour}, 0.65)`;
    paint.beginPath();
    paint.arc(a.x, a.y, a.size, 0, Math.PI * 2);
    paint.fill();
    for (const b of points.slice(index + 1)) {
      const apart = Math.hypot(a.x - b.x, a.y - b.y);
      if (apart < REACH) line(a, b, 0.18 * (1 - apart / REACH));
    }
    const near = Math.hypot(a.x - pointer.x, a.y - pointer.y);
    if (near < REACH * 1.5) line(a, pointer, 0.5 * (1 - near / (REACH * 1.5)));
  });
}

function frame(time) {
  // A tab left in the background resumes where it was, without a jump.
  draw(Math.min((time - previous) / 1000, 0.05));
  previous = time;
  if (!still.matches) requestAnimationFrame(frame);
}

addEventListener("resize", resize);
addEventListener("pointermove", (event) => Object.assign(pointer, { x: event.clientX, y: event.clientY }));
document.addEventListener("pointerleave", () => Object.assign(pointer, { x: -1000, y: -1000 }));
still.addEventListener("change", () => still.matches || requestAnimationFrame(frame));
// The colours circling the download button are still too.
const ring = document.querySelector(".download svg");
if (still.matches) ring?.pauseAnimations();

resize();
if (!still.matches) requestAnimationFrame(frame);
