import { createContext, useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { getForumSession, logoutForumSession } from "@baudeberries/api-client/graphql";
import type { ForumSession } from "@baudeberries/api-client/graphql";
import type { Role, User } from "../types/user";

interface AuthContextType {
  userEmail: string | null;
  userRole: Role | null;
  currentUser: User | null;
  isAuthenticated: boolean;
  isAdmin: boolean;
  isLoading: boolean;
  logout: () => Promise<void>;
  refreshCurrentUser: () => Promise<void>;
}

export const AuthContext = createContext<AuthContextType | undefined>(undefined);

function toStoreUser(session: ForumSession): User | null {
  const account = session.account;
  if (!account?.active) return null;
  const isAdmin = account.roles.includes("site_admin");
  const now = new Date().toISOString();
  return {
    id: account.id,
    userName: account.displayName,
    email: "",
    points: 0,
    role: isAdmin ? "ADMIN" : "USER",
    displayName: account.displayName,
    avatarKey: null,
    avatarUrl: account.avatarUrl,
    bio: null,
    country: null,
    createdAt: now,
  };
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<ForumSession | null>(null);
  const [isLoading, setIsLoading] = useState(true);

  const refreshCurrentUser = useCallback(async () => {
    const nextSession = await getForumSession();
    setSession(nextSession);
  }, []);

  useEffect(() => {
    let active = true;
    getForumSession()
      .then((value) => {
        if (active) setSession(value);
      })
      .catch(() => {
        if (active) setSession({ account: null, csrfToken: null });
      })
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const logout = useCallback(async () => {
    if (session?.csrfToken) await logoutForumSession(session.csrfToken);
    setSession({ account: null, csrfToken: null });
  }, [session?.csrfToken]);

  const user = useMemo(() => (session ? toStoreUser(session) : null), [session]);
  const siteRole = session?.account?.roles.includes("site_admin")
    ? "ADMIN"
    : session?.account?.active
      ? "USER"
      : null;

  const value: AuthContextType = {
    userEmail: session?.account?.id ?? null,
    userRole: siteRole,
    currentUser: user,
    isAuthenticated: Boolean(user),
    isAdmin: session?.account?.roles.includes("site_admin") ?? false,
    isLoading,
    logout,
    refreshCurrentUser,
  };

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}
