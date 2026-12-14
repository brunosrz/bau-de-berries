import test from "node:test";
import assert from "node:assert/strict";
import { createAccountUrl, normalizeStoreReturnTarget } from "../src/lib/account-url.ts";

test("keeps a same-origin store destination when sending the user to account login", () => {
  const url = createAccountUrl(
    "https://www.baudeberries.com",
    "/login",
    "https://loja.baudeberries.com/games/12?ref=cart",
    "https://loja.baudeberries.com"
  );
  assert.equal(new URL(url).origin, "https://www.baudeberries.com");
  assert.equal(
    new URL(url).searchParams.get("returnTo"),
    "https://loja.baudeberries.com/games/12?ref=cart"
  );
});

test("rejects an external return target and avoids account-page redirect loops", () => {
  assert.equal(
    normalizeStoreReturnTarget("https://attacker.invalid/collect", "https://loja.baudeberries.com"),
    "https://loja.baudeberries.com/"
  );
  assert.equal(
    normalizeStoreReturnTarget("/login?returnTo=x", "https://loja.baudeberries.com"),
    "https://loja.baudeberries.com/"
  );
});

test("rejects unsafe schemes, protocol-relative hosts, and embedded credentials", () => {
  const origin = "https://loja.baudeberries.com";
  for (const target of [
    "javascript:alert(1)",
    "//attacker.invalid/collect",
    "https://attacker@loja.baudeberries.com/",
    "https://user:secret@loja.baudeberries.com/",
  ]) {
    assert.equal(normalizeStoreReturnTarget(target, origin), `${origin}/`, target);
  }
});
