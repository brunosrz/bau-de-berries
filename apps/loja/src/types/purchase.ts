import type { Game } from "./game";

// Mirrors the backend PurchaseResponse record: id, purchaseDate, and the full
// game (which serializes identically to /games/all, so it reuses the Game type).
export interface Purchase {
  id: string;
  purchaseDate: string;
  game: Game;
}
