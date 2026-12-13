import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import HomePage from "../pages/user/HomePage";
import { m } from "../paraglide/messages";

export const Route = createFileRoute("/")({
  head: () => ({
    meta: [
      { title: `${m.site_name()} — Loja Baú de Berries` },
      { name: "robots", content: "index, follow, max-image-preview:large" },
    ],
  }),
  component: () => (
    <AppLayout>
      <HomePage />
    </AppLayout>
  ),
});
