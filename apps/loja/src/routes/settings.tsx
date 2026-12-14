import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import ProtectedRoute from "./-ProtectedRoute";
import SettingsPage from "../pages/account/SettingsPage";

export const Route = createFileRoute("/settings")({
  head: () => ({ meta: [{ name: "robots", content: "noindex, nofollow" }] }),
  component: () => (
    <AppLayout>
      <ProtectedRoute>
        <SettingsPage />
      </ProtectedRoute>
    </AppLayout>
  ),
});
