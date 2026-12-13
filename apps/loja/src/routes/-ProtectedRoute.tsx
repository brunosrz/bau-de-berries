import { Navigate, Outlet } from "../router/compat";
import { useAuth } from "../hooks/useAuth";
import LoadingScreen from "../components/LoadingScreen";
import type { ReactNode } from "react";

export default function ProtectedRoute({ children }: { children?: ReactNode }) {
  const { isAuthenticated, isLoading } = useAuth();

  if (isLoading) {
    return <LoadingScreen />;
  }

  const destination =
    typeof window === "undefined" ? "https://loja.baudeberries.com/" : window.location.href;
  const loginUrl = `/login?returnTo=${encodeURIComponent(destination)}`;
  return isAuthenticated ? (children ?? <Outlet />) : <Navigate to={loginUrl} replace />;
}
