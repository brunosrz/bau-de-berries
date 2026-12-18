import { storeCardMeta } from "../lib/seo";
import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import HomePage from "../pages/user/HomePage";
import { m } from "../paraglide/messages";
import { getLocale } from "../paraglide/runtime.js";

export const Route = createFileRoute("/")({
  head: () => ({
    meta: [
      ...storeCardMeta(
        "home",
        getLocale(),
        `${m.site_name()} — Loja Baú de Berries`,
        m.store_description()
      ),
      { title: `${m.site_name()} — Loja Baú de Berries` },
      { name: "description", content: m.store_description() },
      { name: "robots", content: "index, follow, max-image-preview:large" },
    ],
    links: [
      {
        rel: "canonical",
        href: `https://loja.baudeberries.com${getLocale() === "en" ? "/en" : "/"}`,
      },
      { rel: "alternate", hreflang: "pt-BR", href: "https://loja.baudeberries.com/" },
      { rel: "alternate", hreflang: "en", href: "https://loja.baudeberries.com/en" },
      { rel: "alternate", hreflang: "x-default", href: "https://loja.baudeberries.com/" },
    ],
  }),
  component: () => (
    <AppLayout>
      <HomePage />
    </AppLayout>
  ),
});
