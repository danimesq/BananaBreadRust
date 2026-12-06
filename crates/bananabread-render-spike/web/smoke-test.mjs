import assert from "node:assert/strict";
import { chromium } from "playwright";

const baseUrl = process.env.P5_SMOKE_URL ?? "http://127.0.0.1:8080/";
const browser = await chromium.launch({
  headless: true,
  args: ["--no-sandbox", "--enable-webgl", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist", "--use-gl=angle", "--use-angle=swiftshader"],
});
const errors = [];
const failedResponses = [];
let assetResponse = null;

try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("response", (response) => {
    if (response.url().endsWith("/assets/models/p5_ground.gltf")) assetResponse = response.status();
    if (response.status() >= 400) {
      failedResponses.push({ status: response.status(), url: response.url() });
    }
  });

  await page.goto(baseUrl, { waitUntil: "domcontentloaded", timeout: 120_000 });
  await page.waitForFunction(() => {
    const canvas = document.querySelector("#bevy-canvas");
    return canvas && canvas.width > 0 && canvas.height > 0 &&
      document.documentElement.hasAttribute("data-p5-tick");
  }, undefined, { timeout: 120_000 });
  await page.waitForFunction(
    () => Number(document.documentElement.getAttribute("data-p5-tick")) >= 20,
    undefined,
    { timeout: 30_000 },
  );
  await page.waitForFunction(
    () => document.documentElement.getAttribute("data-p5-ground-loaded") === "true",
    undefined,
    { timeout: 30_000 },
  );

  const renderer = await page.evaluate(() => {
    const canvas = document.querySelector("#bevy-canvas");
    const gl = canvas.getContext("webgl2");
    return {
      width: canvas.width,
      height: canvas.height,
      webgl2: Boolean(gl),
      tick: Number(document.documentElement.getAttribute("data-p5-tick")),
      playerY: Number(document.documentElement.getAttribute("data-p5-player-y")),
    };
  });
  assert.equal(renderer.webgl2, true, "Bevy must create a WebGL2 context");
  assert.ok(renderer.width > 0 && renderer.height > 0, "Bevy canvas must have a drawing buffer");
  assert.equal(assetResponse, 200, "the imported glTF scene must be fetched successfully");

  const canvas = page.locator("#bevy-canvas");
  await canvas.click({ position: { x: 640, y: 360 } });
  const beforeY = renderer.playerY;
  await page.keyboard.down("w");
  await page.waitForTimeout(700);
  await page.keyboard.up("w");
  await page.waitForFunction((previous) => Number(document.documentElement.getAttribute("data-p5-player-y")) > previous + 0.1, beforeY, { timeout: 5_000 });
  const afterY = await page.evaluate(() => Number(document.documentElement.getAttribute("data-p5-player-y")));
  assert.ok(afterY > beforeY + 0.1, "W input must move the core-owned player in the browser");
  // Bevy probes an optional .meta sidecar before falling back to default asset
  // metadata. The glTF itself must still load and instantiate successfully.
  const optionalMetadataMisses = failedResponses.filter(
    (response) =>
      response.status === 404 &&
      response.url.endsWith("/assets/models/p5_ground.gltf.meta"),
  );
  const unexpectedResponses = failedResponses.filter(
    (response) => !optionalMetadataMisses.includes(response),
  );
  const generic404Messages = errors.filter((message) =>
    /Failed to load resource:.*404/.test(message),
  );
  const otherConsoleErrors = errors.filter(
    (message) => !/Failed to load resource:.*404/.test(message),
  );

  assert.deepEqual(
    unexpectedResponses,
    [],
    `unexpected browser HTTP errors: ${JSON.stringify(unexpectedResponses)}`,
  );
  assert.ok(
    generic404Messages.length <= optionalMetadataMisses.length,
    `unmatched browser 404 console messages: ${generic404Messages.join("; ")}`,
  );
  assert.deepEqual(
    otherConsoleErrors,
    [],
    `browser reported non-metadata errors: ${otherConsoleErrors.join("; ")}`,
  );

  console.log(JSON.stringify({
    status: "passed",
    renderer,
    importedSceneHttpStatus: assetResponse,
    optionalMetadataFallbacks: optionalMetadataMisses,
    failedResponses,
    playerYBefore: beforeY,
    playerYAfter: afterY,
    inputMovedCoreEntity: true,
  }, null, 2));
} finally {
  await browser.close();
}
