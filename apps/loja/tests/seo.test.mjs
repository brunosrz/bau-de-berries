import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { storeCardMeta } from "../src/lib/seo.ts";

test("cards localizados apontam para imagens PNG públicas de 1200 × 630", async () => {
  for (const page of ["home", "browse"]) {
    for (const locale of ["pt", "en"]) {
      const tags = storeCardMeta(page, locale, "Título", "Descrição");
      const image = tags.find((tag) => tag.property === "og:image").content;
      assert.equal(image, `https://loja.baudeberries.com/banners/${page}-${locale}.png`);
      assert.equal(tags.find((tag) => tag.name === "twitter:image").content, image);
      const png = await readFile(
        new URL(`../public/banners/${page}-${locale}.png`, import.meta.url)
      );
      assert.equal(png.readUInt32BE(16), 1200);
      assert.equal(png.readUInt32BE(20), 630);
      const svg = await readFile(
        new URL(`../public/banners/${page}-${locale}.svg`, import.meta.url),
        "utf8"
      );
      assert.match(svg, /assets\/logo\.png/);
      assert.match(svg, /assets\/illustration\.png/);
    }
  }
});
