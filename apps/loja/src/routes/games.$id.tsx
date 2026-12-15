import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import GameDetailsPage from "../pages/user/GameDetailsPage";
import { m } from "../paraglide/messages";
import { getLocale } from "../paraglide/runtime.js";

export const Route = createFileRoute("/games/$id")({
  head: ({ params }) => ({
    meta: [
      { title: `Jogo — ${m.site_name()}` },
      { name: "description", content: m.store_description() },
      { name: "robots", content: "index, follow, max-image-preview:large" },
    ],
    links: [
      {
        rel: "canonical",
        href: `https://loja.baudeberries.com${getLocale() === "en" ? "/en" : ""}/games/${encodeURIComponent(params.id)}`,
      },
      {
        rel: "alternate",
        hreflang: "pt-BR",
        href: `https://loja.baudeberries.com/games/${encodeURIComponent(params.id)}`,
      },
      {
        rel: "alternate",
        hreflang: "en",
        href: `https://loja.baudeberries.com/en/games/${encodeURIComponent(params.id)}`,
      },
      {
        rel: "alternate",
        hreflang: "x-default",
        href: `https://loja.baudeberries.com/games/${encodeURIComponent(params.id)}`,
      },
    ],
  }),
  component: () => (
    <AppLayout>
      <GameDetailsPage />
    </AppLayout>
  ),
});
