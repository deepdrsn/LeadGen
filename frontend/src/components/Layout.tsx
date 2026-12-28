import { useState } from "react";
import { NavLink, Outlet, useNavigate } from "react-router-dom";
import { Icon } from "./Icon";
import { api, auth } from "../api";
import { useSession } from "../session";

const NAV = [
  { to: "/app", label: "Overview", icon: "dashboard", end: true },
  { to: "/app/discover", label: "Lead discovery", icon: "search", end: false },
  { to: "/app/leads", label: "Leads", icon: "leads", end: false },
  { to: "/app/applications", label: "Applications", icon: "briefcase", end: false },
  { to: "/app/follow-ups", label: "Follow-ups", icon: "activity", end: false },
  { to: "/app/clients", label: "Clients", icon: "clients", end: false },
  { to: "/app/settings", label: "Settings", icon: "settings", end: false },
];

function Brand({ compact = false, light = false }: { compact?: boolean; light?: boolean }) {
  return (
    <div className="flex items-center gap-2.5">
      <span className="brand-mark"><b>L</b></span>
      {!compact && (
        <div className="leading-tight">
          <p className="brand-name">Lead<span>Gen</span></p>
          {!light && <p className="brand-subtitle">Opportunity workspace</p>}
        </div>
      )}
    </div>
  );
}

export default function Layout() {
  const navigate = useNavigate();
  const [mobileOpen, setMobileOpen] = useState(false);
  const { username } = useSession();
  const onLogout = async () => {
    try {
      await api.logout();
    } catch {
      // Even if the server call fails, clear the local session.
    }
    auth.clearToken();
    navigate("/", { replace: true });
  };

  return (
    <div className="app-shell">
      <aside className={`app-sidebar ${mobileOpen ? "open" : ""}`}>
        <NavLink to="/app" className="sidebar-brand" onClick={() => setMobileOpen(false)}>
          <Brand />
        </NavLink>
        <div className="workspace-card">
          <span>LEADGEN WORKSPACE</span>
          <b>Personal workspace</b>
        </div>
        <nav className="side-nav" aria-label="Primary">
          {NAV.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              onClick={() => setMobileOpen(false)}
              className={({ isActive }) => `side-link ${isActive ? "active" : ""}`}
            >
              <Icon name={item.icon} className="side-icon" />
              {item.label}
            </NavLink>
          ))}
        </nav>
        <div className="sidebar-account">
          <NavLink to="/app/profile" className="profile-link">
            <span className="avatar">{username.slice(0, 2).toUpperCase()}</span>
            <span><b>{username}</b><small>Your profile</small></span>
          </NavLink>
          <button
            onClick={onLogout}
            className="side-link logout"
          >
            <Icon name="close" className="side-icon" />
            Sign out
          </button>
        </div>
      </aside>
      {mobileOpen && <button className="sidebar-backdrop" aria-label="Close menu" onClick={() => setMobileOpen(false)} />}
      <main className="app-main">
        <header className="app-topbar">
          <button className="mobile-menu" aria-label="Open menu" onClick={() => setMobileOpen(true)}>☰</button>
          <span className="topbar-search">⌕ &nbsp; Search your workspace...</span>
          <span className="topbar-user">{username}</span>
        </header>
        <div className="app-content"><Outlet /></div>
      </main>
    </div>
  );
}