import { useState } from "react";
import type { ReactNode } from "react";
import { ChartNoAxesCombined, Gamepad2, Store } from "lucide-react";
import { NavLink, Link } from "../../router/compat.tsx";
import Navbar from "../Navbar";
import PageTransition from "./PageTransition";

export default function AdminLayout({ children }: { children: ReactNode }) {
  const [isSidebarOpen, setIsSidebarOpen] = useState(true);

  const adminNavItems = [
    { icon: ChartNoAxesCombined, label: "Dashboard", to: "/admin" },
    { icon: Gamepad2, label: "Manage Games", to: "/admin/games" },
  ];

  return (
    <div className="app-layout">
      <aside className={`sidebar ${isSidebarOpen ? "" : "collapsed"}`}>
        <div className="sidebar-header">
          {isSidebarOpen && (
            <span className="sidebar-brand">
              Baú<span className="accent"> de Berries</span>
              <span className="admin-badge">Admin</span>
            </span>
          )}
          <button className="sidebar-toggle" onClick={() => setIsSidebarOpen((prev) => !prev)}>
            ☰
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
          <Link to="/" className="sidebar-switch" title="Switch to the customer store">
            <Store className="nav-icon" aria-hidden="true" />
            {isSidebarOpen && <span>Back to store</span>}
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
