import { createRequire } from "node:module";
import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";

const requireDashboard = createRequire(new URL("../../dashboard/package.json", import.meta.url));
const { createElement } = requireDashboard("react");
const { renderToStaticMarkup } = requireDashboard("react-dom/server");
const output = new URL("../private/icons/", import.meta.url);
rmSync(output, { recursive: true, force: true });
mkdirSync(output, { recursive: true });
function render(name, size, svg) {
  const png = fileURLToPath(new URL(`${name}.png`, output));
  execFileSync("rsvg-convert", ["--width", size, "--height", size, "-o", png], { input: svg });
}
const neutral = "ecece6", active = "000000", muted = "9a9ea6";
const score = [muted, "3ddc84", "ffcc33", "ff6b5e"];
const glyphs = {
  bulb: ["LightbulbFilament", "fill", [active]], "bulb-off": ["Lightbulb"],
  eye: ["Eye", "regular", [active, neutral]], bluetooth: ["Bluetooth"], optical: ["Waveform"],
  charge: ["Lightning", "fill", score], rest: ["Moon", "fill", score],
  effort: ["Heartbeat", "fill", [muted, "5b9dff"]],
  sun: ["Sun"], cloud: ["Cloud"], "cloud-sun": ["CloudSun"], fog: ["CloudFog"],
  rain: ["CloudRain"], snow: ["CloudSnow"], storm: ["CloudLightning"], unknown: ["Question"],
  down: ["CaretDown", "regular", [muted]], stale: ["ClockCounterClockwise", "regular", [muted]],
  warning: ["WarningCircle", "fill", ["ff8a7a"]],
  close: ["X"], play: ["Play", "fill"], pause: ["Pause", "fill"],
};
for (const [kind, [name, weight = "regular", colours = [neutral]]] of Object.entries(glyphs)) {
  const module = await import(new URL(`../../dashboard/node_modules/@phosphor-icons/react/dist/csr/${name}.es.js`, import.meta.url));
  for (const ink of colours) {
    const svg = renderToStaticMarkup(createElement(module[`${name}Icon`], { size: 256, weight, color: `#${ink}` }));
    render(`${kind}-${ink}`, "256", svg);
  }
}

function arc(radius, width, colour, start, end) {
  const point = (angle) => [150 + radius * Math.cos(angle * Math.PI / 180), 150 + radius * Math.sin(angle * Math.PI / 180)];
  const [x1, y1] = point(start), [x2, y2] = point(end);
  return `<path d="M${x1},${y1} A${radius},${radius} 0 ${end - start > 180 ? 1 : 0} 1 ${x2},${y2}" fill="none" stroke="${colour}" stroke-width="${width}"/>`;
}
const circle = (r, width, colour) => `<circle cx="150" cy="150" r="${r}" fill="none" stroke="${colour}" stroke-width="${width}"/>`;
let frame = circle(130, 1, "#075874") + circle(107, 1, "#12627a") + circle(78, 1.5, "#0875a0") + circle(69, 0.8, "#0b536a");
for (let i = 0; i < 4; i++) frame += arc(143, 0.7, "#12627a", 4 + i * 90, 88 + i * 90);
for (let i = 0; i < 72; i++) {
  const a = i * Math.PI / 36, outer = i % 6 === 0 ? 139 : 136;
  frame += `<path d="M${150 + 132 * Math.cos(a)},${150 + 132 * Math.sin(a)} L${150 + outer * Math.cos(a)},${150 + outer * Math.sin(a)}" stroke="${i % 6 === 0 ? "#00dbe8" : "#145773"}" stroke-width="${i % 6 === 0 ? 1.1 : 0.55}"/>`;
}
for (const p of [[2,39,36,39,49,60],[295,251,268,251,255,233],[5,228,23,228,32,213],[292,91,275,91,266,107]]) {
  frame += `<path d="M${p[0]},${p[1]} L${p[2]},${p[3]} L${p[4]},${p[5]}" fill="none" stroke="#0c7d9a" stroke-width="0.8"/><rect x="${p[0]-1.5}" y="${p[1]-1.5}" width="3" height="3" fill="#00dbe8"/>`;
}
const rotor = [
  [119,5,"#00bace",-83,-18], [119,5,"#07599c",-11,37], [119,5,"#00bace",44,92],
  [119,5,"#07599c",99,167], [119,5,"#07599c",174,214], [119,5,"#00bace",221,267],
  [98,9,"#0863a3",-78,-25], [98,9,"#00dbe8",-18,20], [98,9,"#0863a3",28,83],
  [98,9,"#00dbe8",119,151], [98,9,"#0863a3",160,203], [98,9,"#0863a3",239,275],
  [88,1,"#00a9c1",-80,59], [88,1,"#0b68a0",80,260],
].map((args) => arc(...args)).join("");
for (const [name, drawing] of [["agent-frame", frame], ["agent-rotor", rotor]]) {
  render(name, "1024", `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 300">${drawing}</svg>`);
}
const appIconSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 300"><rect width="300" height="300" rx="56" fill="#000000"/>${frame}${rotor}<circle cx="150" cy="150" r="33" fill="#02232e" stroke="#07839a" stroke-width="2"/><circle cx="150" cy="150" r="18" fill="#00dbe8"/></svg>`;
render("app-icon-80", "80", appIconSvg);
render("app-icon-130", "130", appIconSvg);
