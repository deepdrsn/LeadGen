import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { LEAD_STATUSES, SOURCES, type Lead, type NewLead, type OutreachDraft } from "../types";
import { joinTags, timeAgo } from "../lib/format";
import { Badge, displayLabel, statusTone } from "../components/Badge";
import ScorePill from "../components/ScorePill";
import Button from "../components/Button";
import Spinner from "../components/Spinner";
import EmptyState from "../components/EmptyState";
import Modal from "../components/Modal";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";

interface Filters {
  q: string;
  status: string;
  source: string;
}

const initialFilters: Filters = { q: "", status: "", source: "" };

const emptyLead: NewLead = {
  source: "manual",
  title: "",
  description: "",
  url: "",
  budget: null,
  budget_min: null,
  budget_max: null,
  currency: null,
  location: null,
  technologies: null,
  client_name: null,
  posted_date: null,
};

export default function Leads() {
  const [leads, setLeads] = useState<Lead[]>([]);
  const [filters, setFilters] = useState<Filters>(initialFilters);
  const [loading, setLoading] = useState(true);
  const [editing, setEditing] = useState<Lead | null>(null);
  const [deleteId, setDeleteId] = useState<number | null>(null);
  const { notify } = useToast();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const l = await api.listLeads(filters.q, filters.status, filters.source);
      setLeads(l);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load leads", "error");
    } finally {
      setLoading(false);
    }
  }, [notify, filters]);

  useEffect(() => {
    void load();
  }, [load]);

  const changeStatus = async (lead: Lead, status: string) => {
    try {
      await api.updateLeadStatus(lead.id, status);
      notify(`Lead status updated to ${status}`);
      void load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Update failed", "error");
    }
  };

  const rescore = async (lead: Lead) => {
    try {
      await api.rescoreLead(lead.id);
      notify("Lead rescored");
      void load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Rescore failed", "error");
    }
  };

  const importUrl = async (url: string) => {
    try {
      await api.importLeadUrl(url);
      notify("Lead imported");
      void load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Import failed", "error");
    }
  };

  const deleteLead = async (id: number) => {
    try {
      await api.deleteLead(id);
      notify("Lead deleted");
      void load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Delete failed", "error");
    }
  };

  const emptyState = (
    <div>
      <Icon name="inbox" className="h-12 w-12 text-slate-400 mb-4" />
      <h3 className="text-xl font-bold text-slate-900">No leads yet</h3>
      <p className="text-sm text-slate-500">
        Start by running a scrape on the Discover page, or import a job URL.
      </p>
    </div>
  );

  return (
    <div className="bg-white-lilac min-h-screen p-6 lg:p-8">
      <div className="border-b border-slate-200 bg-white-lilac pb-4">
        <div className="max-w-7xl mx-auto px-6">
          <div className="flex items-center justify-between">
            <h1 className="text-2xl font-bold text-slate-900">Leads</h1>
            <Button
              variant="sunglow"
              size="sm"
              onClick={() => navigator.clipboard.writeText("Add lead URL")}
            >
              Add URL
            </Button>
          </div>
        </div>
      </div>

      <div className="mt-6 rounded-xl bg-white border border-slate-200 p-6">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-6">
          {/* Filters */}
          <div className="sm:col-span-2">
            <div className="space-y-3">
              <label className="block text-sm font-medium text-slate-700 mb-1">
                Search
              </label>
              <input
                type="text"
                value={filters.q}
                onChange={(e) => setFilters({ ...filters, q: e.target.value })}
                placeholder="Search leads…"
                className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                aria-label="Search leads"
              />

              <label className="block text-sm font-medium text-slate-700 mb-1">
                Status
              </label>
              <select
                value={filters.status || "all"}
                onChange={(e) => setFilters({ ...filters, status: e.target.value || "" })}
                className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                aria-label="Filter by status"
              >
                <option value="">All statuses</option>
                {LEAD_STATUSES.map((s) => (
                  <option key={s} value={s}>
                    {s}
                  </option>
                ))}
              </select>

              <label className="block text-sm font-medium text-slate-700 mb-1">
                Source
              </label>
              <select
                value={filters.source || "all"}
                onChange={(e) => setFilters({ ...filters, source: e.target.value || "" })}
                className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                aria-label="Filter by source"
              >
                <option value="">All sources</option>
                {SOURCES.map((s) => (
                  <option key={s} value={s}>
                    {s}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* Action buttons */}
          <div className="sm:col-span-4 flex gap-2">
            <Button variant="green" size="sm" onClick={() => notify("New lead flow coming soon")}>
              New Lead
            </Button>
          </div>
        </div>
      </div>

      {loading ? (
        <div className="min-h-screen items-center justify-center py-24">
          <Spinner className="h-8 w-8" />
          <p className="mt-4 text-slate-500">Loading leads…</p>
        </div>
      ) : leads.length === 0 ? (
        <EmptyState
          icon="inbox"
          title="No leads yet"
          hint="Start by running a scrape on the Discover page, or import a job URL"
        />
      ) : (
        <div className="mt-6 overflow-x-auto">
          <table className="min-w-full">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50 text-xs uppercase tracking-wide text-slate-500">
                <th className="px-4 py-3 font-medium">Title</th>
                <th className="px-3 py-3 font-medium">Source</th>
                <th className="px-3 py-3 font-medium">Score</th>
                <th className="px-3 py-3 font-medium">Status</th>
                <th className="px-3 py-3 font-medium">Location</th>
                <th className="px-4 py-3 text-right font-medium">Actions</th>
              </tr>
            </thead>
            <tbody>
              {leads.map((lead) => (
                <tr
                  key={lead.id}
                  className="border-b border-slate-100 hover:bg-sunge low transition-colors"
                >
                  <td className="px-4 py-3">
                    <div className="flex items-center gap-3">
                      <Icon name="briefcase" className="h-4 w-4 text-slate-400" />
                      <span className="font-medium text-slate-900">{lead.title}</span>
                    </div>
                    <p className="mt-1 text-xs text-slate-500">{lead.client_name || "—"}</p>
                  </td>
                  <td className="px-3 py-3">
                    <Badge tone={statusTone(lead.source)}>{displayLabel(lead.source)}</Badge>
                  </td>
                  <td className="px-3 py-3">
                    <ScorePill score={lead.score} />
                  </td>
                  <td className="px-3 py-3">
                    <Badge tone={statusTone(lead.status)} className="px-2 py-0.5 text-xs">
                      {displayLabel(lead.status)}
                    </Badge>
                  </td>
                  <td className="px-3 py-3">
                    <p className="text-sm text-slate-500">{lead.location || "—"}</p>
                    {lead.budget && <p className="text-xs text-slate-400">${lead.budget}</p>}
                  </td>
                  <td className="px-4 py-3">
                    <div className="flex gap-2">
                      <Button
                        variant="secondary"
                        size="sm"
                        icon={<Icon name="edit" className="h-3.5 w-3.5" />}
                        onClick={() => setEditing(lead)}
                      >
                        Edit
                      </Button>
                      <Button
                        variant="danger"
                        size="sm"
                        icon={<Icon name="trash" className="h-3.5 w-3.5" />}
                        onClick={() => {
                          setDeleteId(lead.id);
                        }}
                      >
                        Delete
                      </Button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {editing && (
        <Modal
          open
          title="Edit lead"
          onClose={() => setEditing(null)}
        >
          <div className="space-y-4">
            <div>
              <label className="block text-sm font-medium text-slate-700">Title</label>
              <input
                value={editing.title}
                onChange={(e) => {
                  // Handle edit
                }}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                placeholder="Lead title"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-700">Description</label>
              <textarea
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                rows={3}
                placeholder="Description"
              ></textarea>
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-700">URL</label>
              <input
                value={editing.url}
                onChange={(e) => {}}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                placeholder="https://..."
              />
            </div>
          </div>
          <footer>
            <Button variant="secondary" onClick={() => setEditing(null)}>Cancel</Button>
            <Button variant="green" onClick={() => setEditing(null)}>Save</Button>
          </footer>
        </Modal>
      )}

      {deleteId && (
        <Modal
          open
          title="Delete lead"
          onClose={() => setDeleteId(null)}
        >
          <p>Delete lead #{deleteId}?</p>
          <footer>
            <Button variant="secondary" onClick={() => setDeleteId(null)}>Cancel</Button>
            <Button variant="danger" onClick={() => {
              deleteLead(deleteId!);
              setDeleteId(null);
            }}>Delete</Button>
          </footer>
        </Modal>
      )}
    </div>
  );
}