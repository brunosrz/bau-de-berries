import api from "./api";
import type { Purchase } from "../types/purchase";

// The library is derived from store purchases. Checkout creates purchases as
// part of an order; this service intentionally has no direct grant endpoint.

export const purchaseService = {
  // The signed-in user's library. Identity comes from the shared session.
  getMine: async (): Promise<Purchase[]> => {
    const res = await api.get<Purchase[]>("/purchases/me");
    return res.data;
  },
};
