import { createFileRoute } from "@tanstack/react-router";
import RegisterPage from "../pages/auth/RegisterPage";
import { m } from "../paraglide/messages";

export const Route = createFileRoute("/register")({
  head: () => ({
    meta: [
      { title: `Criar conta — ${m.site_name()}` },
      { name: "robots", content: "noindex, nofollow" },
    ],
  }),
  component: RegisterPage,
});
