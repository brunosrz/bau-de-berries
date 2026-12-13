import { m } from "../../paraglide/messages";
import { useState, useEffect } from "react";
import { Coins, Gamepad2, Star } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { StoreApiError } from "../../services/api";
import { gameService } from "../../services/gameService";
import { formatBRL } from "../../utils/rewards";

type SyncStatus =
  { kind: "idle" } | { kind: "loading" } | { kind: "result"; status: number; message: string };

interface Stat {
  icon: LucideIcon;
  label: string;
  value: string;
  /** Set when the number can't be produced yet, so the card can explain itself. */
  note?: string;
}

// One page, deliberately oversized: enough to make m.store_admin_avg_rating() and
// m.store_admin_catalogue_value() meaningful for a store this size without going back to
// downloading the entire table, which is what pagination just fixed.
const SAMPLE_SIZE = 200;

export default function AdminDashboard() {
  const [stats, setStats] = useState<Stat[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [sync, setSync] = useState<SyncStatus>({ kind: "idle" });

  async function handleSyncRawg() {
    setSync({ kind: "loading" });
    try {
      const data = await gameService.syncFromRawg();
      // Success path — reachable only once the backend actually implements it.
      setSync({ kind: "result", status: 200, message: data.message ?? m.store_ok() });
    } catch (err) {
      // 501 is the expected response today; surface whatever the backend sent
      // so the demo shows the real status/message, not a generic error string.
      if (err instanceof StoreApiError) {
        const body = err.data;
        const message =
          body && typeof body === "object" && "message" in body && typeof body.message === "string"
            ? body.message
            : undefined;
        setSync({
          kind: "result",
          status: err.status,
          message: message ?? m.store_request_failed({ status: String(err.status) }),
        });
      } else {
        setSync({ kind: "result", status: 0, message: m.store_network_error() });
      }
    }
  }

  useEffect(() => {
    let cancelled = false;

    // allSettled, not all: one failing endpoint shouldn't blank out the stats
    // that do work.
    //
    // Both endpoints are paginated now, which splits the four cards in two.
    // The counts are exact — `totalElements` is the whole table, whatever page
    // came back. The two derived numbers can only see the rows in hand, so this
    // asks for one oversized page and says so on the card when the catalogue
    // outgrows it. Better a labelled sample than a confidently wrong average.
    Promise.allSettled([gameService.getPage({ size: SAMPLE_SIZE })]).then(([gamesResult]) => {
      if (cancelled) return;

      const gamesFailed = gamesResult.status === "rejected";

      const gamesPage = gamesResult.status === "fulfilled" ? gamesResult.value : null;
      const games = gamesPage?.content ?? [];
      const totalGames = gamesPage?.totalElements ?? 0;
      const partial = totalGames > games.length;
      const sampleNote = partial
        ? m.store_admin_sample_note({ shown: String(games.length), total: String(totalGames) })
        : undefined;

      const catalogueValue = games.reduce((sum, g) => sum + (g.price ?? 0), 0);
      const rated = games.filter((g) => typeof g.rating === "number");
      const avgRating = rated.length
        ? rated.reduce((sum, g) => sum + g.rating, 0) / rated.length
        : 0;

      setStats([
        {
          icon: Gamepad2,
          label: m.store_admin_total_games(),
          value: gamesFailed ? "—" : String(totalGames),
          note: gamesFailed ? m.store_admin_games_unreachable() : undefined,
        },
        // "Orders Today" and "Revenue" both need purchase data, and no
        // purchase endpoint exists yet. These two are derived from the
        // catalogue instead — swap them back once purchases are wired up.
        {
          icon: Star,
          label: m.store_admin_avg_rating(),
          value: gamesFailed || !rated.length ? "—" : avgRating.toFixed(1),
          note: gamesFailed ? undefined : sampleNote,
        },
        {
          icon: Coins,
          label: m.store_admin_catalogue_value(),
          value: gamesFailed ? "—" : formatBRL(catalogueValue),
          note: gamesFailed ? undefined : sampleNote,
        },
      ]);

      setIsLoading(false);
    });

    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <div className="admin-dashboard">
      <h2 className="page-title">{m.store_admin_dashboard()}</h2>

      {isLoading ? (
        <div className="stats-grid" role="status" aria-label={m.store_admin_loading_stats()}>
          {Array.from({ length: 4 }, (_, i) => (
            <div key={i} className="skeleton skeleton-stat" />
          ))}
        </div>
      ) : (
        <div className="stats-grid">
          {stats.map((stat) => (
            <div key={stat.label} className="stat-card">
              <stat.icon className="stat-icon" aria-hidden="true" />
              <div className="stat-info">
                <span className="stat-label">{stat.label}</span>
                <span className="stat-value">{stat.value}</span>
                {stat.note && <span className="stat-note">{stat.note}</span>}
              </div>
            </div>
          ))}
        </div>
      )}

      <section className="admin-section">
        <h3 className="section-title">{m.store_admin_catalogue_sync()}</h3>
        <p className="section-subtitle">{m.store_admin_sync_description()}</p>
        <button
          type="button"
          className="btn-primary"
          onClick={handleSyncRawg}
          disabled={sync.kind === "loading"}
        >
          {sync.kind === "loading" ? m.store_admin_syncing() : m.store_admin_sync_rawg()}
        </button>
        {sync.kind === "result" && (
          <p className="sync-result">
            <strong>HTTP {sync.status}</strong> — {sync.message}
          </p>
        )}
      </section>
    </div>
  );
}
