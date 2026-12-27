// The three promises and the picture below them arrive as they scroll into view,
// after the top of the page has introduced itself.
const list = document.querySelector(".promises");

function arrive(node, share, wait) {
  node.classList.add("waiting");
  setTimeout(() => {
    new IntersectionObserver(([entry], watcher) => {
      if (!entry.isIntersecting) return;
      node.classList.replace("waiting", "arrived");
      watcher.disconnect();
    }, { threshold: share }).observe(node);
  }, wait);
}

arrive(list, 0.4, 1200);
arrive(document.querySelector(".shot"), 0.15, 1700);

// The bars of the chart bounce to new heights on hover. Leaving plays the same
// movement backwards, from wherever it has got to.
const HEIGHTS = [
  [1, 1.8, 1.1, 1.45],
  [1, 0.6, 1.15, 0.85],
  [1, 1.5, 0.75, 1.25],
];
const calm = matchMedia("(prefers-reduced-motion: reduce)");

for (const card of list.children) {
  const movements = [...card.querySelectorAll(".bar")].map((bar, index) => {
    const movement = bar.animate(
      HEIGHTS[index % HEIGHTS.length].map((height) => ({ transform: `scaleY(${height})` })),
      { duration: 650, fill: "both", easing: "ease-in-out" },
    );
    movement.pause();
    return movement;
  });
  const run = (rate) => {
    if (calm.matches) return;
    for (const movement of movements) {
      movement.playbackRate = rate;
      // play() would jump to the other end once an end has been reached.
      if (rate > 0 ? movement.currentTime < 650 : movement.currentTime > 0) movement.play();
    }
  };
  card.addEventListener("pointerenter", () => run(1));
  card.addEventListener("pointerleave", () => run(-1));
}
