import { m } from "../../paraglide/messages";
import { useState, useEffect } from "react";
import { useParams, useNavigate, Link } from "../../router/compat.tsx";
import StarRating from "../../components/StarRating.tsx";
import WishlistButton from "../../components/WishlistButton";
import { gameService } from "../../services/gameService";
import { useCart } from "../../hooks/useCart";
import { usePurchases } from "../../hooks/usePurchases";
import { parseGenres } from "../../utils/genre";
import type { Game } from "../../types/game";
import { formatBRL } from "../../utils/rewards";

export default function GameDetailsPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { add, has: inCart } = useCart();
  const { owns } = usePurchases();

  const [game, setGame] = useState<Game | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const gameId = Number(id);

    if (!id || Number.isNaN(gameId)) {
      setError(m.store_game_link_invalid());
      setIsLoading(false);
      return;
    }

    // Guards against a slow response for game A landing after we've already
    // navigated to game B and overwriting it.
    let cancelled = false;

    setIsLoading(true);
    setError(null);

    gameService
      .getById(gameId)
      .then((data) => {
        if (!cancelled) setGame(data);
      })
      .catch(() => {
        // The backend throws RuntimeException for a missing id, which its
        // GlobalExceptionHandler turns into a 500 — so a deleted game and a
        // genuinely broken server are indistinguishable from here.
        if (!cancelled) setError(m.store_game_load_failed());
      })
      .finally(() => {
        if (!cancelled) setIsLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [id]);

  if (isLoading) {
    return (
      <div className="game-details-page" role="status" aria-label={m.store_loading_game()}>
        <div className="skeleton skeleton-hero" />
        <div className="game-details-content">
          <div className="skeleton skeleton-line skeleton-title" />
          <div className="skeleton skeleton-line" />
          <div className="skeleton skeleton-line short" />
        </div>
      </div>
    );
  }

  if (error || !game) {
    return (
      <div className="game-details-missing">
        <h2 className="page-title">{m.store_game_unavailable()}</h2>
        <p className="game-details-missing-text">{error ?? m.store_game_load_failed()}</p>
        <Link to="/browse" className="btn-primary">
          {m.store_back_to_browse()}
        </Link>
      </div>
    );
  }

  const genres = parseGenres(game.genre);

  return (
    <div className="game-details-page">
      <div className="game-details-hero">
        <img
          src={game.heroImage || game.imageUrl}
          alt={game.title}
          className="game-details-hero-image"
        />
        <div className="hero-gradient" />
      </div>

      <div className="game-details-content">
        <button className="game-details-back" onClick={() => navigate(-1)}>
          ← {m.store_back()}
        </button>

        {genres.length > 0 && (
          <div className="game-details-genres">
            {genres.map((genre) => (
              <span key={genre} className="hero-genre">
                {genre}
              </span>
            ))}
          </div>
        )}

        <h1 className="hero-title">{game.title}</h1>
        <StarRating rating={game.rating} />
        <p className="hero-description">{game.description}</p>

        <div className="hero-actions">
          {owns(game.id) ? (
            <button className="btn-primary" disabled>
              ✓ {m.store_in_library()}
            </button>
          ) : inCart(game.id) ? (
            <button className="btn-primary" onClick={() => navigate("/cart")}>
              {m.store_in_cart_view()}
            </button>
          ) : (
            <button className="btn-primary" onClick={() => add(game)}>
              {m.store_add_to_cart({ amount: formatBRL(game.price) })}
            </button>
          )}
          <WishlistButton game={game} />
        </div>
      </div>
    </div>
  );
}
