import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import type { Lead, MatchExplanation, SkillGapReport } from "../types";
import { Badge, displayLabel, statusTone } from "../components/Badge";
import Button from "../components/Button";
import Spinner from "../components/Spinner";
import EmptyState from "../components/EmptyState";
import ScorePill from "../components/ScorePill";
import Modal from "../components/Modal";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";
import { useNavigate } from "react-router-dom";
import type { OpportunityFreshness } from "../types";

interface DiscoveryFilters {
  source: string;
  location_scope: string;
  location: string;
  employment_type: string;
  verification_status: string;
  min_score: string;
}

const INITIAL_FILTERS: DiscoveryFilters = {
  source: "",
  location_scope: "",
  location: "",
  employment_type: "",
  verification_status: "",
  min_score: "",
};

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
  const [freshness, setFreshness] = useState<OpportunityFreshness[]>([]);
  const [duplicates, setDuplicates] = useState<Array<{
    id: number;
    lead_id: number;
    duplicate_lead_id: number;
    similarity: number;
    review_status: string;
    created_at: string;
    lead_title: string;
    duplicate_title: string;
  }>>([]);
  const [loading, setLoading] = useState(true);
  const [keywordsText, setKeywordsText] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [filters, setFilters] = useState(INITIAL_FILTERS);
  const [detailsLead, setDetailsLead] = useState<Lead | null>(null);
  const [recommendationDetails, setRecommendationDetails] = useState<{
    match: MatchExplanation;
    skillGap: SkillGapReport;
  } | null>(null);
  const [loadingDetails, setLoadingDetails] = useState(false);
  const [scraping, setScraping] = useState(false);
  const [detectingDuplicates, setDetectingDuplicates] = useState(false);
  const { notify } = useToast();

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(keywordsText), 300);
    return () => window.clearTimeout(timer);
  }, [keywordsText]);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [l, currentFreshness, duplicatePairs] = await Promise.all([
        api.listLeads({
          q: debouncedQuery || undefined,
          source: filters.source || undefined,
          location_scope: filters.location_scope || undefined,
          location: filters.location || undefined,
          employment_type: filters.employment_type || undefined,
          verification_status: filters.verification_status || undefined,
          min_score: filters.min_score === "" ? undefined : Number(filters.min_score),
        }),
        api.listOpportunityFreshness(),
        api.listDuplicates(),
      ]);
      setLeds(l);
      setFreshness(currentFreshness);
      setDuplicates(duplicatePairs);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load leads", "error");
    } finally {
      setLoading(false);
    }
  }, [notify, debouncedQuery, filters]);

  useEffect(() => {
    void load();
  }, [load]);

  if (loading) {
    return (
      <div className="min-h-screen flex items-center justify-center py-24">
        <Spinner className="h-8 w-8" />
        <p className="mt-4 text-slate-500">Loading discoveries…</p>
      </div>
    );
  }

  const runScrape = async () => {
    setScraping(true);
    try {
      const result = await api.scrape();
      if (result.errors.length > 0) {
        notify(
          `Discovery added ${result.inserted} opportunities; ${result.errors[0]}`,
          "error",
        );
      } else {
        notify(`Discovery scrape completed — ${result.inserted} new lead${result.inserted === 1 ? "" : "s"}`);
      }
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Scrape failed", "error");
    } finally {
      setScraping(false);
    }
  };

  const detectDuplicates = async () => {
    setDetectingDuplicates(true);
    try {
      const result = await api.detectDuplicates();
      await load();
      notify(`${result.stored} duplicate candidate${result.stored === 1 ? "" : "s"} reviewed`);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Duplicate detection failed", "error");
    } finally {
      setDetectingDuplicates(false);
    }
  };

  const reviewDuplicate = async (id: number, status: "confirmed_duplicate" | "dismissed") => {
    try {
      await api.resolveDuplicate(id, status);
      notify(status === "dismissed" ? "Duplicate suggestion dismissed" : "Duplicate confirmed");
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Could not save duplicate review", "error");
    }
  };

  const updateFreshness = async (leadId: number, status: "active" | "expired") => {
    try {
      await api.updateOpportunityFreshness(leadId, status);
      notify(`Opportunity marked ${status}`);
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Could not update listing status", "error");
    }
  };

  const showRecommendationDetails = async (lead: Lead) => {
    setDetailsLead(lead);
    setRecommendationDetails(null);
    setLoadingDetails(true);
    try {
      const [match, skillGap] = await Promise.all([
        api.leadMatch(lead.id),
        api.leadSkillGap(lead.id),
      ]);
      setRecommendationDetails({ match, skillGap });
    } catch (e) {
      setDetailsLead(null);
      notify(e instanceof Error ? e.message : "Could not load recommendation details", "error");
    } finally {
      setLoadingDetails(false);
    }
  };

  const freshnessByLead = new Map(freshness.map((item) => [item.lead_id, item]));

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
              onClick={() => navigate("/applications?due=1")}
            >
              Follow-ups due
            </Button>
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

            <div className="mt-3 flex flex-wrap gap-2">
              {Object.keys(SOURCE_LABEL).map((src) => (
                <Button
                  key={src}
                  variant={filters.source === src ? "primary" : "secondary"}
                  size="sm"
                  className="flex items-center gap-1.5 text-xs"
                  aria-pressed={filters.source === src}
                  onClick={() =>
                    setFilters((current) => ({
                      ...current,
                      source: current.source === src ? "" : src,
                    }))
                  }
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
            <Button variant="secondary" size="sm" onClick={() => navigate("/leads")}>
              Import URL
            </Button>
          </div>
        </div>
        <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-5">
          <label className="text-sm font-medium text-slate-700">
            Location scope
            <select
              value={filters.location_scope}
              onChange={(event) =>
                setFilters((current) => ({ ...current, location_scope: event.target.value }))
              }
              className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm"
            >
              <option value="">All locations</option>
              <option value="nepal">Nepal</option>
              <option value="remote">Remote</option>
              <option value="international">International</option>
            </select>
          </label>
          <label className="text-sm font-medium text-slate-700">
            Location
            <input
              value={filters.location}
              onChange={(event) =>
                setFilters((current) => ({ ...current, location: event.target.value }))
              }
              placeholder="City or region"
              className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm"
            />
          </label>
          <label className="text-sm font-medium text-slate-700">
            Employment type
            <select
              value={filters.employment_type}
              onChange={(event) =>
                setFilters((current) => ({ ...current, employment_type: event.target.value }))
              }
              className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm"
            >
              <option value="">All types</option>
              <option value="full_time">Full-time</option>
              <option value="part_time">Part-time</option>
              <option value="internship">Internship</option>
              <option value="freelance">Freelance</option>
              <option value="entry_level">Entry-level</option>
            </select>
          </label>
          <label className="text-sm font-medium text-slate-700">
            Verification
            <select
              value={filters.verification_status}
              onChange={(event) =>
                setFilters((current) => ({ ...current, verification_status: event.target.value }))
              }
              className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm"
            >
              <option value="">Any status</option>
              <option value="unverified">Unverified</option>
              <option value="source_verified">Source verified</option>
              <option value="needs_review">Needs review</option>
              <option value="active">Active</option>
              <option value="expired">Expired</option>
            </select>
          </label>
          <label className="text-sm font-medium text-slate-700">
            Minimum fit score
            <input
              type="number"
              min={0}
              max={100}
              value={filters.min_score}
              onChange={(event) =>
                setFilters((current) => ({ ...current, min_score: event.target.value }))
              }
              placeholder="0–100"
              className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm"
            />
          </label>
        </div>
      </div>

      <section className="rounded-xl border border-slate-200 bg-white p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="font-semibold text-slate-900">Duplicate review</h2>
            <p className="text-sm text-slate-500">Suggestions never delete or merge opportunities automatically.</p>
          </div>
          <Button variant="secondary" size="sm" loading={detectingDuplicates} onClick={() => void detectDuplicates()}>
            Find duplicates
          </Button>
        </div>
        {duplicates.filter((item) => item.review_status === "needs_review").length > 0 ? (
          <div className="mt-3 space-y-2">
            {duplicates
              .filter((item) => item.review_status === "needs_review")
              .map((item) => (
                <div key={item.id} className="flex flex-wrap items-center justify-between gap-2 border-t border-slate-100 pt-2 text-sm">
                  <span className="text-slate-700">
                    {item.lead_title} / {item.duplicate_title} ({Math.round(item.similarity * 100)}% similar)
                  </span>
                  <div className="flex gap-2">
                    <Button size="sm" variant="secondary" onClick={() => void reviewDuplicate(item.id, "dismissed")}>Not duplicate</Button>
                    <Button size="sm" variant="danger" onClick={() => void reviewDuplicate(item.id, "confirmed_duplicate")}>Confirm duplicate</Button>
                  </div>
                </div>
              ))}
          </div>
        ) : (
          <p className="mt-3 text-sm text-slate-500">No duplicate suggestions awaiting review.</p>
        )}
      </section>

      {leds.length === 0 ? (
        <EmptyState
          icon="search"
          title="No leads found"
          hint="Try different keywords or sources."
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
              {leds.map((lead) => {
                const listingFreshness = freshnessByLead.get(lead.id);
                return (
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
                    {listingFreshness && (
                      <div className="mt-1">
                        <Badge tone={statusTone(listingFreshness.availability_status)} className="px-2 py-0.5 text-xs">
                          {displayLabel(listingFreshness.availability_status)}
                        </Badge>
                      </div>
                    )}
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
                        disabled={loadingDetails}
                        onClick={() => void showRecommendationDetails(lead)}
                      >
                        Fit details
                      </Button>
                      {listingFreshness?.availability_status !== "active" && (
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() => void updateFreshness(lead.id, "active")}
                          title="Use after confirming the listing is still available at its source"
                        >
                          Mark active
                        </Button>
                      )}
                      {listingFreshness?.availability_status !== "expired" && (
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() => void updateFreshness(lead.id, "expired")}
                        >
                          Mark expired
                        </Button>
                      )}
                      <Button
                        variant="secondary"
                        size="sm"
                        icon={<Icon name="edit" className="h-3.5 w-3.5" />}
                        onClick={() => navigate("/leads", { state: { editLeadId: lead.id } })}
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
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      <Modal
        open={Boolean(detailsLead)}
        title={`Recommendation details: ${detailsLead?.title ?? ""}`}
        onClose={() => setDetailsLead(null)}
        footer={
          <Button variant="secondary" onClick={() => setDetailsLead(null)}>
            Close
          </Button>
        }
      >
        {loadingDetails ? (
          <div className="flex items-center gap-2 text-sm text-slate-500">
            <Spinner className="h-4 w-4" />
            Loading match and skill-gap details…
          </div>
        ) : recommendationDetails ? (
          <div className="space-y-4 text-sm">
            <div className="flex items-center justify-between">
              <span className="font-medium text-slate-700">Weighted fit</span>
              <ScorePill score={recommendationDetails.match.score} />
            </div>
            <section>
              <h3 className="font-medium text-slate-800">Why it matched</h3>
              {recommendationDetails.match.reasons.length ? (
                <ul className="mt-1 list-disc space-y-1 pl-5 text-slate-600">
                  {recommendationDetails.match.reasons.map((reason) => <li key={reason}>{reason}</li>)}
                </ul>
              ) : (
                <p className="mt-1 text-slate-500">No matching factors were identified.</p>
              )}
            </section>
            <section>
              <h3 className="font-medium text-slate-800">
                Skill readiness: {recommendationDetails.skillGap.readiness_percent}%
              </h3>
              <p className="mt-1 text-slate-600">
                Matched: {recommendationDetails.match.matched_skills.join(", ") || "None"}
              </p>
              <p className="text-slate-600">
                Partial: {recommendationDetails.match.partial_skills.join(", ") || "None"}
              </p>
              <p className="text-slate-600">
                Missing: {recommendationDetails.match.missing_skills.join(", ") || "None"}
              </p>
            </section>
            {recommendationDetails.skillGap.roadmap.length > 0 && (
              <section>
                <h3 className="font-medium text-slate-800">Suggested skill steps</h3>
                <ul className="mt-1 space-y-2 text-slate-600">
                  {recommendationDetails.skillGap.roadmap.map((step) => (
                    <li key={step.skill}>
                      <span className="font-medium">{step.skill} ({step.priority})</span>
                      <p>{step.generated_plan}</p>
                    </li>
                  ))}
                </ul>
              </section>
            )}
          </div>
        ) : null}
      </Modal>
    </div>
  );
}