import { m } from "../paraglide/messages";
import { useNavigate } from "../router/compat.tsx";
import type { CSSProperties } from "react";
import type { Game } from "../types/game";
import { parseGenres } from "../utils/genre";
import { formatBRL } from "../utils/rewards";
import StarRating from "./StarRating.tsx";
import WishlistButton from "./WishlistButton";

interface GameCardProps {
  game: Game;
  /** Position in the grid; drives the staggered arrival. */
  index?: number;
  isSelected: boolean;
  onSelect: (game: Game) => void;
}

export default function GameCard({ game, index = 0, isSelected, onSelect }: GameCardProps) {
  const navigate = useNavigate();
  const genres = parseGenres(game.genre);

  // Selecting the card swaps the hero; "View Details" is a separate, explicit
  // action so neither gesture steals the other.
  function handleKeyDown(e: React.KeyboardEvent<HTMLElement>) {
    if (e.target !== e.currentTarget) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onSelect(game);
    }
  }

  return (
    <article
      className={`game-card ${isSelected ? "selected" : ""}`}
      style={{ "--i": index } as CSSProperties}
      role="button"
      tabIndex={0}
      aria-pressed={isSelected}
      onClick={() => onSelect(game)}
      onKeyDown={handleKeyDown}
    >
      <div className="game-card-image-wrapper">
        <img src={game.imageUrl} alt={game.title} />
        <WishlistButton game={game} variant="icon" />
      </div>

      <div className="game-card-info">
        <span className="game-card-genre">
          {genres.length > 0 ? genres.slice(0, 2).join(" · ") : m.store_uncategorized()}
        </span>
        <h3 className="game-card-title" title={game.title}>
          {game.title}
        </h3>
        <StarRating rating={game.rating} />
        <p className="game-card-price">{formatBRL(game.price)}</p>

        <button
          className="game-card-view"
          onClick={(e) => {
            e.stopPropagation();
            navigate(`/games/${game.id}`);
          }}
        >
          {m.store_view_details()}
        </button>
      </div>
    </article>
  );
}
