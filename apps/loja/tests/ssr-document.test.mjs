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
  assert.match(html, /https:\/\/loja\.baudeberries\.com\/banners\/home-pt\.png/);
  const browse = await fetch(`http://127.0.0.1:${address.port}/browse`);
  assert.equal(browse.status, 200);
  assert.match(await browse.text(), /https:\/\/loja\.baudeberries\.com\/banners\/browse-pt\.png/);
  assert.match(html, /\$_TSR\.router=/);
  assert.match(html, /virtual:tanstack-start-dev-client-entry/);

  const loginResponse = await fetch(`http://127.0.0.1:${address.port}/login`);
  const loginHtml = await loginResponse.text();
  assert.equal(loginResponse.status, 200);
  assert.match(loginHtml, /<h1 class="auth-heading">Bem-vindo de volta<\/h1>/);
  assert.match(loginHtml, /name="email"/);
  assert.match(loginHtml, /name="password"/);
  assert.match(loginHtml, /href="\/register"/);
  assert.doesNotMatch(loginHtml, /16 anos|Termos de Uso/);

  const registerResponse = await fetch(`http://127.0.0.1:${address.port}/register`);
  const registerHtml = await registerResponse.text();
  assert.equal(registerResponse.status, 200);
  assert.match(registerHtml, /<h1 class="auth-heading">Crie sua conta Baú de Berries<\/h1>/);
  assert.match(registerHtml, /name="passwordConfirmation"/);
  assert.match(registerHtml, /Exibir a senha de confirmação/);
  assert.match(registerHtml, /16 anos/);
  assert.match(registerHtml, /Termos de Uso/);
  assert.match(registerHtml, /href="\/login"/);
});
