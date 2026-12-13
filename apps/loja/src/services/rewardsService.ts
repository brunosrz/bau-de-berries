import api from "./api";
import type { RewardsSummary } from "../types/rewards";

// Reads the store-specific reward ledger, scoped by the shared account session.
export const rewardsService = {
  getMine: async (): Promise<RewardsSummary> => {
    const res = await api.get<RewardsSummary>("/rewards/me");
    return res.data;
  },
};
