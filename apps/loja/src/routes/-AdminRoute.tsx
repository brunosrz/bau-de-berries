import { Navigate, Outlet } from "../router/compat";
import { useAuth } from "../hooks/useAuth";
import LoadingScreen from "../components/LoadingScreen";
import type { ReactNode } from "react";

export default function AdminRoute({ children }: { children?: ReactNode }) {
  const { isAuthenticated, isAdmin, isLoading } = useAuth();

  if (isLoading) {
    return <LoadingScreen />;
  }

  if (!isAuthenticated) {
    const destination =
      typeof window === "undefined" ? "https://loja.baudeberries.com/admin" : window.location.href;
    return <Navigate to={`/login?returnTo=${encodeURIComponent(destination)}`} replace />;
  }
  if (!isAdmin) return <Navigate to="/" replace />;

  return children ?? <Outlet />;
}
