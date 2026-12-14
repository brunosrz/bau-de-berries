import { createContext, useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { getSocialSession, logoutSocialSession } from "@baudeberries/api-client/graphql";
import type { SocialSession } from "@baudeberries/api-client/graphql";
import type { Role, User } from "../types/user";

interface AuthContextType {
  userEmail: string | null;
  userRole: Role | null;
  currentUser: User | null;
  isAuthenticated: boolean;
  isAdmin: boolean;
  isLoading: boolean;
  isSessionUnavailable: boolean;
  logout: () => Promise<void>;
  refreshCurrentUser: () => Promise<void>;
}

export const AuthContext = createContext<AuthContextType | undefined>(undefined);

function toStoreUser(session: SocialSession): User | null {
  const account = session.account;
  if (!account?.active) return null;
  const isAdmin = account.roles.includes("site_admin");
  return {
    id: account.id,
    userName: account.displayName,
    role: isAdmin ? "ADMIN" : "USER",
    displayName: account.displayName,
    avatarKey: null,
    avatarUrl: account.avatarUrl,
  };
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<SocialSession | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [isSessionUnavailable, setIsSessionUnavailable] = useState(false);

  const refreshCurrentUser = useCallback(async () => {
    try {
      const nextSession = await getSocialSession();
      setSession(nextSession);
      setIsSessionUnavailable(false);
    } catch (error) {
      setIsSessionUnavailable(true);
      throw error;
    }
  }, []);

  useEffect(() => {
    let active = true;
    getSocialSession()
      .then((value) => {
        if (active) {
          setSession(value);
          setIsSessionUnavailable(false);
        }
      })
      .catch(() => {
        if (active) setIsSessionUnavailable(true);
      })
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const logout = useCallback(async () => {
    if (session?.csrfToken) await logoutSocialSession(session.csrfToken);
    setSession({ account: null, csrfToken: null });
    setIsSessionUnavailable(false);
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
    isSessionUnavailable,
    logout,
    refreshCurrentUser,
  };

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}
