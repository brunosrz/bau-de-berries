import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import ProtectedRoute from "./-ProtectedRoute";
import LibraryPage from "../pages/user/LibraryPage";

export const Route = createFileRoute("/library")({
  head: () => ({ meta: [{ name: "robots", content: "noindex, nofollow" }] }),
  component: () => (
    <AppLayout>
      <ProtectedRoute>
        <LibraryPage />
      </ProtectedRoute>
    </AppLayout>
  ),
});
