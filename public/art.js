// Moving cover art, drawn in code, one motif per division, echoing its mark.
const TAU = Math.PI * 2;

const motifs = {
  // BryPulse: stacked heartbeat traces.
  games(g, w, h, t) {
    for (let row = 0; row < 9; row++) {
      g.strokeStyle = `hsl(350 80% ${40 + row * 3}% / ${0.15 + row * 0.08})`;
      g.lineWidth = 2;
      g.beginPath();
      for (let x = 0; x <= w; x += 4) {
        const beat = (x / w - ((t * 0.12 + row * 0.07) % 1.4) + 0.2) * 14;
        const y = h * (0.14 + row * 0.085) - Math.sin(beat * 3) * Math.exp(-beat * beat) * h * 0.14;
        x ? g.lineTo(x, y) : g.moveTo(x, y);
      }
      g.stroke();
    }
  },
  // BryBytes: a drifting field of rounded blocks.
  software(g, w, h, t) {
    const size = Math.max(w, h) / 9;
    for (let col = 0; col * size < w; col++) {
      const drift = (t * (12 + (col % 3) * 9)) % size;
      for (let row = -1; row * size < h; row++) {
        const wave = Math.sin(col * 1.7 + row * 2.3 + t * 0.8);
        g.fillStyle = `hsl(162 60% 55% / ${Math.max(0.03, wave * 0.45)})`;
        g.beginPath();
        g.roundRect(col * size + 4, row * size + drift + 4, size - 8, size - 8, size * 0.2);
        g.fill();
      }
    }
  },
  // BryPy: lines of code scrolling by.
  dev(g, w, h, t) {
    const line = Math.max(w, h) / 18;
    const shift = t * 9;
    const first = Math.floor(shift / line);
    for (let row = first; (row - first) * line < h + line; row++) {
      const y = row * line - shift;
      let x = w * (0.08 + (Math.abs(row * 7) % 3) * 0.07);
      for (let word = 0; word < 1 + (Math.abs(row * 5) % 4); word++) {
        const length = w * (0.07 + (Math.abs((row + 3) * (word + 2) * 13) % 17) / 100);
        g.fillStyle = `hsl(${325 + word * 14} 75% 68% / ${0.14 + (word % 2) * 0.16})`;
        g.beginPath();
        g.roundRect(x, y, length, line * 0.34, line * 0.17);
        g.fill();
        x += length + line * 0.4;
      }
    }
  },
  // BryCast: rings broadcasting outward.
  streaming(g, w, h, t) {
    const reach = Math.hypot(w, h) * 0.75;
    for (let i = 0; i < 8; i++) {
      const k = (i / 8 + t * 0.07) % 1;
      g.strokeStyle = `hsl(217 90% 65% / ${(1 - k) * 0.7})`;
      g.lineWidth = 2 + k * 10;
      g.beginPath();
      g.arc(w * 0.68, h * 0.4, k * reach, 0, TAU);
      g.stroke();
    }
  },
  // BryVory: slow projector beams.
  pictures(g, w, h, t) {
    for (let i = 0; i < 6; i++) {
      const sway = Math.sin(t * 0.25 + i * 1.9) * 0.35;
      const x = w * (0.5 + sway + (i - 2.5) * 0.12);
      const beam = g.createLinearGradient(0, 0, 0, h);
      beam.addColorStop(0, "hsl(40 80% 72% / 0.22)");
      beam.addColorStop(1, "hsl(40 80% 72% / 0)");
      g.fillStyle = beam;
      g.beginPath();
      g.moveTo(w * 0.5, -h * 0.1);
      g.lineTo(x - w * 0.07, h);
      g.lineTo(x + w * 0.07, h);
      g.fill();
    }
  },
};

const live = new Set();
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
const onScreen = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    isIntersecting ? live.add(target) : live.delete(target);
    if (isIntersecting) draw(target, 4);
  }
});

function draw(canvas, t) {
  const { clientWidth: w, clientHeight: h } = canvas;
  if (!w || !h) return;
  const ratio = Math.min(devicePixelRatio, 1.5);
  if (canvas.width !== Math.round(w * ratio)) {
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
  }
  const g = canvas.getContext("2d");
  g.setTransform(ratio, 0, 0, ratio, 0, 0);
  g.clearRect(0, 0, w, h);
  motifs[canvas.dataset.motif](g, w, h, t);
}

export function art(motif) {
  const canvas = document.createElement("canvas");
  canvas.dataset.motif = motif;
  onScreen.observe(canvas);
  return canvas;
}

function frame(ms) {
  for (const canvas of live) {
    if (canvas.isConnected && canvas.checkVisibility({ visibilityProperty: true })) draw(canvas, ms / 1000);
  }
  requestAnimationFrame(frame);
}
if (!calm) requestAnimationFrame(frame);
