import { m } from "../../paraglide/messages";
import { useState } from "react";
import type { ReactNode } from "react";
import { ChartNoAxesCombined, Gamepad2, PanelLeftClose, PanelLeftOpen, Store } from "lucide-react";
import { NavLink, Link } from "../../router/compat.tsx";
import Navbar from "../Navbar";
import PageTransition from "./PageTransition";
import StoreBrand from "../StoreBrand";

export default function AdminLayout({ children }: { children: ReactNode }) {
  const [isSidebarOpen, setIsSidebarOpen] = useState(true);

  const adminNavItems = [
    { icon: ChartNoAxesCombined, label: m.store_admin_dashboard(), to: "/admin" },
    { icon: Gamepad2, label: m.store_admin_games(), to: "/admin/games" },
  ];

  return (
    <div className="app-layout">
      <aside className={`sidebar ${isSidebarOpen ? "" : "collapsed"}`}>
        <div className="sidebar-header">
          {isSidebarOpen && (
            <div className="sidebar-admin-brand">
              <StoreBrand />
              <span className="admin-badge">{m.store_admin_badge()}</span>
            </div>
          )}
          <button
            className="sidebar-toggle"
            type="button"
            onClick={() => setIsSidebarOpen((prev) => !prev)}
            aria-label={isSidebarOpen ? m.store_collapse_sidebar() : m.store_expand_sidebar()}
            aria-expanded={isSidebarOpen}
          >
            {isSidebarOpen ? (
              <PanelLeftClose aria-hidden="true" />
            ) : (
              <PanelLeftOpen aria-hidden="true" />
            )}
          </button>
        </div>

        <ul className="sidebar-nav">
          {adminNavItems.map((item) => (
            <li key={item.label}>
              <NavLink to={item.to} className="sidebar-nav-item" end>
                <item.icon className="nav-icon" aria-hidden="true" />
                {isSidebarOpen && <span>{item.label}</span>}
              </NavLink>
            </li>
          ))}
        </ul>

        {/* Surface switch — the return trip to the customer store, mirroring
            the "Admin console" link the store sidebar shows admins. */}
        <div className="sidebar-footer">
          <Link to="/" className="sidebar-switch" title={m.store_admin_open_store()}>
            <Store className="nav-icon" aria-hidden="true" />
            {isSidebarOpen && <span>{m.store_back_to_store()}</span>}
          </Link>
        </div>
      </aside>

      <main className="content">
        <Navbar showCart={false} />
        <PageTransition>{children}</PageTransition>
      </main>
    </div>
  );
}
