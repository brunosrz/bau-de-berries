import { createAccountUrl, normalizeStoreReturnTarget } from "./account-url";

export function accountAppUrl(
  path: "/login" | "/register" | "/dashboard",
  returnTo: string
): string {
  const accountOrigin = import.meta.env.VITE_ACCOUNT_APP_ORIGIN || "https://www.baudeberries.com";
  const storeOrigin =
    typeof window === "undefined" ? "https://loja.baudeberries.com" : window.location.origin;
  return createAccountUrl(accountOrigin, path, returnTo, storeOrigin);
}

export function currentStoreReturnTarget(): string {
  if (typeof window === "undefined") return "https://loja.baudeberries.com/";
  return normalizeStoreReturnTarget(
    `${window.location.origin}${window.location.pathname}${window.location.search}${window.location.hash}`,
    window.location.origin
  );
}
