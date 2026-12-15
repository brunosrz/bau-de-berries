import { getAccountSession } from "@baudeberries/api-client/graphql";

const API_URL = import.meta.env.VITE_API_URL ?? "http://localhost:8787/graphql";

type ApiResponse<T> = { data: T };
type RequestConfig = {
  params?: Record<string, string | number>;
  headers?: Record<string, string>;
};

export class StoreApiError extends Error {
  constructor(
    readonly status: number,
    readonly data: unknown
  ) {
    super(`Store API request failed with status ${status}`);
    this.name = "StoreApiError";
  }
}

function apiBase(): string {
  const url = new URL(API_URL);
  const path = url.pathname.replace(/\/$/, "").replace(/\/graphql$/, "");
  return `${url.origin}${path}`;
}

async function request<T>(
  method: string,
  path: string,
  body?: unknown,
  config?: RequestConfig
): Promise<ApiResponse<T>> {
  const url = new URL(`${apiBase()}${path}`);
  for (const [key, value] of Object.entries(config?.params ?? {})) {
    url.searchParams.set(key, String(value));
  }

  const headers = new Headers({ Accept: "application/json" });
  if (body !== undefined) headers.set("Content-Type", "application/json");
  for (const [key, value] of Object.entries(config?.headers ?? {})) {
    headers.set(key, value);
  }
  if (method !== "GET") {
    const session = await getAccountSession();
    if (session.csrfToken) headers.set("X-CSRF-Token", session.csrfToken);
  }

  const response = await fetch(url, {
    method,
    credentials: "include",
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  let data: unknown = null;
  if (text) {
    try {
      data = JSON.parse(text) as unknown;
    } catch {
      data = { message: "The API returned an invalid response." };
    }
  }
  if (!response.ok) throw new StoreApiError(response.status, data);
  return { data: data as T };
}

const api = {
  get: <T>(path: string, config?: RequestConfig) => request<T>("GET", path, undefined, config),
  post: <T>(path: string, body?: unknown, config?: RequestConfig) =>
    request<T>("POST", path, body, config),
  put: <T>(path: string, body?: unknown) => request<T>("PUT", path, body),
  delete: <T = void>(path: string) => request<T>("DELETE", path),
};

export default api;
