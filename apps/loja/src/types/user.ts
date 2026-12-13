export type Role = "USER" | "ADMIN";

// Mirrors the backend UserResponse record.
// Password is intentionally absent — the DTO exists so the hash can never leak.
//
// The profile fields arrived with the backend's V4 migration. They are always
// present on the wire and always nullable: a freshly registered account has a
// userName and nothing else filled in, so every consumer needs a fallback.
// createdAt is the exception — it is NOT NULL server-side, because "member
// since" has nothing to fall back to.
export interface User {
  id: string;
  userName: string;
  role: Role;
  displayName: string | null;
  avatarKey: string | null;
  avatarUrl?: string | null;
}

/**
 * The store uses the shared account display name for both its local label and
 * avatar. The canonical profile remains owned by the main account service.
 */
export function displayNameOf(user: Pick<User, "userName" | "displayName"> | null): string {
  if (!user) return "";
  const chosen = user.displayName?.trim();
  return chosen && chosen.length > 0 ? chosen : user.userName;
}
