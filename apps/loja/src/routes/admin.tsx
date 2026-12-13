import { createFileRoute } from "@tanstack/react-router";
import AdminLayout from "../components/layout/AdminLayout";
import AdminRoute from "./-AdminRoute";
import AdminDashboard from "../pages/admin/AdminDashBoard";

export const Route = createFileRoute("/admin")({
  head: () => ({ meta: [{ name: "robots", content: "noindex, nofollow" }] }),
  component: () => (
    <AdminRoute>
      <AdminLayout>
        <AdminDashboard />
      </AdminLayout>
    </AdminRoute>
  ),
});
