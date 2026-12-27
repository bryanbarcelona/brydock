// The headline's letters fly in from all over and settle into one place. Hovering
// then washes the Mako colours through them from left to right.
const title = document.querySelector("h1");
const MAKO = ["#8b5cf6", "#357ba3", "#38aaac", "#79d6ae"].map((colour) => colour.match(/\w\w/g).map((part) => parseInt(part, 16)));
const lines = title.innerText.split("\n");
const count = lines.join("").replaceAll(" ", "").length;
let index = 0;

// The colour at a point along the palette, from 0 to 1.
function shade(at) {
  const step = at * (MAKO.length - 1);
  const from = Math.min(Math.floor(step), MAKO.length - 2);
  return `rgb(${MAKO[from].map((part, i) => Math.round(part + (MAKO[from + 1][i] - part) * (step - from))).join(" ")})`;
}

const spread = (range) => (Math.random() - 0.5) * 2 * range;
const span = (className, ...children) => {
  const node = Object.assign(document.createElement("span"), { className });
  node.append(...children);
  return node;
};

const letter = (character) => {
  const node = span("letter", character);
  const style = {
    "--x": `${spread(40)}vw`,
    "--y": `${spread(35)}vh`,
    "--spin": `${spread(140)}deg`,
    "--order": index,
    "--shade": shade(index / (count - 1)),
  };
  for (const [name, value] of Object.entries(style)) node.style.setProperty(name, value);
  index += 1;
  return node;
};

// Screen readers get the sentence, not the loose letters. Words are kept whole.
title.setAttribute("aria-label", lines.join(" "));
title.replaceChildren(
  ...lines.map((line) => {
    const words = line.split(" ").map((word) => span("word", ...[...word].map(letter)));
    const row = span("line", ...words.flatMap((word, i) => (i ? [" ", word] : [word])));
    row.setAttribute("aria-hidden", "true");
    return row;
  }),
);
