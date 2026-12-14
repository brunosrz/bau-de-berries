import { Navigate, Outlet } from "../router/compat";
import { useAuth } from "../hooks/useAuth";
import LoadingScreen from "../components/LoadingScreen";
import AuthSessionProblem from "../components/AuthSessionProblem";
import type { ReactNode } from "react";

export default function AdminRoute({ children }: { children?: ReactNode }) {
  const { isAuthenticated, isAdmin, isLoading, isSessionUnavailable, refreshCurrentUser } =
    useAuth();

  if (isLoading) {
    return <LoadingScreen />;
  }

  if (isSessionUnavailable) {
    return <AuthSessionProblem onRetry={refreshCurrentUser} />;
  }

  if (!isAuthenticated) {
    const destination =
      typeof window === "undefined" ? "https://loja.baudeberries.com/admin" : window.location.href;
    return <Navigate to={`/login?returnTo=${encodeURIComponent(destination)}`} replace />;
  }
  if (!isAdmin) return <Navigate to="/" replace />;

  return children ?? <Outlet />;
}
