import { useCallback, useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../api";
import type { Profile, Stats } from "../types";
import StatCard from "../components/StatCard";
import Spinner from "../components/Spinner";
import EmptyState from "../components/EmptyState";
import Button from "../components/Button";
import { Badge, statusTone } from "../components/Badge";
import { Icon } from "../components/Icon";
import { AskPratikCard } from "../components/AskPratik";
import { useToast } from "../components/Toast";
import { useSession } from "../session";

function timeOfDayGreeting() {
  const h = new Date().getHours();
  if (h < 12) return "Good morning";
  if (h < 18) return "Good afternoon";
  return "Good evening";
}

function todayLabel() {
  return new Date().toLocaleDateString(undefined, {
    weekday: "long",
    month: "long",
    day: "numeric",
  });
}

function withProtocol(url: string | null | undefined): string | null {
  if (!url || !url.startsWith("http")) return null;
  return url;
}

export default function Dashboard() {
  const { username, user } = useSession();
  const [stats, setStats] = useState<Stats | null>(null);
  const [loading, setLoading] = useState(true);
  const { notify } = useToast();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const s = await api.stats();
      setStats(s);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load stats", "error");
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  if (loading || !stats) {
    return (
      <div className="min-h-screen bg-white-lilac p-6 lg:p-8">
        <div className="flex items-center justify-center py-24">
          <Spinner className="h-8 w-8" />
          <p className="mt-4 text-slate-500">Loading dashboard…</p>
        </div>
      </div>
    );
  }

  return (
    <div className="bg-white-lilac min-h-screen">
      <div className="border-b border-slate-200 bg-white-lilac py-4">
        <div className="max-w-7xl mx-auto px-6">
          <div className="flex items-center justify-between">
            <h1 className="text-2xl font-bold text-slate-900">
              {timeOfDayGreeting()}, {username}
            </h1>
            <Button
              variant="gold"
              size="sm"
              onClick={() => navigator.clipboard.readText
                ? navigator.clipboard.readText()
                : alert("Clipboard not available")}
            >
              Copy Stats
            </Button>
          </div>
        </div>
      </div>

      <div className="max-w-7xl mx-auto p-6 lg:p-8">
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
          {/* Stats cards */}
          {stats.total_leads > 0 ? (
            <StatCard
              label="Total Leads"
              value={stats.total_leads}
              sub={stats.new_leads > 0 ? `New: ${stats.new_leads}` : ""}
              icon={<Icon name="inbox" className="text-green-500" />}
              variant="green"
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
              variant="green"
            />
          ) : (
            <StatCard
              label="Total Clients"
              value={0}
              sub="No clients yet"
              icon={<Icon name="users" className="text-slate-400" />}
            />
          )}

          {stats.total_contracts > 0 ? (
            <StatCard
              label="Contracts"
              value={stats.total_contracts}
              icon={<Icon name="contracts" className="text-green-500" />}
              variant="green"
            />
          ) : (
            <StatCard
              label="Contracts"
              value={0}
              icon={<Icon name="contracts" className="text-slate-400" />}
            />
          )}

          {/* Applications due */}
          {stats.due_applications > 0 ? (
            <StatCard
              label="Due Applications"
              value={stats.due_applications}
              sub="Need follow-up"
              icon={<Icon name="send" className="text-green-500" />}
              variant="sunglow"
            />
          ) : (
            <StatCard
              label="Due Applications"
              value={0}
              sub="All caught up"
              icon={<Icon name="send" className="text-slate-400" />}
            />
          )}

          {/* Profile card */}
          <StatCard
            label="Profile"
            value={user?.name ? user.name : "—"}
            sub={user?.rate ? `Rate: ${user.rate}/hr` : ""}
            icon={<Icon name="user" className="text-green-500" />}
            variant="pro"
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
                onClick={() => navigator.clipboard.writeText("View applications")}
              >
                View all
              </Button>
            </div>
          ) : (
            <p className="text-sm text-slate-500">No activity yet — start by adding leads!</p>
          )}
        </div>
      </div>
    </div>
  );
}