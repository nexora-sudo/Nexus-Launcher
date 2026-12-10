// Generates crisp pure-blue/cyan Liquid Glass Nexus Game Hub icons (PNG + ICO, zero purple)
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const outDir = path.resolve("src-tauri/icons");
fs.mkdirSync(outDir, { recursive: true });

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makeChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    sig,
    makeChunk("IHDR", ihdr),
    makeChunk("IDAT", idat),
    makeChunk("IEND", Buffer.alloc(0)),
  ]);
}

function clamp(v, lo, hi) {
  return Math.max(lo, Math.min(hi, v));
}

function mix(a, b, t) {
  return a + (b - a) * t;
}

function renderIcon(size) {
  const rgba = Buffer.alloc(size * size * 4);
  // Pre-sample infinity ribbon curve (lemniscate) for crisp anti-aliased distance field
  const samples = 240;
  const curve = [];
  for (let i = 0; i < samples; i++) {
    const t = (i / samples) * Math.PI * 2;
    const denom = 1 + Math.sin(t) * Math.sin(t);
    const x = (0.315 * Math.cos(t)) / denom;
    const y = (0.295 * Math.sin(t) * Math.cos(t)) / denom;
    curve.push({ x, y, t });
  }

  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      const nx = (px + 0.5) / size - 0.5;
      const ny = (py + 0.5) / size - 0.5;

      // Squircle rounded glass tile mask
      const rx = Math.abs(nx) / 0.46;
      const ry = Math.abs(ny) / 0.46;
      const squircle = Math.pow(rx, 5) + Math.pow(ry, 5);
      const maskAlpha = clamp((1.0 - Math.pow(squircle, 0.2)) * size * 0.6 + 0.5, 0, 1);

      if (maskAlpha <= 0.001) continue;

      // Base Liquid Glass dark sapphire gradient (strictly blue/slate/cyan, ZERO purple!)
      const gradT = clamp((nx + ny + 1.0) * 0.5, 0, 1);
      let r = mix(7, 13, gradT);
      let g = mix(22, 46, gradT);
      let b = mix(46, 88, gradT);

      // Soft top specular glass sheen
      const sheen = Math.exp(-Math.pow((ny + 0.36) * 4.5, 2)) * Math.exp(-Math.pow(nx * 2.1, 2));
      r += sheen * 70;
      g += sheen * 135;
      b += sheen * 185;

      // Crisp inner rim highlight (ice blue)
      const edgeDist = Math.abs(Math.pow(squircle, 0.2) - 0.96);
      const rim = clamp(1 - edgeDist * size * 0.45, 0, 1);
      r = mix(r, 125, rim * 0.45);
      g = mix(g, 211, rim * 0.55);
      b = mix(b, 252, rim * 0.65);

      // Distance to Nexus infinity ribbon
      let minDist = 10;
      let bestX = 0;
      for (let i = 0; i < samples; i++) {
        const dx = nx - curve[i].x;
        const dy = ny - curve[i].y;
        const d = Math.hypot(dx, dy);
        if (d < minDist) {
          minDist = d;
          bestX = curve[i].x;
        }
      }

      const strokeHalf = 0.068;
      // Soft azure glow behind ribbon
      const glow = Math.exp(-Math.pow(minDist / 0.14, 2));
      r += glow * 16;
      g += glow * 95;
      b += glow * 165;

      // Ribbon body: pure glacier cyan (#38BDF8) on left -> vivid cobalt blue (#0EA5E9 / #2563EB) on right
      const ribbonCov = clamp((strokeHalf - minDist) * size * 0.9 + 0.5, 0, 1);
      if (ribbonCov > 0.001) {
        const ct = clamp((bestX + 0.32) / 0.64, 0, 1);
        // Strictly cyan (#38BDF8 = 56,189,248) -> sky (#0EA5E9 = 14,165,233) -> royal blue (#1D7BFF = 29,123,255)
        const rr = mix(56, 29, ct);
        const rg = mix(206, 134, ct);
        const rb = mix(252, 255, ct);

        // Inner glass core specular highlight along ribbon centerline
        const core = clamp(1 - minDist / (strokeHalf * 0.55), 0, 1);
        const fr = mix(rr, 224, core * 0.42);
        const fg = mix(rg, 244, core * 0.45);
        const fb = mix(rb, 255, core * 0.5);

        r = mix(r, fr, ribbonCov);
        g = mix(g, fg, ribbonCov);
        b = mix(b, fb, ribbonCov);
      }

      const idx = (py * size + px) * 4;
      rgba[idx] = clamp(Math.round(r), 0, 255);
      rgba[idx + 1] = clamp(Math.round(g), 0, 255);
      rgba[idx + 2] = clamp(Math.round(b), 0, 255);
      rgba[idx + 3] = clamp(Math.round(maskAlpha * 255), 0, 255);
    }
  }

  return encodePng(size, size, rgba);
}

function buildIco(pngEntries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // ICO
  header.writeUInt16LE(pngEntries.length, 4);

  let offset = 6 + pngEntries.length * 16;
  const dirBuffers = [];
  const dataBuffers = [];

  for (const { size, png } of pngEntries) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(png.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += png.length;
    dirBuffers.push(entry);
    dataBuffers.push(png);
  }

  return Buffer.concat([header, ...dirBuffers, ...dataBuffers]);
}

const p32 = renderIcon(32);
const p64 = renderIcon(64);
const p128 = renderIcon(128);
const p256 = renderIcon(256);

fs.writeFileSync(path.join(outDir, "32x32.png"), p32);
fs.writeFileSync(path.join(outDir, "128x128.png"), p128);
fs.writeFileSync(path.join(outDir, "128x128@2x.png"), p256);
fs.writeFileSync(path.join(outDir, "icon.png"), p256);
fs.writeFileSync(
  path.join(outDir, "icon.ico"),
  buildIco([
    { size: 32, png: p32 },
    { size: 64, png: p64 },
    { size: 128, png: p128 },
    { size: 256, png: p256 },
  ])
);

console.log("Generated pure-blue Nexus Game Hub icons successfully!");
