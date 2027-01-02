import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { LEAD_STATUSES, SOURCES, type Lead } from "../types";
import { Badge, displayLabel, statusTone } from "../components/Badge";
import ScorePill from "../components/ScorePill";
import Button from "../components/Button";
import Spinner from "../components/Spinner";
import EmptyState from "../components/EmptyState";
import Modal from "../components/Modal";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";
import { useLocation, useNavigate } from "react-router-dom";
import { formatBudget } from "../lib/format";

interface Filters {
  q: string;
  status: string;
  source: string;
}

const initialFilters: Filters = { q: "", status: "", source: "" };

export default function Leads() {
  const location = useLocation();
  const navigate = useNavigate();
  const [leads, setLeads] = useState<Lead[]>([]);
  const [filters, setFilters] = useState<Filters>(initialFilters);
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [importOpen, setImportOpen] = useState(false);
  const [importUrl, setImportUrl] = useState("");
  const [importing, setImporting] = useState(false);
  const [loading, setLoading] = useState(true);
  const [editing, setEditing] = useState<Lead | null>(null);
  const [savingEdit, setSavingEdit] = useState(false);
  const [convertingLeadId, setConvertingLeadId] = useState<number | null>(null);
  const [deleteId, setDeleteId] = useState<number | null>(null);
  const { notify } = useToast();

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(filters.q), 300);
    return () => window.clearTimeout(timer);
  }, [filters.q]);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const l = await api.listLeads({
        q: debouncedQuery || undefined,
        status: filters.status || undefined,
        source: filters.source || undefined,
      });
      setLeads(l);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load leads", "error");
    } finally {
      setLoading(false);
    }
  }, [notify, debouncedQuery, filters.status, filters.source]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    const editLeadId = (location.state as { editLeadId?: number } | null)?.editLeadId;
    if (!editLeadId || loading) return;
    const lead = leads.find((item) => item.id === editLeadId);
    if (lead) setEditing(lead);
    navigate(location.pathname, { replace: true, state: null });
  }, [leads, loading, location.pathname, location.state, navigate]);

  useEffect(() => {
    const openImport = (location.state as { openImport?: boolean } | null)?.openImport;
    if (!openImport) return;
    setImportOpen(true);
    navigate(location.pathname, { replace: true, state: null });
  }, [location.pathname, location.state, navigate]);

  const deleteLead = async (id: number) => {
    try {
      await api.deleteLead(id);
      notify("Lead deleted");
      void load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Delete failed", "error");
    }
  };

  const convertLead = async (id: number) => {
    setConvertingLeadId(id);
    try {
      const result = await api.convertLead(id);
      notify(result.message || "Converted to client");
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to convert lead to client", "error");
    } finally {
      setConvertingLeadId(null);
    }
  };

  const saveLead = async () => {
    if (!editing) return;
    setSavingEdit(true);
    try {
      await api.updateLead(editing.id, {
        title: editing.title,
        description: editing.description,
        url: editing.url,
        budget: editing.budget,
        location: editing.location,
        technologies: editing.technologies,
        client_name: editing.client_name,
        posted_date: editing.posted_date,
      });
      notify("Opportunity updated");
      setEditing(null);
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to update opportunity", "error");
    } finally {
      setSavingEdit(false);
    }
  };

  const importLead = async () => {
    if (!importUrl.trim()) {
      notify("Enter an opportunity URL", "error");
      return;
    }
    setImporting(true);
    try {
      const result = await api.importLeadUrl(importUrl.trim());
      notify(result.message || "Opportunity imported");
      setImportOpen(false);
      setImportUrl("");
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Import failed", "error");
    } finally {
      setImporting(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="discover-heading leads-top-heading">
        <div>
          <h1>Leads</h1>
          <p>Review, score, and manage discovered opportunities</p>
        </div>
        <Button
          variant="orange"
          size="sm"
          icon={<Icon name="plus" className="h-4 w-4" />}
          onClick={() => setImportOpen(true)}
        >
          Import URL
        </Button>
      </div>

      <section className="discover-toolbar leads-filter-toolbar" aria-label="Lead filters">
        <label className="discover-search-wrap">
          <Icon name="search" />
          <input
            className="discover-search"
            type="search"
            value={filters.q}
            onChange={(event) => setFilters({ ...filters, q: event.target.value })}
            placeholder="Search leads..."
            aria-label="Search leads"
          />
        </label>
        <select
          value={filters.status}
          onChange={(event) => setFilters({ ...filters, status: event.target.value })}
          className="discover-select"
          aria-label="Filter by status"
        >
          <option value="">All statuses</option>
          {LEAD_STATUSES.map((status) => (
            <option key={status} value={status}>{status}</option>
          ))}
        </select>
        <select
          value={filters.source}
          onChange={(event) => setFilters({ ...filters, source: event.target.value })}
          className="discover-select"
          aria-label="Filter by source"
        >
          <option value="">All sources</option>
          {SOURCES.map((source) => (
            <option key={source} value={source}>{source}</option>
          ))}
        </select>
        <button
          type="button"
          className="discover-toolbar-button"
          onClick={() => setImportOpen(true)}
        >
          <Icon name="plus" /> Import Lead
        </button>
      </section>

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
                  className="border-b border-slate-100 transition-colors hover:bg-slate-50"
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
                    {formatBudget(lead.budget, lead.currency) && (
                      <p className="text-xs text-slate-400">
                        {formatBudget(lead.budget, lead.currency)}
                      </p>
                    )}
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
                        variant="secondary"
                        size="sm"
                        loading={convertingLeadId === lead.id}
                        onClick={() => void convertLead(lead.id)}
                      >
                        Convert to client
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
          footer={
            <>
              <Button variant="secondary" onClick={() => setEditing(null)}>Cancel</Button>
              <Button loading={savingEdit} onClick={() => void saveLead()}>Save</Button>
            </>
          }
        >
          <div className="space-y-4">
            <div>
              <label className="block text-sm font-medium text-slate-700" htmlFor="edit-lead-title">Title</label>
              <input
                id="edit-lead-title"
                value={editing.title}
                onChange={(event) => setEditing({ ...editing, title: event.target.value })}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                placeholder="Lead title"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-700" htmlFor="edit-lead-description">Description</label>
              <textarea
                id="edit-lead-description"
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                rows={3}
                value={editing.description}
                onChange={(event) => setEditing({ ...editing, description: event.target.value })}
                placeholder="Description"
              ></textarea>
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-700" htmlFor="edit-lead-url">URL</label>
              <input
                id="edit-lead-url"
                value={editing.url}
                onChange={(event) => setEditing({ ...editing, url: event.target.value })}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
                placeholder="https://..."
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <label className="text-sm font-medium text-slate-700" htmlFor="edit-lead-location">
                Location
                <input
                  id="edit-lead-location"
                  value={editing.location ?? ""}
                  onChange={(event) => setEditing({ ...editing, location: event.target.value || null })}
                  className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                />
              </label>
              <label className="text-sm font-medium text-slate-700" htmlFor="edit-lead-budget">
                Budget
                <input
                  id="edit-lead-budget"
                  value={editing.budget ?? ""}
                  onChange={(event) => setEditing({ ...editing, budget: event.target.value || null })}
                  className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                />
              </label>
              <label className="text-sm font-medium text-slate-700" htmlFor="edit-lead-client">
                Company or client
                <input
                  id="edit-lead-client"
                  value={editing.client_name ?? ""}
                  onChange={(event) => setEditing({ ...editing, client_name: event.target.value || null })}
                  className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                />
              </label>
              <label className="text-sm font-medium text-slate-700" htmlFor="edit-lead-skills">
                Skills (comma-separated)
                <input
                  id="edit-lead-skills"
                  value={editing.technologies ?? ""}
                  onChange={(event) => setEditing({ ...editing, technologies: event.target.value || null })}
                  className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                />
              </label>
            </div>
          </div>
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

      <Modal
        open={importOpen}
        title="Import opportunity"
        onClose={() => setImportOpen(false)}
        footer={
          <>
            <Button variant="secondary" onClick={() => setImportOpen(false)}>Cancel</Button>
            <Button loading={importing} onClick={() => void importLead()}>Import</Button>
          </>
        }
      >
        <label className="block text-sm font-medium text-slate-700" htmlFor="lead-url">
          Opportunity URL
        </label>
        <input
          id="lead-url"
          type="url"
          value={importUrl}
          onChange={(e) => setImportUrl(e.target.value)}
          placeholder="https://..."
          className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
        />
      </Modal>
    </div>
  );
}