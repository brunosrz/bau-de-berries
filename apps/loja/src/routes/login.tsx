import { createFileRoute } from "@tanstack/react-router";
import LoginPage from "../pages/auth/LoginPage";
import { m } from "../paraglide/messages";

export const Route = createFileRoute("/login")({
  head: () => ({
    meta: [
      { title: `Entrar — ${m.site_name()}` },
      { name: "robots", content: "noindex, nofollow" },
    ],
  }),
  component: LoginPage,
});
