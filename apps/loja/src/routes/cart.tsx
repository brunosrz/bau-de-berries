import { createFileRoute } from "@tanstack/react-router";
import AppLayout from "../components/layout/AppLayout";
import ProtectedRoute from "./-ProtectedRoute";
import CartPage from "../pages/user/CartPage";

export const Route = createFileRoute("/cart")({
  head: () => ({ meta: [{ name: "robots", content: "noindex, nofollow" }] }),
  component: () => (
    <AppLayout>
      <ProtectedRoute>
        <CartPage />
      </ProtectedRoute>
    </AppLayout>
  ),
});
