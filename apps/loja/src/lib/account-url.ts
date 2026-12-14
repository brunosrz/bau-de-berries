const AUTH_PATHS = new Set(["/login", "/register", "/admin/login"]);

export function normalizeStoreReturnTarget(value: string, storeOrigin: string): string {
  const fallback = new URL("/", storeOrigin).toString();
  try {
    const url = new URL(value, storeOrigin);
    const base = new URL(storeOrigin);
    if (
      url.origin !== base.origin ||
      !["http:", "https:"].includes(url.protocol) ||
      url.username ||
      url.password
    )
      return fallback;
    if (AUTH_PATHS.has(url.pathname)) return fallback;
    return url.toString();
  } catch {
    return fallback;
  }
}

export function createAccountUrl(
  accountOrigin: string,
  path: "/login" | "/register" | "/dashboard",
  returnTo: string,
  storeOrigin: string
): string {
  const url = new URL(path, accountOrigin);
  url.searchParams.set("returnTo", normalizeStoreReturnTarget(returnTo, storeOrigin));
  return url.toString();
}
