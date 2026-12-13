// Audits all Pure Rust UI and CSS files to guarantee ZERO purple/violet/magenta defaults.
import fs from "node:fs";
import path from "node:path";

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Z]:)/, "$1")), "..");
const TARGET_DIRS = ["src", "assets/styles"];

function walk(dir) {
  let out = [];
  if (!fs.existsSync(dir)) return out;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) out = out.concat(walk(full));
    else if (/\.(rs|css)$/.test(ent.name)) out.push(full);
  }
  return out;
}

function rgbToHsl(r, g, b) {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  let h = 0, s = 0;
  const l = (max + min) / 2;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    switch (max) {
      case r: h = (g - b) / d + (g < b ? 6 : 0); break;
      case g: h = (b - r) / d + 2; break;
      case b: h = (r - g) / d + 4; break;
    }
    h *= 60;
  }
  return [h, s * 100, l * 100];
}

const files = TARGET_DIRS.flatMap((d) => walk(path.join(ROOT, d)));
const purpleHits = [];
let minBlueHue = 360, maxBlueHue = 0;

for (const f of files) {
  const txt = fs.readFileSync(f, "utf8");
  const lines = txt.split(/\r?\n/);
  lines.forEach((line, idx) => {
    for (const m of line.matchAll(/#([0-9a-fA-F]{6})\b/g)) {
      const hex = m[1];
      const r = parseInt(hex.slice(0, 2), 16);
      const g = parseInt(hex.slice(2, 4), 16);
      const b = parseInt(hex.slice(4, 6), 16);
      const [h, s] = rgbToHsl(r, g, b);
      if (s > 18 && h >= 245 && h <= 330) {
        purpleHits.push(`${path.relative(ROOT, f)}:${idx + 1} -> #${hex} (hue=${h.toFixed(1)}deg)`);
      }
      if (s > 20 && h >= 180 && h <= 235) {
        minBlueHue = Math.min(minBlueHue, h);
        maxBlueHue = Math.max(maxBlueHue, h);
      }
    }
  });
}

console.log(`Files scanned: ${files.length} | Purple/Violet/Magenta hits: ${purpleHits.length} | Active Blue/Cyan hue range: ${minBlueHue.toFixed(0)}deg..${maxBlueHue.toFixed(0)}deg`);
if (purpleHits.length > 0) {
  console.error(purpleHits.join("\n"));
  process.exit(1);
}
