import { useEffect, useState, type FormEvent } from "react";
import { NavLink, Outlet, useNavigate } from "react-router-dom";
import { Icon } from "./Icon";
import { api, auth } from "../api";
import { useSession } from "../session";
import { useToast } from "./Toast";

const NAV = [
  { to: "/app", label: "Overview", icon: "dashboard", end: true },
  { to: "/app/discover", label: "Discover Leads", icon: "search", end: false },
  { to: "/app/leads", label: "All Leads", icon: "leads", end: false },
  { to: "/app/outreach", label: "Outreach", icon: "send", end: false },
  { to: "/app/clients", label: "Clients", icon: "clients", end: false },
  { to: "/app/applications", label: "Applications", icon: "briefcase", end: false },
  { to: "/app/follow-ups", label: "Follow-ups", icon: "activity", end: false },
  { to: "/app/profile", label: "Profile", icon: "user", end: false },
  { to: "/app/settings", label: "Settings", icon: "settings", end: false },
];

function Brand() {
  return (
    <div className="sidebar-brand-content">
      <span className="brand-mark"><b>L</b></span>
      <span className="brand-name">Lead<span>Gen</span></span>
    </div>
  );
}

export default function Layout() {
  const navigate = useNavigate();
  const [mobileOpen, setMobileOpen] = useState(false);
  const [searchText, setSearchText] = useState("");
  const [dueCount, setDueCount] = useState(0);
  const { username, role } = useSession();
  const { notify } = useToast();

  useEffect(() => {
    let active = true;
    api.stats().then((stats) => {
      if (active) setDueCount(stats.due_applications);
    }).catch((error: unknown) => {
      if (active) notify(error instanceof Error ? error.message : "Could not load notifications", "error");
    });
    return () => { active = false; };
  }, [notify]);

  const onLogout = async () => {
    try {
      await api.logout();
    } catch {
      // Clear the local session even if the server-side logout request fails.
    }
    auth.clearToken();
    navigate("/", { replace: true });
  };

  const runSearch = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const query = searchText.trim();
    navigate(query ? `/app/discover?q=${encodeURIComponent(query)}` : "/app/discover");
    setMobileOpen(false);
  };

  return (
    <div className="app-shell">
      <aside className={`app-sidebar ${mobileOpen ? "open" : ""}`}>
        <NavLink to="/app" className="sidebar-brand" onClick={() => setMobileOpen(false)}>
          <Brand />
        </NavLink>
        <div className="workspace-card">
          <span>WORKSPACE</span>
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
          {role === "admin" && (
            <NavLink
              to="/app/admin"
              onClick={() => setMobileOpen(false)}
              className={({ isActive }) => `side-link ${isActive ? "active" : ""}`}
            >
              <Icon name="settings" className="side-icon" />
              Administration
            </NavLink>
          )}
        </nav>
        <div className="upgrade-card">
          <span className="upgrade-icon"><Icon name="sparkles" /></span>
          <b>Find your next opportunity</b>
          <p>Keep your leads and applications organized in one place.</p>
          <NavLink to="/app/settings" onClick={() => setMobileOpen(false)}>
            Explore workspace <Icon name="arrowUp" />
          </NavLink>
        </div>
        <div className="sidebar-account">
          <NavLink to="/app/profile" className="profile-link">
            <span className="avatar">{username.slice(0, 2).toUpperCase()}</span>
            <span className="profile-copy"><b>{username}</b><small>Personal workspace</small></span>
          </NavLink>
          <button onClick={() => void onLogout()} className="side-link logout">
            <Icon name="close" className="side-icon" />
            Log out
          </button>
        </div>
      </aside>
      {mobileOpen && <button className="sidebar-backdrop" aria-label="Close menu" onClick={() => setMobileOpen(false)} />}
      <main className="app-main">
        <header className="app-topbar">
          <button className="mobile-menu" aria-label="Open menu" onClick={() => setMobileOpen(true)}>
            <Icon name="menu" />
          </button>
          <form className="topbar-search-form" role="search" onSubmit={runSearch}>
            <Icon name="search" className="topbar-search-icon" />
            <input
              value={searchText}
              onChange={(event) => setSearchText(event.target.value)}
              placeholder="Search opportunities..."
              aria-label="Search opportunities"
            />
          </form>
          <div className="topbar-actions">
            <button
              className="notification-button"
              aria-label={`${dueCount} follow-ups due`}
              onClick={() => navigate("/app/follow-ups")}
              title="View follow-ups"
            >
              <Icon name="bell" />
              {dueCount > 0 && <span className="notification-count">{dueCount > 9 ? "9+" : dueCount}</span>}
            </button>
            <NavLink to="/app/profile" className="topbar-profile" aria-label={`Open ${username} profile`}>
              <span className="avatar">{username.slice(0, 2).toUpperCase()}</span>
              <span>{username}</span>
              <Icon name="chevronDown" className="topbar-chevron" />
            </NavLink>
          </div>
        </header>
        <div className="app-content"><Outlet /></div>
      </main>
    </div>
  );
}
