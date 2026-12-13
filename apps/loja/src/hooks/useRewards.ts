import { useCallback, useEffect, useState } from "react";
import { rewardsService } from "../services/rewardsService";
import { m } from "../paraglide/messages";
import type { RewardsSummary } from "../types/rewards";

/** The signed-in user's points balance and recent ledger. */
export function useRewards(enabled = true) {
  const [rewards, setRewards] = useState<RewardsSummary | null>(null);
  const [isLoading, setIsLoading] = useState(enabled);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    if (!enabled) {
      setRewards(null);
      setError(null);
      setIsLoading(false);
      return;
    }
    setIsLoading(true);
    try {
      setRewards(await rewardsService.getMine());
      setError(null);
    } catch {
      setRewards(null);
      setError(m.store_rewards_load_failed());
    } finally {
      setIsLoading(false);
    }
  }, [enabled]);

  useEffect(() => {
    void reload();
  }, [reload]);

  return { rewards, isLoading, error, reload };
}
