import { m } from "../../paraglide/messages";
import { useState } from "react";
import { Link, useNavigate } from "../../router/compat.tsx";
import { Heart } from "lucide-react";
import type { Game } from "../../types/game";
import { useWishlist } from "../../hooks/useWishlist";
import GameGrid from "../../components/game/GameGrid";
import GameGridSkeleton from "../../components/game/GameGridSkeleton";

export default function WishlistPage() {
  const navigate = useNavigate();
  const { items, isLoading } = useWishlist();
  const [selectedGame, setSelectedGame] = useState<Game | null>(null);
  const games = items.map((item) => item.game);

  return (
    <div className="wishlist-page">
      <h2 className="page-title">{m.store_wishlist_title()}</h2>

      {isLoading ? (
        <GameGridSkeleton count={8} />
      ) : games.length === 0 ? (
        <div className="empty-state">
          <Heart className="empty-state-icon" aria-hidden="true" />
          <h3 className="empty-state-title">{m.store_wishlist_empty()}</h3>
          <p className="empty-state-text">{m.store_wishlist_empty_description()}</p>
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
