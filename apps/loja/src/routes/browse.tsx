import { storeCardMeta } from "../lib/seo";
import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import BrowsePage from "../pages/user/BrowsePage";
import { m } from "../paraglide/messages";
import { getLocale } from "../paraglide/runtime.js";

export const Route = createFileRoute("/browse")({
  head: () => ({
    meta: [
      ...storeCardMeta(
        "browse",
        getLocale(),
        m.store_browse_title() + " — " + m.site_name(),
        m.store_description()
      ),
      { title: `Jogos — ${m.site_name()}` },
      { name: "description", content: m.store_description() },
      { name: "robots", content: "index, follow, max-image-preview:large" },
    ],
    links: [
      {
        rel: "canonical",
        href: `https://loja.baudeberries.com${getLocale() === "en" ? "/en/browse" : "/browse"}`,
      },
      { rel: "alternate", hreflang: "pt-BR", href: "https://loja.baudeberries.com/browse" },
      { rel: "alternate", hreflang: "en", href: "https://loja.baudeberries.com/en/browse" },
      { rel: "alternate", hreflang: "x-default", href: "https://loja.baudeberries.com/browse" },
    ],
  }),
  component: () => (
    <AppLayout>
      <BrowsePage />
    </AppLayout>
  ),
});
