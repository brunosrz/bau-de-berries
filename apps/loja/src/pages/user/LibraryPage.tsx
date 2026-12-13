import { m } from "../../paraglide/messages";
import { useState } from "react";
import { Link, useNavigate } from "../../router/compat.tsx";
import { Gamepad2 } from "lucide-react";
import type { Game } from "../../types/game";
import { usePurchases } from "../../hooks/usePurchases";
import GameGrid from "../../components/game/GameGrid";
import GameGridSkeleton from "../../components/game/GameGridSkeleton";

export default function LibraryPage() {
  const navigate = useNavigate();
  const { purchases, isLoading, error } = usePurchases();
  const [selectedGame, setSelectedGame] = useState<Game | null>(null);
  const games = purchases.map((p) => p.game);

  if (isLoading) {
    return (
      <div className="library-page">
        <h2 className="page-title">{m.store_library_title()}</h2>
        <GameGridSkeleton count={8} />
      </div>
    );
  }

  return (
    <div className="library-page">
      <h2 className="page-title">{m.store_library_title()}</h2>

      {error && <p className="alert alert-error">{error}</p>}

      {!error && games.length === 0 ? (
        <div className="empty-state">
          <Gamepad2 className="empty-state-icon" aria-hidden="true" />
          <h3 className="empty-state-title">{m.store_library_empty()}</h3>
          <p className="empty-state-text">{m.store_library_empty_description()}</p>
          <Link to="/browse" className="btn-primary">
            {m.store_browse_store()}
          </Link>
        </div>
      ) : (
        <GameGrid
          items={games}
          selectedGame={selectedGame}
          onSelectItem={(game) => {
            setSelectedGame(game);
            navigate(`/games/${game.id}`);
          }}
        />
      )}
    </div>
  );
}
