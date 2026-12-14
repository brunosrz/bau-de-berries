import { m } from "../paraglide/messages";
import { useEffect, useRef, useState } from "react";
import {
  BookOpen,
  Gamepad2,
  Heart,
  House,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
} from "lucide-react";
import { NavLink, Link, useNavigate } from "../router/compat.tsx";
import type { CSSProperties } from "react";
import { useAuth } from "../hooks/useAuth";
import { useQuickLaunch } from "../hooks/useQuickLaunch";
import StoreBrand from "./StoreBrand";

interface SideBarProps {
  isOpen: boolean;
  onToggle: () => void;
}

// Every entry here must correspond to a route in AppRoutes — anything else
// falls through to the catch-all and bounces the user somewhere confusing.
// Cart deliberately isn't here: it's a user-scoped action, not a place, so it
// lives in the navbar action cluster where it survives a collapsed sidebar.
const navItems = [
  { icon: House, label: m.store_nav_home(), to: "/" },
  { icon: Search, label: m.store_nav_browse(), to: "/browse" },
  { icon: BookOpen, label: m.store_nav_library(), to: "/library" },
  { icon: Heart, label: m.store_nav_wishlist(), to: "/wishlist" },
];

// How long the finishing Quick Launch row glows as it hands the spotlight to the hero.
const HANDOFF_MS = 300;

export default function SideBar({ isOpen, onToggle }: SideBarProps) {
  const navigate = useNavigate();
  const { isAdmin } = useAuth();

  // Quick Launch is the user's own shelf, not the store: the list comes from
  // GET /purchases/me via QuickLaunchProvider, so an unowned game can't appear
  // here. It used to render the catalogue's first few rows, which meant the
  // strip was offering games the user hadn't bought.
  const { library, activeId, cycle, cycleMs } = useQuickLaunch();

  // When a turn ends, the row that was filling flashes blue at the same
  // instant the hero starts its swap — the eye is led from row to stage.
  const [handoffId, setHandoffId] = useState<number | null>(null);
  const lastActiveId = useRef(activeId);
  useEffect(() => {
    const finished = lastActiveId.current;
    lastActiveId.current = activeId;
    if (cycle === 0 || finished === null) return;
    setHandoffId(finished);
    const timer = setTimeout(() => setHandoffId(null), HANDOFF_MS);
    return () => clearTimeout(timer);
  }, [cycle, activeId]);

  return (
    <aside className={`sidebar ${isOpen ? "" : "collapsed"}`}>
      <div className="sidebar-header">
        {isOpen && <StoreBrand />}
        <button
          className="sidebar-toggle"
          type="button"
          onClick={onToggle}
          aria-label={isOpen ? m.store_collapse_sidebar() : m.store_expand_sidebar()}
          aria-expanded={isOpen}
        >
          {isOpen ? <PanelLeftClose aria-hidden="true" /> : <PanelLeftOpen aria-hidden="true" />}
        </button>
      </div>

      <ul className="sidebar-nav">
        {navItems.map((item) => (
          <li key={item.label}>
            {/* NavLink, not <a href> — a plain anchor triggers a full page
                reload, which remounts the app and throws away auth state. */}
            <NavLink to={item.to} className="sidebar-nav-item" end>
              <item.icon className="nav-icon" aria-hidden="true" />
              {isOpen && <span>{item.label}</span>}
            </NavLink>
          </li>
        ))}
      </ul>

      {isOpen && library.length > 0 && (
        <div className="quick-launch">
          <span className="quick-launch-label">{m.store_quick_launch()}</span>
          <div className="quick-launch-list">
            {library.map((game) => {
              const isFilling = game.id === activeId;

              return (
                <button
                  type="button"
                  key={game.id}
                  className={`quick-launch-item ${isFilling ? "is-filling" : ""} ${
                    game.id === handoffId ? "is-handoff" : ""
                  }`}
                  // Two identical keyframes alternating by turn. A CSS animation
                  // only restarts when its NAME changes, and on a one-game
                  // library the class never leaves this row — so without the
                  // flip the fill would play once and stay full forever. This
                  // beats the usual remove-class/force-reflow/re-add trick:
                  // no imperative DOM, no remount, no image flash.
                  data-phase={cycle % 2 === 0 ? "a" : "b"}
                  // The 8s lives in one place (CYCLE_MS) and is handed to CSS
                  // here, so the fill and the timer cannot drift apart by
                  // someone editing one and forgetting the other.
                  style={{ "--ql-cycle": `${cycleMs}ms` } as CSSProperties}
                  onClick={() => navigate(`/games/${game.id}`)}
                >
                  <img src={game.imageUrl} alt="" />
                  <span>{game.title}</span>
                </button>
              );
            })}
          </div>
        </div>
      )}

      {/* Surface switch — only admins can cross into the console, so it only
          shows for them. Pinned to the bottom so it reads as "leave this
          surface", not another store destination. */}
      {isAdmin && (
        <div className="sidebar-footer">
          <Link to="/admin" className="sidebar-switch" title={m.store_admin_console()}>
            <Gamepad2 className="nav-icon" aria-hidden="true" />
            {isOpen && <span>{m.store_admin_console()}</span>}
          </Link>
        </div>
      )}
    </aside>
  );
}
