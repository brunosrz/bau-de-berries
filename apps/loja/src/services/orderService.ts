import api from "./api";
import type { CheckoutRequest, Order } from "../types/order";

// These routes use the shared account cookie and CSRF token; the store service
// does not implement a second authentication system.
export const orderService = {
  // Payment is currently simulated. The API validates ownership and reward
  // balance, then returns a receipt and updated store rewards balance.
  checkout: async (request: CheckoutRequest): Promise<Order> => {
    const key = getCheckoutIdempotencyKey(request);
    const res = await api.post<Order>("/orders/checkout", request, {
      headers: { "Idempotency-Key": key },
    });
    forgetCheckoutIdempotencyKey(request);
    return res.data;
  },

  getMine: async (): Promise<Order[]> => {
    const res = await api.get<Order[]>("/orders/me");
    return res.data;
  },

  getOne: async (id: string): Promise<Order> => {
    const res = await api.get<Order>(`/orders/${id}`);
    return res.data;
  },
};

const CHECKOUT_KEY_STORAGE = "baudeberries.store.checkout-keys.v1";
const MAX_PENDING_CHECKOUT_KEYS = 5;

function checkoutFingerprint(request: CheckoutRequest): string {
  return JSON.stringify({
    gameIds: [...new Set(request.gameIds)].sort((left, right) => left - right),
    paymentMethod: request.paymentMethod,
    redeemPoints: request.redeemPoints,
  });
}

function readPendingKeys(): Record<string, string> {
  try {
    const value = sessionStorage.getItem(CHECKOUT_KEY_STORAGE);
    const parsed: unknown = value ? JSON.parse(value) : {};
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    return Object.fromEntries(
      Object.entries(parsed).filter(
        ([fingerprint, key]) =>
          fingerprint.length < 2048 &&
          typeof key === "string" &&
          key.length >= 8 &&
          key.length <= 128
      )
    );
  } catch {
    return {};
  }
}

function getCheckoutIdempotencyKey(request: CheckoutRequest): string {
  const pending = readPendingKeys();
  const fingerprint = checkoutFingerprint(request);
  const existing = pending[fingerprint];
  if (existing) return existing;

  const key =
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID()
      : `store-${Date.now()}-${Math.random().toString(36).slice(2)}`;
  pending[fingerprint] = key;
  const boundedEntries = Object.entries(pending).slice(-MAX_PENDING_CHECKOUT_KEYS);
  try {
    sessionStorage.setItem(
      CHECKOUT_KEY_STORAGE,
      JSON.stringify(Object.fromEntries(boundedEntries))
    );
  } catch {
    // The API still receives a per-attempt idempotency key when storage is unavailable.
  }
  return key;
}

function forgetCheckoutIdempotencyKey(request: CheckoutRequest): void {
  const pending = readPendingKeys();
  delete pending[checkoutFingerprint(request)];
  try {
    sessionStorage.setItem(CHECKOUT_KEY_STORAGE, JSON.stringify(pending));
  } catch {
    // A successful checkout must not fail just because browser storage is unavailable.
  }
}
