import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import ProtectedRoute from "./-ProtectedRoute";
import ProfilePage from "../pages/account/ProfilePage";

export const Route = createFileRoute("/profile")({
  head: () => ({ meta: [{ name: "robots", content: "noindex, nofollow" }] }),
  component: () => (
    <AppLayout>
      <ProtectedRoute>
        <ProfilePage />
      </ProtectedRoute>
    </AppLayout>
  ),
});
