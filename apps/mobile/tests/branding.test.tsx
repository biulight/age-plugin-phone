import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { KeyRibbon } from "../src/AuroraKey";
import config from "../src-tauri/tauri.conf.json";
import ios from "../src-tauri/tauri.ios.conf.json";
import manifest from "../package.json";
import catalog from "../src-tauri/gen/apple/Assets.xcassets/AppIcon.appiconset/Contents.json";

const native = (path: string) => readFileSync(new URL("../src-tauri/" + path, import.meta.url));
const android = "gen/android/app";
const apple = "gen/apple";

test("the candidate advances native builds and keeps the displayed version in sync", () => {
  expect(config.version).toBe(manifest.version);
  // Prerelease suffixes do not advance Tauri's default Android build number.
  expect(Number.isInteger(config.bundle.android.versionCode)).toBe(true);
  expect(config.bundle.android.versionCode).toBeGreaterThan(1004);
  const build = ios.bundle.iOS.bundleVersion;
  expect(build).toMatch(/^[1-9]\d*$/);
  expect(Number(build)).toBeGreaterThan(8);
  expect(native(apple + "/project.yml").toString()).toContain(`CFBundleVersion: "${build}"`);
});

test("Lumekey keeps the existing application identifiers and separates the Android debug label", () => {
  expect(config.productName).toBe("Lumekey");
  expect(config.identifier).toBe("io.github.biulight.age-plugin-phone");
  const gradle = native(android + "/build.gradle.kts").toString();
  expect(gradle).toContain('applicationId = "io.github.biulight.age_plugin_phone"');
  expect(gradle).toContain('applicationIdSuffix = ".wifipoc"');
  for (const [variant, label] of [["main", "Lumekey"], ["debug", "Lumekey Debug"]]) {
    const strings = native(`${android}/src/${variant}/res/values/strings.xml`).toString();
    expect(strings).toContain(`<string name="app_name">${label}</string>`);
  }
  const plist = native(apple + "/age-plugin-phone-mobile_iOS/Info.plist").toString();
  expect(plist).toMatch(/<key>CFBundleDisplayName<\/key>\s*<string>Lumekey<\/string>/);
  expect(plist.match(/<key>CFBundleVersion<\/key>\s*<string>([^<]+)/)?.[1]).toBe(ios.bundle.iOS.bundleVersion);
  const project = native(apple + "/age-plugin-phone-mobile.xcodeproj/project.pbxproj").toString();
  const ids = [...project.matchAll(/PRODUCT_BUNDLE_IDENTIFIER = ([^;]+);/g)].map(match => match[1]);
  expect(ids).toEqual([config.identifier, config.identifier]);
});

test("iOS local network usage stays in sync across builds and locales", () => {
  const root = apple + "/age-plugin-phone-mobile_iOS/";
  const usage = (locale: string) => native(root + locale + ".lproj/InfoPlist.strings")
    .toString().match(/"NSLocalNetworkUsageDescription"\s*=\s*"([^"]+)";/)?.[1];
  const english = usage("en");
  expect(english).toContain("find Lumekey");
  expect(usage("zh-Hans")).toContain("发现 Lumekey");
  for (const path of ["Info.ios.plist", root + "Info.plist"]) {
    expect(native(path).toString().match(
      /<key>NSLocalNetworkUsageDescription<\/key>\s*<string>([^<]+)<\/string>/,
    )?.[1]).toBe(english);
  }
});

test("launcher vectors use the in-app ribbon, including its monochrome silhouette", () => {
  for (const file of ["icon", "icon-android-foreground", "icon-android-monochrome"]) {
    const source = readFileSync(new URL(`../assets/${file}.svg`, import.meta.url), "utf8");
    const ribbon = renderToStaticMarkup(
      <svg><KeyRibbon id="key-" monochrome={file.endsWith("monochrome")} /></svg>,
    ).slice("<svg>".length, -"</svg>".length);
    expect(source.replace(/\s*\n\s*/g, "")).toContain(
      ribbon.replace(/><\/(stop|path)>/g, "/>"),
    );
  }
});

test("the SDK 27 package and regenerated Xcode project select Tao's scene delegate", () => {
  for (const path of ["Info.ios.plist", apple + "/age-plugin-phone-mobile_iOS/Info.plist"]) {
    expect(native(path).toString()).toMatch(
      /<key>UIApplicationSceneManifest<\/key>\s*<dict>\s*<key>UIApplicationSupportsMultipleScenes<\/key>\s*<true\s*\/>/,
    );
  }
  expect(native(apple + "/project.yml").toString()).toMatch(
    /UIApplicationSceneManifest:\s+UIApplicationSupportsMultipleScenes: true/,
  );
});

function checkIcon(source: string, packaged: string, pixels: number) {
  const data = native(packaged);
  expect(data.equals(native("icons/" + source)), packaged).toBe(true);
  expect([data.readUInt32BE(16), data.readUInt32BE(20)], packaged).toEqual([pixels, pixels]);
}

test("bootstrap icons match the Android and iOS project resources at each density", () => {
  for (const [density, scale] of Object.entries({mdpi: 1, hdpi: 1.5, xhdpi: 2, xxhdpi: 3, xxxhdpi: 4})) {
    for (const layer of ["", "_round", "_background", "_foreground", "_monochrome"]) {
      const name = `mipmap-${density}/ic_launcher${layer}.png`;
      const dp = layer === "" || layer === "_round" ? 48 : 108;
      checkIcon("android/" + name, android + "/src/main/res/" + name, dp * scale);
    }
  }
  for (const {filename, size, scale} of catalog.images) {
    checkIcon("ios/" + filename, apple + "/Assets.xcassets/AppIcon.appiconset/" + filename,
      parseFloat(size) * parseFloat(scale));
  }
});
