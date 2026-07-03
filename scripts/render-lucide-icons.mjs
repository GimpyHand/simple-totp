#!/usr/bin/env bun
/**
 * Render packaging/icons/lucide/*.svg → 48px RGBA PNGs (white strokes).
 * Requires: bun + @resvg/resvg-js (auto-installed on first run via bun x).
 */
import { readdirSync, readFileSync, writeFileSync } from "fs";
import { join, basename } from "path";
import { Resvg } from "@resvg/resvg-js";

const iconDir = join(import.meta.dir, "../packaging/icons/lucide");
const size = 48;

for (const file of readdirSync(iconDir).filter((f) => f.endsWith(".svg"))) {
  const svg = readFileSync(join(iconDir, file), "utf8").replace(
    'stroke="currentColor"',
    'stroke="#ffffff"',
  );
  const resvg = new Resvg(svg, { fitTo: { mode: "width", value: size } });
  const png = resvg.render().asPng();
  const out = join(iconDir, basename(file, ".svg") + ".png");
  writeFileSync(out, png);
  console.log(`wrote ${out} (${png.length} bytes)`);
}
