import { NavLink, Outlet } from "react-router-dom";
import { Icon } from "./Icon";
import WalletButton from "./WalletButton";
import { api, auth } from "../api";
import { useSession } from "../session";

const NAV = [
  { to: "/", label: "Dashboard", icon: "dashboard", end: true },
  { to: "/leads", label: "Leads", icon: "leads", end: false },
  { to: "/discover", label: "Discover", icon: "search", end: false },
  { to: "/applications", label: "Applications", icon: "activity", end: false },
  { to: "/clients", label: "Clients", icon: "clients", end: false },
  { to: "/contracts", label: "Contracts", icon: "contracts", end: false },
  { to: "/settings", label: "Settings", icon: "settings", end: false },
];

function Brand({ compact = false }: { compact?: boolean }) {
  return (
    <div className="flex items-center gap-2.5">
      <div className="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-indigo-600 text-white">
        <Icon name="contracts" className="h-5 w-5" />
      </div>
      {!compact && (
        <div className="leading-tight">
          <p className="text-sm font-bold text-white">LeadGen</p>
          <p className="text-[11px] text-slate-400">deals · pipeline · escrow</p>
        </div>
      )}
    </div>
  );
}

function NavItems({ onNavigate }: { onNavigate?: () => void }) {
  return (
    <nav className="flex gap-1 overflow-x-auto lg:flex-col lg:overflow-visible" aria-label="Primary">
      {NAV.map((item) => (
        <NavLink
          key={item.to}
          to={item.to}
          end={item.end}
          onClick={onNavigate}
          className={({ isActive }) =>
            `flex shrink-0 items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-indigo-400 ${
              isActive
                ? "bg-indigo-600 text-white"
                : "text-slate-300 hover:bg-slate-800 hover:text-white"
            }`
          }
        >
          <Icon name={item.icon} className="h-5 w-5 shrink-0" />
          <span className="whitespace-nowrap">{item.label}</span>
        </NavLink>
      ))}
    </nav>
  );
}

function UserChip({ compact = false }: { compact?: boolean }) {
  const { username } = useSession();
  const initials = username.slice(0, 2).toUpperCase();
  return (
    <NavLink
      to="/settings"
      className="flex items-center gap-3 rounded-xl border border-slate-800 bg-slate-800/60 px-3 py-2.5 transition-colors hover:border-indigo-500/40 hover:bg-slate-800"
      title="Your profile"
    >
      <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-gradient-to-br from-indigo-500 to-fuchsia-500 text-xs font-bold text-white">
        {initials}
      </span>
      {!compact && (
        <span className="min-w-0 leading-tight">
          <span className="block truncate text-sm font-semibold text-white">@{username}</span>
          <span className="block text-[11px] text-slate-400">Your profile</span>
        </span>
      )}
    </NavLink>
  );
}

export default function Layout() {
  const onLogout = async () => {
    try {
      await api.logout();
    } catch {
      // Even if the server call fails, clear the local session.
    }
    auth.clearToken();
    window.location.reload();
  };

  return (
    <div className="min-h-screen lg:flex">
      <aside className="hidden w-60 shrink-0 flex-col bg-slate-900 lg:flex">
        <div className="px-5 pt-5">
          <Brand />
        </div>
        <div className="flex-1 overflow-y-auto px-4 py-5">
          <NavItems />
        </div>
        <div className="space-y-2 border-t border-slate-800 px-4 py-4">
          <WalletButton variant="dark" />
          <UserChip />
          <button
            onClick={onLogout}
            className="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium text-slate-300 transition-colors hover:bg-slate-800 hover:text-white"
          >
            <Icon name="close" className="h-4 w-4 shrink-0" />
            <span>Log out</span>
          </button>
        </div>
      </aside>

      <div className="min-w-0 flex-1">
        <header className="sticky top-0 z-30 border-b border-slate-200 bg-white/85 backdrop-blur lg:hidden">
          <div className="flex items-center gap-3 px-4 py-3">
            <Brand compact />
            <div className="ml-auto flex items-center gap-2">
              <UserChip compact />
              <WalletButton variant="light" />
              <button
                onClick={onLogout}
                aria-label="Log out"
                className="grid h-9 w-9 place-items-center rounded-lg p-2 text-slate-500 transition-colors hover:bg-slate-100 hover:text-slate-900"
              >
                <Icon name="close" className="h-4 w-4" />
              </button>
            </div>
          </div>
          <div className="px-4 pb-2.5">
            <NavItems />
          </div>
        </header>

        <main className="mx-auto w-full max-w-7xl px-4 py-6 lg:px-8">
          <Outlet />
        </main>
      </div>
    </div>
  );
}