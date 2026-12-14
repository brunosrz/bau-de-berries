import { createFileRoute } from "@tanstack/react-router";
import AdminLayout from "../components/layout/AdminLayout";
import AdminRoute from "./-AdminRoute";
import ManageGamesPage from "../pages/admin/ManageGamesPage";

export const Route = createFileRoute("/admin/games")({
  head: () => ({ meta: [{ name: "robots", content: "noindex, nofollow" }] }),
  component: () => (
    <AdminRoute>
      <AdminLayout>
        <ManageGamesPage />
      </AdminLayout>
    </AdminRoute>
  ),
});
