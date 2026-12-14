import { m } from "../../paraglide/messages";
import { useState } from "react";
import { Link, useNavigate } from "../../router/compat.tsx";
import { ShoppingCart } from "lucide-react";
import { useCart } from "../../hooks/useCart";
import { useAuth } from "../../hooks/useAuth";
import { useRewards } from "../../hooks/useRewards";
import CheckoutModal from "../../components/checkout/CheckoutModal";
import { canRedeem, formatPoints, formatBRL, pointsEarned, randsFor } from "../../utils/rewards";
import type { Order } from "../../types/order";

const REMOVE_MS = 150;

export default function CartPage() {
  const { items, total, remove, clear } = useCart();
  const { isAuthenticated } = useAuth();
  const {
    rewards,
    isLoading: rewardsLoading,
    error: rewardsError,
    reload: reloadRewards,
  } = useRewards(isAuthenticated);
  const navigate = useNavigate();

  const [checkoutOpen, setCheckoutOpen] = useState(false);
  const [removingId, setRemovingId] = useState<number | null>(null);

  // Let the row fade before it leaves the list.
  function handleRemove(gameId: number) {
    setRemovingId(gameId);
    setTimeout(() => {
      remove(gameId);
      setRemovingId(null);
    }, REMOVE_MS);
  }

  async function handleSuccess(order: Order) {
    setCheckoutOpen(false);
    clear();
    await reloadRewards();
    navigate("/library", { state: { orderRef: order.paymentReference } });
  }

  if (items.length === 0) {
    return (
      <div className="cart-page">
        <h2 className="page-title">{m.store_cart_title()}</h2>
        <div className="empty-state">
          <ShoppingCart className="empty-state-icon" aria-hidden="true" />
          <h3 className="empty-state-title">{m.store_cart_empty()}</h3>
          <p className="empty-state-text">{m.store_cart_empty_description()}</p>
          <Link to="/browse" className="btn-primary">
            {m.store_browse_store()}
          </Link>
        </div>
      </div>
    );
  }

  const balance = rewards?.balance ?? 0;

  return (
    <div className="cart-page">
      <h2 className="page-title">{m.store_cart_title()}</h2>

      {rewardsError && (
        <p className="alert alert-error" role="status">
          {rewardsError}
        </p>
      )}

      <ul className="cart-list">
        {items.map((game) => (
          <li key={game.id} className={`cart-item ${removingId === game.id ? "is-removing" : ""}`}>
            <img className="cart-item-thumb" src={game.imageUrl} alt="" />
            <Link to={`/games/${game.id}`} className="cart-item-title">
              {game.title}
            </Link>
            <span className="cart-item-price">{formatBRL(game.price)}</span>
            <button
              className="btn-outline btn-sm"
              onClick={() => handleRemove(game.id)}
              aria-label={m.store_remove_game({ title: game.title })}
            >
              {m.store_cart_remove()}
            </button>
          </li>
        ))}
      </ul>

      <p className="cart-rewards-hint">
        <span>{m.store_earned_points({ points: formatPoints(pointsEarned(total)) })}</span>
        {canRedeem(balance) && (
          <span>{m.store_points_available({ amount: formatBRL(randsFor(balance)) })}</span>
        )}
      </p>

      <div className="cart-summary">
        <span className="cart-total">
          {m.store_total()} <strong>{formatBRL(total)}</strong>
        </span>
        <button className="btn-primary" onClick={() => setCheckoutOpen(true)}>
          {m.store_checkout()}
        </button>
      </div>

      <CheckoutModal
        open={checkoutOpen}
        items={items}
        rewardBalance={balance}
        rewardsLoading={rewardsLoading}
        onClose={() => setCheckoutOpen(false)}
        onSuccess={handleSuccess}
      />
    </div>
  );
}
