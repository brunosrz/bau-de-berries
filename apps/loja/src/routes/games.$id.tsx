import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import GameDetailsPage from "../pages/user/GameDetailsPage";
import { m } from "../paraglide/messages";

export const Route = createFileRoute("/games/$id")({
  head: () => ({
    meta: [
      { title: `Jogo — ${m.site_name()}` },
      { name: "description", content: m.store_description() },
      { name: "robots", content: "index, follow, max-image-preview:large" },
    ],
  }),
  component: () => (
    <AppLayout>
      <GameDetailsPage />
    </AppLayout>
  ),
});
