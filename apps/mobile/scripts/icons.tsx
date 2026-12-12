import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { renderToStaticMarkup } from "react-dom/server";
import { KeyRibbon } from "../src/AuroraKey";

// The in-app mark uses the same paths in a 301 × 410 viewBox starting at (41, 0).
// Keep the adaptive foreground inside Android's 66 dp safe circle on a 108 dp layer.
type Layer = "full" | "background" | "foreground" | "monochrome" | "square" | "round";

function Icon({ layer }: { layer: Layer }) {
  const legacy = layer === "square" || layer === "round";
  const scale = layer === "full" ? 0.92 : legacy ? 0.76 : 0.54;
  const inset = layer === "square" ? 44 : layer === "round" ? 22 : 0;
  return <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
    {(legacy || layer === "full" || layer === "background") && <>
      <defs>
        <linearGradient id="night" x1="0" y1="0" x2=".6" y2="1">
          <stop stopColor="#0b202a" />
          <stop offset="1" stopColor="#060d14" />
        </linearGradient>
      </defs>
      <rect x={inset} y={inset} width={512 - 2 * inset} height={512 - 2 * inset}
        rx={layer === "round" ? 234 : inset} fill="url(#night)" />
    </>}
    {layer !== "background" &&
      <g transform={`translate(256 256) scale(${scale}) translate(-191.5 -205)`}>
        <KeyRibbon id="key-" monochrome={layer === "monochrome"} />
      </g>}
  </svg>;
}

for (const layer of ["full", "background", "foreground", "monochrome"] as const) {
  const filename = layer === "full" ? "icon.svg" : `icon-android-${layer}.svg`;
  const svg = renderToStaticMarkup(<Icon layer={layer} />)
    .replace(/><\/(stop|path|rect)>/g, "/>")
    .replaceAll("><", ">\n<");
  writeFileSync(new URL(`../assets/${filename}`, import.meta.url), svg + "\n");
}

execFileSync("tauri", ["icon", "assets/icon-manifest.json"], { stdio: "inherit" });

// Tauri emits the same ICNS members in random order. Sort the complete
// records by type so re-running the generator leaves the checkout clean.
const icns = "src-tauri/icons/icon.icns";
const data = readFileSync(icns);
const records: Buffer[] = [];
for (let offset = 8; offset < data.length;) {
  const length = data.readUInt32BE(offset + 4);
  if (length < 8 || offset + length > data.length) throw new Error("Invalid ICNS record");
  records.push(data.subarray(offset, offset + length));
  offset += length;
}
records.sort((a, b) => a.readUInt32BE(0) - b.readUInt32BE(0));
writeFileSync(icns, Buffer.concat([data.subarray(0, 8), ...records]));

const android = "src-tauri/gen/android/app/src/main/res";
// Tauri's default legacy crop clips the tooth of the key. Render both masks
// explicitly at each launcher density instead of resizing a cropped bitmap.
const sizes = { mdpi: 48, hdpi: 72, xhdpi: 96, xxhdpi: 144, xxxhdpi: 192 };
const output = mkdtempSync(join(tmpdir(), "lumekey-icons-"));
try {
  for (const layer of ["square", "round"] as const) {
    const source = join(output, layer + ".svg");
    writeFileSync(source, renderToStaticMarkup(<Icon layer={layer} />));
    const flags = Object.values(sizes).flatMap(size => ["-p", String(size)]);
    execFileSync("tauri", ["icon", source, "-o", output, ...flags], { stdio: "inherit" });
    const name = layer === "square" ? "ic_launcher.png" : "ic_launcher_round.png";
    for (const [density, size] of Object.entries(sizes)) {
      copyFileSync(join(output, `${size}x${size}.png`), `${android}/mipmap-${density}/${name}`);
    }
  }
} finally {
  rmSync(output, { recursive: true, force: true });
}

// With initialized mobile projects the CLI writes directly into gen/. Keep
// the bootstrap assets used by fresh Android and iOS projects identical.
for (const dir of readdirSync(android).filter(name => name.startsWith("mipmap-"))) {
  for (const file of readdirSync(`${android}/${dir}`).filter(name => name.startsWith("ic_launcher"))) {
    copyFileSync(`${android}/${dir}/${file}`, `src-tauri/icons/android/${dir}/${file}`);
  }
}
const ios = "src-tauri/gen/apple/Assets.xcassets/AppIcon.appiconset";
for (const file of readdirSync(ios).filter(name => name.endsWith(".png"))) {
  copyFileSync(`${ios}/${file}`, `src-tauri/icons/ios/${file}`);
}
