import { useState, useEffect } from "react";
import { Gamepad2 } from "lucide-react";
import { useNavigate } from "../../router/compat.tsx";
import { gameService } from "../../services/gameService";
import type { Game } from "../../types/game";
import HeroSection from "../../components/game/HeroSection.tsx";
import GameGrid from "../../components/game/GameGrid.tsx";
import GameGridSkeleton from "../../components/game/GameGridSkeleton.tsx";
import { m } from "../../paraglide/messages";

// The landing grid is a showcase, not the catalogue — one page is the whole
// point of it. Anything past this belongs on /browse, which can actually page.
const HOME_PAGE_SIZE = 12;

export default function HomePage() {
  const navigate = useNavigate();
  const [games, setGames] = useState<Game[]>([]);
  const [selectedGame, setSelectedGame] = useState<Game | null>(null);
  const [total, setTotal] = useState(0);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    gameService
      .getPage({ size: HOME_PAGE_SIZE })
      .then((page) => {
        setGames(page.content);
        setTotal(page.totalElements);
        if (page.content.length > 0) setSelectedGame(page.content[0]);
      })
      .catch(() => setError(m.store_catalog_unavailable()))
      .finally(() => setIsLoading(false));
  }, []);

  if (isLoading) return <GameGridSkeleton count={HOME_PAGE_SIZE} withHero />;
  if (error) return <p className="alert alert-error">{error}</p>;
  if (!selectedGame) {
    return (
      <div className="empty-state">
        <Gamepad2 className="empty-state-icon" aria-hidden="true" />
        <h3 className="empty-state-title">{m.store_home_empty_title()}</h3>
        <p className="empty-state-text">{m.store_home_empty_description()}</p>
      </div>
    );
  }

  return (
    <>
      <HeroSection item={selectedGame} />
      <GameGrid
        items={games}
        heading={m.store_available_games()}
        selectedGame={selectedGame}
        onSelectItem={setSelectedGame}
        // Only offer "View All" when there is genuinely more behind it.
        onViewAll={total > games.length ? () => navigate("/browse") : undefined}
      />
    </>
  );
}
