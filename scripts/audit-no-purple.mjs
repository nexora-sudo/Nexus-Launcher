import fs from "node:fs";
import path from "node:path";

function walk(dir) {
  let out = [];
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) out = out.concat(walk(p));
    else if (/\.(css|tsx|ts|html|mjs)$/.test(e.name)) out.push(p);
  }
  return out;
}

function rgbToHsl(r, g, b) {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  let h = 0;
  let s = 0;
  const l = (max + min) / 2;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
    else if (max === g) h = ((b - r) / d + 2) * 60;
    else h = ((r - g) / d + 4) * 60;
  }
  return { h: Math.round(h), s: Math.round(s * 100), l: Math.round(l * 100) };
}

const projectRoot = path.resolve(import.meta.dirname, "..");
const files = [
  ...walk(path.join(projectRoot, "src")),
  path.join(projectRoot, "scripts", "generate-icons.mjs"),
];

const purpleHits = [];
const blueHues = new Set();

for (const f of files) {
  const txt = fs.readFileSync(f, "utf8");
  for (const m of txt.matchAll(/#([0-9a-fA-F]{6})\b/g)) {
    const hex = m[1];
    const r = parseInt(hex.slice(0, 2), 16);
    const g = parseInt(hex.slice(2, 4), 16);
    const b = parseInt(hex.slice(4, 6), 16);
    const { h, s } = rgbToHsl(r, g, b);
    if (s > 15 && h >= 245 && h <= 330) {
      purpleHits.push({ file: path.basename(f), color: `#${hex}`, h, s });
    } else if (s > 20 && h >= 185 && h <= 235) {
      blueHues.add(h);
    }
  }
  for (const m of txt.matchAll(/rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/g)) {
    const r = Number(m[1]);
    const g = Number(m[2]);
    const b = Number(m[3]);
    const { h, s } = rgbToHsl(r, g, b);
    if (s > 15 && h >= 245 && h <= 330) {
      purpleHits.push({ file: path.basename(f), color: m[0], h, s });
    } else if (s > 20 && h >= 185 && h <= 235) {
      blueHues.add(h);
    }
  }
}

console.log(
  `Zero-Purple Audit: ${files.length} files scanned | Purple/Violet/Magenta hits: ${purpleHits.length} | Active Blue/Cyan hue range: ${Math.min(...blueHues)}deg..${Math.max(...blueHues)}deg`
);
if (purpleHits.length > 0) {
  console.error("PURPLE DETECTED:", purpleHits);
  process.exit(1);
}
