import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import ProtectedRoute from "./-ProtectedRoute";
import WishlistPage from "../pages/user/WishlistPage";

export const Route = createFileRoute("/wishlist")({
  head: () => ({ meta: [{ name: "robots", content: "noindex, nofollow" }] }),
  component: () => (
    <AppLayout>
      <ProtectedRoute>
        <WishlistPage />
      </ProtectedRoute>
    </AppLayout>
  ),
});
