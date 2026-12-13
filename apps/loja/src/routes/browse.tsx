import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import BrowsePage from "../pages/user/BrowsePage";
import { m } from "../paraglide/messages";

export const Route = createFileRoute("/browse")({
  head: () => ({
    meta: [
      { title: `Jogos — ${m.site_name()}` },
      { name: "description", content: m.store_description() },
      { name: "robots", content: "index, follow, max-image-preview:large" },
    ],
  }),
  component: () => (
    <AppLayout>
      <BrowsePage />
    </AppLayout>
  ),
});
