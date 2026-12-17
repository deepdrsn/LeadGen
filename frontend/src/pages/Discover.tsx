import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import type { Lead } from "../types";
import { Badge, displayLabel, statusTone } from "../components/Badge";
import Button from "../components/Button";
import Spinner from "../components/Spinner";
import EmptyState from "../components/EmptyState";
import ScorePill from "../components/ScorePill";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";
import { useNavigate } from "react-router-dom";

type Tab = "discover" | "due";

const SOURCE_LABEL: Record<string, string> = {
  indeed: "Indeed",
  linkedin: "LinkedIn",
  upwork: "Upwork",
  fiverr: "Fiverr",
  freelancer: "Freelancer",
  remotive: "Remotive",
  weworkremotely: "WeWorkRemotely",
  remoteok: "RemoteOK",
  facebook: "Facebook",
  manual: "Manual",
};

function sourceLabel(source: string): string {
  return SOURCE_LABEL[source] ?? source;
}

export default function Discover() {
  const navigate = useNavigate();
  const [leds, setLeds] = useState<Lead[]>([]);
  const [tab, setTab] = useState<Tab>("discover");
  const [loading, setLoading] = useState(true);
  const [keywordsText, setKeywordsText] = useState("");
  const [scraping, setScraping] = useState(false);
  const { notify } = useToast();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const l = await api.listLeads();
      setLeds(l);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load leads", "error");
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  const applyFilter = (lead: Lead) => {
    if (tab === "due") {
      // Show leads that haven't been applied yet
      return lead.status !== "applied" && lead.status !== "replied" && lead.status !== "interviewed" && lead.status !== "offered" && lead.status !== "hired";
    }
    return true;
  };

  if (loading) {
    return (
      <div className="min-h-screen flex items-center justify-center py-24">
        <Spinner className="h-8 w-8" />
        <p className="mt-4 text-slate-500">Loading discoveries…</p>
      </div>
    );
  }

  const applicableLeads = leds.filter(applyFilter);

  const runScrape = async () => {
    setScraping(true);
    try {
      const result = await api.scrape();
      notify(`Discovery scrape completed — ${result.inserted} new lead${result.inserted === 1 ? "" : "s"}`);
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Scrape failed", "error");
    } finally {
      setScraping(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="page-header">
        <div>
          <h1 className="page-title">Discover</h1>
          <p className="page-description">Find and review opportunities across enabled sources</p>
        </div>
        <div className="flex gap-2">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setTab("due" as Tab)}
            >
              Due {tab === "due" ? "(Follow-ups)" : ""}
            </Button>
            {tab !== "discover" && (
              <Button
                variant="green"
                size="sm"
                onClick={() => setTab("discover" as Tab)}
              >
                All Leads
              </Button>
            )}
        </div>
      </div>

      <div className="mt-6 rounded-xl bg-white border border-slate-200 p-6">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {/* Filters and actions */}
          <div>
            <label className="block text-sm font-medium text-slate-700 mb-1">
              Keywords
            </label>
            <input
              type="text"
              value={keywordsText}
              onChange={(e) => setKeywordsText(e.target.value)}
              placeholder="e.g. react, typescript, remote"
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
              aria-label="Search keywords"
            />

            <div className="mt-3 flex gap-2">
              {Object.keys(SOURCE_LABEL).map((src) => (
                <Button
                  key={src}
                  variant="secondary"
                  size="sm"
                  className="flex items-center gap-1.5 text-xs"
                >
                  {src}
                </Button>
              ))}
            </div>
          </div>

          <div className="flex gap-2">
            <Button variant="primary" size="sm" loading={scraping} onClick={() => void runScrape()}>
              Run scrape
            </Button>
            <Button variant="secondary" size="sm" onClick={() => window.location.assign("/leads")}>
              Import URL
            </Button>
          </div>
        </div>
      </div>

      {applicableLeads.length === 0 ? (
        <EmptyState
          icon="search"
          title={tab === "due" ? "No due leads" : "No leads found"}
          hint={tab === "due"
            ? "All your leads have been applied or are in progress. Check your Applications page."
            : "Try different keywords or sources."}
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
              {applicableLeads.map((lead) => (
                <tr
                  key={lead.id}
                  className="border-b border-slate-100 hover:bg-slate-50 transition-colors"
                >
                  <td className="px-4 py-3">
                    <div className="flex items-center gap-3">
                      <Icon name="briefcase" className="h-4 w-4 text-slate-400" />
                      <span className="font-medium text-slate-900">{lead.title}</span>
                    </div>
                    <p className="mt-1 text-xs text-slate-500">{lead.client_name || "—"}</p>
                  </td>
                  <td className="px-3 py-3">
                    <Badge tone={statusTone(lead.source)} className="px-2 py-0.5 text-xs">
                      {sourceLabel(lead.source)}
                    </Badge>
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
                        onClick={() => navigate("/leads")}
                      >
                        Edit
                      </Button>
                      <Button
                        variant="green"
                        size="sm"
                        icon={<Icon name="send" className="h-3.5 w-3.5" />}
                        onClick={async () => {
                          try {
                            await api.addApplication({ lead_id: lead.id });
                            notify("Application tracking started");
                            await load();
                          } catch (e) {
                            notify(e instanceof Error ? e.message : "Failed to track application", "error");
                          }
                        }}
                      >
                        Track
                      </Button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {/* Tab panels */}
      <div className="mt-6">
        {tab === "due" && (
          <div className="rounded-xl bg-white border border-slate-200 p-6">
            <h2 className="mb-4 font-semibold text-slate-900">Due for Follow-up</h2>
            {leds.length === 0 ? (
              <p className="text-sm text-slate-500">No leads to show.</p>
            ) : (
              <p className="text-sm text-slate-500">
                {leds.length} leads need attention. Move them through the pipeline on the Applications page.
              </p>
            )}
          </div>
        )}
      </div>
    </div>
  );
}