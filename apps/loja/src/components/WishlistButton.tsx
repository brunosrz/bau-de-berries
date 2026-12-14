import { m } from "../paraglide/messages";
import { useState } from "react";
import { Heart } from "lucide-react";
import type { Game } from "../types/game";
import { useWishlist } from "../hooks/useWishlist";

interface WishlistButtonProps {
  game: Game;
  /** "icon" is the small heart on a card; "labelled" is the full button on a hero. */
  variant?: "icon" | "labelled";
}

// How long the heart pops when it lights up.
const POP_MS = 300;

export default function WishlistButton({ game, variant = "labelled" }: WishlistButtonProps) {
  const { has, toggle } = useWishlist();
  const [isPopping, setIsPopping] = useState(false);
  const wished = has(game.id);

  async function handleClick(e: React.MouseEvent) {
    // On a card, the heart must not also select the card.
    e.stopPropagation();
    if (!wished) {
      setIsPopping(true);
      setTimeout(() => setIsPopping(false), POP_MS);
    }
    await toggle(game);
  }

  const label = wished ? m.store_remove_wishlist() : m.store_add_wishlist();

  return (
    <button
      type="button"
      className={`wishlist-btn wishlist-btn-${variant} ${wished ? "is-wished" : ""} ${
        isPopping ? "is-popping" : ""
      }`}
      onClick={handleClick}
      aria-pressed={wished}
      aria-label={variant === "icon" ? label : undefined}
      title={variant === "icon" ? label : undefined}
    >
      <Heart aria-hidden="true" fill={wished ? "currentColor" : "none"} />
      {variant === "labelled" && (
        <span>{wished ? m.store_wishlisted() : m.store_wishlist_short()}</span>
      )}
    </button>
  );
}
