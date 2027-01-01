import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import type { Stats } from "../types";
import StatCard from "../components/StatCard";
import Spinner from "../components/Spinner";
import Button from "../components/Button";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";
import { useSession } from "../session";
import { useNavigate } from "react-router-dom";

function timeOfDayGreeting() {
  const h = new Date().getHours();
  if (h < 12) return "Good morning";
  if (h < 18) return "Good afternoon";
  return "Good evening";
}

export default function Dashboard() {
  const { username } = useSession();
  const navigate = useNavigate();
  const [stats, setStats] = useState<Stats | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const { notify } = useToast();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const s = await api.stats();
      setStats(s);
      setLoadError(null);
    } catch (e) {
      const message = e instanceof Error ? e.message : "Failed to load stats";
      setLoadError(message);
      notify(message, "error");
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  if (loading) {
    return (
      <div className="grid min-h-[50vh] place-items-center">
        <div className="flex flex-col items-center gap-3 text-slate-500">
          <Spinner className="h-7 w-7" />
          <p>Loading dashboard…</p>
        </div>
      </div>
    );
  }

  if (!stats) {
    return (
      <div className="space-y-4 py-10 text-center">
        <p className="text-sm text-rose-600">{loadError ?? "Dashboard data is unavailable."}</p>
        <Button variant="secondary" onClick={() => void load()}>Retry</Button>
      </div>
    );
  }

  return (
    <div className="space-y-5">
      <div className="page-header">
        <div>
          <h1 className="page-title">{timeOfDayGreeting()}, {username}</h1>
          <p className="page-description">Your opportunity and application overview</p>
        </div>
        <Button
          variant="secondary"
          size="sm"
          icon={<Icon name="copy" className="h-4 w-4" />}
          onClick={async () => {
            await navigator.clipboard.writeText(
              `Leads: ${stats.total_leads}, Clients: ${stats.total_clients}, Applications: ${stats.total_applications}, Follow-ups due: ${stats.due_applications}`,
            );
            notify("Dashboard summary copied");
          }}
        >
          Copy summary
        </Button>
      </div>

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
          {/* Stats cards */}
          {stats.total_leads > 0 ? (
            <StatCard
              label="Total Leads"
              value={stats.total_leads}
              sub={stats.new_leads > 0 ? `New: ${stats.new_leads}` : ""}
              icon={<Icon name="inbox" className="text-green-500" />}
            />
          ) : (
            <StatCard
              label="Total Leads"
              value={0}
              sub="No leads yet"
              icon={<Icon name="inbox" className="text-slate-400" />}
            />
          )}

          {stats.total_clients > 0 ? (
            <StatCard
              label="Total Clients"
              value={stats.total_clients}
              sub={stats.active_clients > 0 ? `Active: ${stats.active_clients}` : ""}
              icon={<Icon name="users" className="text-green-500" />}
            />
          ) : (
            <StatCard
              label="Total Clients"
              value={0}
              sub="No clients yet"
              icon={<Icon name="users" className="text-slate-400" />}
            />
          )}

          <StatCard
            label="Applications"
            value={stats.total_applications}
            sub={`${stats.interviewed} interviewed`}
            icon={<Icon name="user" className="text-green-500" />}
          />
          <StatCard
            label="Due for follow-up"
            value={stats.due_applications}
            sub={stats.due_applications > 0 ? "Action needed" : "All caught up"}
            icon={<Icon name="send" className="text-slate-400" />}
          />
        </div>

        {/* Recent activity section */}
        <div className="mt-6 rounded-xl bg-white border border-slate-200 p-6">
          <h2 className="text-xl font-bold text-slate-900 mb-4">Recent Activity</h2>
          {stats.total_applications > 0 ? (
            <div className="space-y-3">
              <p className="text-sm text-slate-500">
                {stats.applied_leads} leads applied, {stats.hired} hired this month
              </p>
              <Button
                variant="green"
                size="sm"
                onClick={() => navigate("/app/applications")}
              >
                View all
              </Button>
            </div>
          ) : (
            <p className="text-sm text-slate-500">No activity yet — start by adding leads!</p>
          )}
        </div>
      </div>
  );
}