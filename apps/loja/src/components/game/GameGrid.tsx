import { m } from "../../paraglide/messages";
import type { Game } from "../../types/game";
import GameCard from "../GameCard";

interface GameGridProps {
  items: Game[];
  heading?: string;
  selectedGame: Game | null;
  onSelectItem: (game: Game) => void;
  onViewAll?: () => void;
}

export default function GameGrid({
  items,
  heading,
  selectedGame,
  onSelectItem,
  onViewAll,
}: GameGridProps) {
  if (items.length === 0) {
    return (
      <section>
        {heading && <h2 className="game-grid-title">{heading}</h2>}
        <p className="game-grid-empty">{m.store_no_games_found()}</p>
      </section>
    );
  }

  return (
    <section>
      {heading && (
        <div className="game-grid-header">
          <h2 className="game-grid-title">{heading}</h2>
          {onViewAll && (
            <button className="game-grid-viewall" onClick={onViewAll}>
              View All →
            </button>
          )}
        </div>
      )}

      <div className="game-grid">
        {items.map((item, index) => (
          <GameCard
            key={item.id}
            game={item}
            index={index}
            isSelected={selectedGame?.id === item.id}
            onSelect={onSelectItem}
          />
        ))}
      </div>
    </section>
  );
}
