import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";

const appRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
let viteServer;

after(async () => {
  await viteServer?.close();
});

test("serves the TanStack Start document with hydration bootstrap data", async () => {
  viteServer = await createServer({
    configFile: resolve(appRoot, "vite.config.ts"),
    root: appRoot,
    logLevel: "silent",
    server: { host: "127.0.0.1", port: 0, strictPort: false },
  });
  await viteServer.listen();

  const address = viteServer.httpServer.address();
  assert.ok(address && typeof address !== "string");

  const response = await fetch(`http://127.0.0.1:${address.port}/`);
  assert.equal(response.status, 200);

  const html = await response.text();
  assert.match(html, /Baú de Berries — Loja Baú de Berries/);
  assert.match(html, /\$_TSR\.router=/);
  assert.match(html, /virtual:tanstack-start-dev-client-entry/);
});
