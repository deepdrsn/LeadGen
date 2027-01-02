import { useCallback, useEffect, useMemo, useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { api } from "../api";
import type {
  ApplyKit,
  Lead,
  MatchExplanation,
  OpportunityFreshness,
  OpportunityMetadata,
  OutreachDraft,
  SkillGapReport,
  Stats,
} from "../types";
import Button from "../components/Button";
import Spinner from "../components/Spinner";
import ScorePill from "../components/ScorePill";
import Modal from "../components/Modal";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";
import { formatBudget } from "../lib/format";

interface DiscoveryFilters {
  source: string;
  location_scope: string;
  location: string;
  employment_type: string;
  verification_status: string;
  min_score: string;
}

interface DuplicateSuggestion {
  id: number;
  lead_id: number;
  duplicate_lead_id: number;
  similarity: number;
  review_status: string;
  created_at: string;
  lead_title: string;
  duplicate_title: string;
}

const INITIAL_FILTERS: DiscoveryFilters = {
  source: "",
  location_scope: "",
  location: "",
  employment_type: "",
  verification_status: "",
  min_score: "",
};

const PAGE_SIZE = 4;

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

function readableLabel(value: string): string {
  return value.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export default function Discover() {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const [leads, setLeads] = useState<Lead[]>([]);
  const [freshness, setFreshness] = useState<OpportunityFreshness[]>([]);
  const [duplicates, setDuplicates] = useState<DuplicateSuggestion[]>([]);
  const [stats, setStats] = useState<Stats | null>(null);
  const [loading, setLoading] = useState(true);
  const [keywordsText, setKeywordsText] = useState(searchParams.get("q") ?? "");
  const [debouncedQuery, setDebouncedQuery] = useState(searchParams.get("q") ?? "");
  const [filters, setFilters] = useState(INITIAL_FILTERS);
  const [detailsLead, setDetailsLead] = useState<Lead | null>(null);
  const [recommendationDetails, setRecommendationDetails] = useState<{
    match: MatchExplanation;
    skillGap: SkillGapReport;
  } | null>(null);
  const [loadingDetails, setLoadingDetails] = useState(false);
  const [assistanceLead, setAssistanceLead] = useState<Lead | null>(null);
  const [applicationKit, setApplicationKit] = useState<ApplyKit | null>(null);
  const [outreachDrafts, setOutreachDrafts] = useState<OutreachDraft[]>([]);
  const [selectedDraftIndex, setSelectedDraftIndex] = useState(0);
  const [draftEdits, setDraftEdits] = useState<Record<number, OutreachDraft>>({});
  const [loadingKit, setLoadingKit] = useState(false);
  const [metadataLead, setMetadataLead] = useState<Lead | null>(null);
  const [opportunityMetadata, setOpportunityMetadata] = useState<OpportunityMetadata | null>(null);
  const [loadingMetadata, setLoadingMetadata] = useState(false);
  const [savingMetadata, setSavingMetadata] = useState(false);
  const [scraping, setScraping] = useState(false);
  const [detectingDuplicates, setDetectingDuplicates] = useState(false);
  const [page, setPage] = useState(1);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(() => new Set());
  const { notify } = useToast();

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(keywordsText), 300);
    return () => window.clearTimeout(timer);
  }, [keywordsText]);

  useEffect(() => {
    const query = searchParams.get("q") ?? "";
    if (query !== keywordsText) {
      setKeywordsText(query);
      setDebouncedQuery(query);
    }
  }, [searchParams, keywordsText]);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const statsRequest = api.stats().catch((error: unknown) => {
        notify(error instanceof Error ? error.message : "Could not load opportunity totals", "error");
        return null;
      });
      const [currentLeads, currentFreshness, duplicatePairs, currentStats] = await Promise.all([
        api.listLeads({
          q: debouncedQuery || undefined,
          source: filters.source || undefined,
          location_scope: filters.location_scope || undefined,
          location: filters.location || undefined,
          employment_type: filters.employment_type || undefined,
          verification_status: filters.verification_status || undefined,
          min_score: filters.min_score === "" ? undefined : Number(filters.min_score),
          limit: 1000,
        }),
        api.listOpportunityFreshness(),
        api.listDuplicates(),
        statsRequest,
      ]);
      setLeads(currentLeads);
      setFreshness(currentFreshness);
      setDuplicates(duplicatePairs);
      if (currentStats) setStats(currentStats);
      setSelectedIds(new Set());
    } catch (error) {
      notify(error instanceof Error ? error.message : "Failed to load opportunities", "error");
    } finally {
      setLoading(false);
    }
  }, [notify, debouncedQuery, filters]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    setPage(1);
  }, [debouncedQuery, filters]);

  const runScrape = async () => {
    setScraping(true);
    try {
      const result = await api.scrape();
      if (result.errors.length > 0) {
        notify(`Discovery added ${result.inserted} opportunities; ${result.errors[0]}`, "error");
      } else {
        notify(`Discovery scrape completed — ${result.inserted} new lead${result.inserted === 1 ? "" : "s"}`);
      }
      await load();
    } catch (error) {
      notify(error instanceof Error ? error.message : "Scrape failed", "error");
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
    } catch (error) {
      notify(error instanceof Error ? error.message : "Duplicate detection failed", "error");
    } finally {
      setDetectingDuplicates(false);
    }
  };

  const reviewDuplicate = async (id: number, status: "confirmed_duplicate" | "dismissed") => {
    try {
      await api.resolveDuplicate(id, status);
      notify(status === "dismissed" ? "Duplicate suggestion dismissed" : "Duplicate confirmed");
      await load();
    } catch (error) {
      notify(error instanceof Error ? error.message : "Could not save duplicate review", "error");
    }
  };

  const updateFreshness = async (leadId: number, status: "active" | "expired") => {
    try {
      await api.updateOpportunityFreshness(leadId, status);
      notify(`Opportunity marked ${status}`);
      await load();
    } catch (error) {
      notify(error instanceof Error ? error.message : "Could not update listing status", "error");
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
    } catch (error) {
      setDetailsLead(null);
      notify(error instanceof Error ? error.message : "Could not load recommendation details", "error");
    } finally {
      setLoadingDetails(false);
    }
  };

  const showApplicationAssistance = async (lead: Lead) => {
    setAssistanceLead(lead);
    setApplicationKit(null);
    setOutreachDrafts([]);
    setDraftEdits({});
    setSelectedDraftIndex(0);
    setLoadingKit(true);
    try {
      const [kit, drafts] = await Promise.all([
        api.applyKit(lead.id),
        api.leadOutreach(lead.id),
      ]);
      setApplicationKit(kit);
      setOutreachDrafts(drafts);
    } catch (error) {
      setAssistanceLead(null);
      notify(error instanceof Error ? error.message : "Could not generate application drafts", "error");
    } finally {
      setLoadingKit(false);
    }
  };

  const showMetadataEditor = async (lead: Lead) => {
    setMetadataLead(lead);
    setOpportunityMetadata(null);
    setLoadingMetadata(true);
    try {
      setOpportunityMetadata(await api.getOpportunityMetadata(lead.id));
    } catch (error) {
      setMetadataLead(null);
      notify(error instanceof Error ? error.message : "Could not load opportunity metadata", "error");
    } finally {
      setLoadingMetadata(false);
    }
  };

  const saveOpportunityMetadata = async () => {
    if (!metadataLead || !opportunityMetadata) return;
    setSavingMetadata(true);
    try {
      await api.updateOpportunityMetadata(metadataLead.id, {
        employment_type: opportunityMetadata.employment_type,
        location_scope: opportunityMetadata.location_scope,
        expiry_date: opportunityMetadata.expiry_date,
        verification_status: opportunityMetadata.verification_status,
        original_source_url: opportunityMetadata.original_source_url,
      });
      notify("Opportunity metadata updated");
      setMetadataLead(null);
      await load();
    } catch (error) {
      notify(error instanceof Error ? error.message : "Could not save opportunity metadata", "error");
    } finally {
      setSavingMetadata(false);
    }
  };

  const copyDraft = async () => {
    const draft = draftEdits[selectedDraftIndex] ?? outreachDrafts[selectedDraftIndex];
    if (!draft) return;
    const text = `${draft.subject ? `Subject: ${draft.subject}\n\n` : ""}${draft.body}`;
    try {
      await navigator.clipboard.writeText(text);
      notify("Edited draft copied");
    } catch {
      notify("Clipboard access is unavailable; select and copy the draft text.", "error");
    }
  };

  const freshnessByLead = useMemo(
    () => new Map(freshness.map((item) => [item.lead_id, item])),
    [freshness],
  );
  const pendingDuplicates = duplicates.filter((item) => item.review_status === "needs_review");
  const totalPages = Math.max(1, Math.ceil(leads.length / PAGE_SIZE));
  const visibleLeads = leads.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE);
  const firstResult = leads.length === 0 ? 0 : (page - 1) * PAGE_SIZE + 1;
  const lastResult = Math.min(page * PAGE_SIZE, leads.length);
  const paginationStart = Math.max(1, Math.min(page - 2, totalPages - 4));
  const pageNumbers = Array.from(
    { length: Math.min(totalPages, 5) },
    (_, index) => paginationStart + index,
  );
  const pageAllSelected = visibleLeads.length > 0 && visibleLeads.every((lead) => selectedIds.has(lead.id));

  const updateFilter = (key: keyof DiscoveryFilters, value: string) => {
    setFilters((current) => ({ ...current, [key]: value }));
  };

  const toggleVisibleSelection = () => {
    setSelectedIds((current) => {
      const next = new Set(current);
      if (pageAllSelected) visibleLeads.forEach((lead) => next.delete(lead.id));
      else visibleLeads.forEach((lead) => next.add(lead.id));
      return next;
    });
  };

  if (loading && leads.length === 0) {
    return (
      <div className="flex min-h-[55vh] items-center justify-center gap-3 text-sm text-[#796758]">
        <Spinner className="h-6 w-6" />
        Loading opportunities…
      </div>
    );
  }

  return (
    <div className="discover-page">
      <div className="discover-heading">
        <div>
          <h1>Discover <span>Opportunities</span></h1>
          <p>Find the best job and freelance opportunities tailored to your profile.</p>
        </div>
        <div className="opportunity-count-card" aria-label={`${stats?.total_leads ?? 0} opportunities available`}>
          <span className="count-icon"><Icon name="briefcase" /></span>
          <span className="count-copy">
            <strong>{stats?.total_leads ?? "—"}</strong>
            <small>Available for you</small>
          </span>
          <Icon name="arrowUp" className="count-trend" />
        </div>
      </div>

      <section className="discover-toolbar" aria-label="Opportunity filters">
        <select
          aria-label="Filter by source"
          className="discover-select"
          value={filters.source}
          onChange={(event) => updateFilter("source", event.target.value)}
        >
          <option value="">All Sources</option>
          {Object.entries(SOURCE_LABEL).map(([source, label]) => (
            <option key={source} value={source}>{label}</option>
          ))}
        </select>
        <select
          aria-label="Filter by location"
          className="discover-select"
          value={filters.location_scope}
          onChange={(event) => updateFilter("location_scope", event.target.value)}
        >
          <option value="">All Locations</option>
          <option value="nepal">Nepal</option>
          <option value="remote">Remote</option>
          <option value="international">International</option>
        </select>
        <select
          aria-label="Filter by score"
          className="discover-select"
          value={filters.min_score}
          onChange={(event) => updateFilter("min_score", event.target.value)}
        >
          <option value="">All Scores</option>
          <option value="80">High fit (80+)</option>
          <option value="60">Good fit (60+)</option>
          <option value="40">Fair fit (40+)</option>
        </select>
        <select
          aria-label="Filter by opportunity type"
          className="discover-select"
          value={filters.employment_type}
          onChange={(event) => updateFilter("employment_type", event.target.value)}
        >
          <option value="">All Types</option>
          <option value="full_time">Full-time</option>
          <option value="part_time">Part-time</option>
          <option value="internship">Internship</option>
          <option value="freelance">Freelance</option>
          <option value="entry_level">Entry-level</option>
        </select>
        <label className="discover-search-wrap">
          <Icon name="search" />
          <input
            className="discover-search"
            type="search"
            value={keywordsText}
            onChange={(event) => setKeywordsText(event.target.value)}
            placeholder="Search opportunities..."
            aria-label="Search opportunities"
          />
        </label>
        <details className="discover-more-filters">
          <summary aria-label="More filters" title="More filters"><Icon name="filter" /></summary>
          <div className="more-filters-menu">
            <label>
              City or region
              <input
                value={filters.location}
                onChange={(event) => updateFilter("location", event.target.value)}
                placeholder="Filter by location"
              />
            </label>
            <label>
              Verification
              <select
                value={filters.verification_status}
                onChange={(event) => updateFilter("verification_status", event.target.value)}
              >
                <option value="">Any status</option>
                <option value="unverified">Unverified</option>
                <option value="source_verified">Source verified</option>
                <option value="needs_review">Needs review</option>
              </select>
            </label>
          </div>
        </details>
        <button
          className="discover-toolbar-button"
          onClick={() => navigate("/app/leads", { state: { openImport: true } })}
        >
          <Icon name="link" /> Import URL
        </button>
        <button className="discover-toolbar-button primary" onClick={() => void runScrape()} disabled={scraping}>
          {scraping ? <Spinner className="h-3.5 w-3.5" /> : <Icon name="sparkles" />}
          {scraping ? "Discovering..." : "Discover New Leads"}
        </button>
      </section>

      <section className="discover-results-card" aria-label="Opportunity results">
        <div className="discover-table-scroll">
          <table className="discover-table">
            <colgroup>
              <col style={{ width: "4%" }} />
              <col style={{ width: "25%" }} />
              <col style={{ width: "9%" }} />
              <col style={{ width: "6%" }} />
              <col style={{ width: "14%" }} />
              <col style={{ width: "12%" }} />
              <col style={{ width: "30%" }} />
            </colgroup>
            <thead>
              <tr>
                <th scope="col">
                  <input
                    className="discover-checkbox"
                    type="checkbox"
                    checked={pageAllSelected}
                    onChange={toggleVisibleSelection}
                    aria-label="Select all opportunities on this page"
                  />
                </th>
                <th scope="col">Title</th>
                <th scope="col">Source</th>
                <th scope="col">Score</th>
                <th scope="col">Status</th>
                <th scope="col">Location</th>
                <th scope="col">Actions</th>
              </tr>
            </thead>
            <tbody>
              {visibleLeads.map((lead) => {
                const listing = freshnessByLead.get(lead.id);
                const rawVerification = listing?.verification_status ?? "unverified";
                const verification = ["active", "expired"].includes(rawVerification)
                  ? "unverified"
                  : rawVerification;
                const availability = listing?.availability_status ?? "unverified";
                return (
                  <tr key={lead.id}>
                    <td>
                      <input
                        className="discover-checkbox"
                        type="checkbox"
                        checked={selectedIds.has(lead.id)}
                        onChange={() => setSelectedIds((current) => {
                          const next = new Set(current);
                          if (next.has(lead.id)) next.delete(lead.id);
                          else next.add(lead.id);
                          return next;
                        })}
                        aria-label={`Select ${lead.title}`}
                      />
                    </td>
                    <td>
                      <div className="lead-cell">
                        <span className="lead-icon-tile"><Icon name="briefcase" /></span>
                        <span className="lead-cell-copy">
                          <span className="lead-title" title={lead.title}>{lead.title}</span>
                          <span className="lead-company" title={lead.client_name || "Company not specified"}>
                            {lead.client_name || "Company not specified"}
                          </span>
                        </span>
                      </div>
                    </td>
                    <td><span className="discover-source" data-source={lead.source}>{sourceLabel(lead.source)}</span></td>
                    <td><span className="discover-score" aria-label={`Fit score ${lead.score}`}>{lead.score}</span></td>
                    <td>
                      <div className="discover-statuses">
                        <span className="discover-status" data-status={lead.status}>{readableLabel(lead.status)}</span>
                        <span className={`discover-verification ${availability}`} title={`Freshness: ${readableLabel(availability)}`}>
                          Freshness: {readableLabel(availability)}
                        </span>
                        <span className={`discover-verification ${verification}`} title={`Verification: ${readableLabel(verification)}`}>
                          {verification === "source_verified" && <Icon name="checkCircle" />}
                          Verification: {verification === "source_verified" ? "Verified" : readableLabel(verification)}
                        </span>
                      </div>
                    </td>
                    <td className="discover-location">
                      <span><Icon name="mapPin" />{lead.location || "Not specified"}</span>
                      {formatBudget(lead.budget, lead.currency) && (
                        <small>{formatBudget(lead.budget, lead.currency)}</small>
                      )}
                    </td>
                    <td>
                      <div className="row-actions">
                        <div className="row-action-rows">
                          <div className="row-actions-top">
                            <button
                              className="row-action"
                              disabled={loadingDetails}
                              onClick={() => void showRecommendationDetails(lead)}
                            >
                              <Icon name="eye" /> Fit Details
                            </button>
                            <button
                              className="row-action"
                              disabled={loadingKit}
                              onClick={() => void showApplicationAssistance(lead)}
                            >
                              <Icon name="edit" /> Draft application
                            </button>
                            <button
                              className="row-action track"
                              onClick={async () => {
                                try {
                                  await api.addApplication({ lead_id: lead.id });
                                  notify("Application tracking started");
                                  await load();
                                } catch (error) {
                                  notify(error instanceof Error ? error.message : "Failed to track application", "error");
                                }
                              }}
                            >
                              <Icon name="send" /> Track
                            </button>
                          </div>
                          <div className="row-actions-bottom">
                            {listing?.availability_status !== "active" && (
                              <button
                                className="row-action"
                                onClick={() => void updateFreshness(lead.id, "active")}
                                title="Mark listing active"
                              >
                                Mark Active
                              </button>
                            )}
                            {listing?.availability_status !== "expired" && (
                              <button
                                className="row-action"
                                onClick={() => void updateFreshness(lead.id, "expired")}
                                title="Mark listing expired"
                              >
                                Mark Expired
                              </button>
                            )}
                          </div>
                        </div>
                        <details className="row-action-menu">
                          <summary aria-label={`More actions for ${lead.title}`} title="More actions">
                            <Icon name="more" />
                          </summary>
                          <div>
                            <button onClick={() => void showMetadataEditor(lead)}>
                              <Icon name="edit" /> Edit metadata
                            </button>
                            <button onClick={() => navigate("/app/leads", { state: { editLeadId: lead.id } })}>
                              <Icon name="edit" /> Edit opportunity
                            </button>
                            <a href={lead.url} target="_blank" rel="noreferrer">
                              <Icon name="external" /> View source
                            </a>
                          </div>
                        </details>
                      </div>
                    </td>
                  </tr>
                );
              })}
              {visibleLeads.length === 0 && (
                <tr>
                  <td colSpan={7} className="py-12 text-center text-sm text-[#796758]">
                    No opportunities match these filters.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <div className="discover-pagination">
          <span>Showing {firstResult}–{lastResult} of {leads.length} results</span>
          <div className="pagination-controls" aria-label="Opportunity pages">
            <button
              className="pagination-button"
              disabled={page <= 1}
              onClick={() => setPage((current) => Math.max(1, current - 1))}
              aria-label="Previous page"
            >
              <Icon name="chevronLeft" />
            </button>
            {pageNumbers.map((pageNumber) => (
              <button
                key={pageNumber}
                className={`pagination-button ${pageNumber === page ? "active" : ""}`}
                onClick={() => setPage(pageNumber)}
                aria-label={`Page ${pageNumber}`}
                aria-current={pageNumber === page ? "page" : undefined}
              >
                {pageNumber}
              </button>
            ))}
            <button
              className="pagination-button"
              disabled={page >= totalPages}
              onClick={() => setPage((current) => Math.min(totalPages, current + 1))}
              aria-label="Next page"
            >
              <Icon name="chevronRight" />
            </button>
          </div>
        </div>
      </section>

      <details className="duplicate-review-details">
        <summary>Duplicate review {pendingDuplicates.length > 0 && `(${pendingDuplicates.length} awaiting review)`}</summary>
        <div className="duplicate-review-content">
          <div className="duplicate-review-row">
            <span>Suggestions never delete or merge opportunities automatically.</span>
            <Button variant="secondary" size="sm" loading={detectingDuplicates} onClick={() => void detectDuplicates()}>
              Find duplicates
            </Button>
          </div>
          {pendingDuplicates.length ? pendingDuplicates.map((item) => (
            <div key={item.id} className="duplicate-review-row">
              <span>{item.lead_title} / {item.duplicate_title} ({Math.round(item.similarity * 100)}% similar)</span>
              <div className="duplicate-review-actions">
                <button onClick={() => void reviewDuplicate(item.id, "dismissed")}>Not duplicate</button>
                <button className="confirm" onClick={() => void reviewDuplicate(item.id, "confirmed_duplicate")}>Confirm duplicate</button>
              </div>
            </div>
          )) : (
            <div className="duplicate-review-row">No duplicate suggestions awaiting review.</div>
          )}
        </div>
      </details>

      <Modal
        open={Boolean(detailsLead)}
        title={`Recommendation details: ${detailsLead?.title ?? ""}`}
        onClose={() => setDetailsLead(null)}
        footer={<Button variant="secondary" onClick={() => setDetailsLead(null)}>Close</Button>}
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
              ) : <p className="mt-1 text-slate-500">No matching factors were identified.</p>}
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

      <Modal
        open={Boolean(assistanceLead)}
        title={`Application draft: ${assistanceLead?.title ?? ""}`}
        onClose={() => setAssistanceLead(null)}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAssistanceLead(null)}>Close</Button>
            <Button
              onClick={() => void copyDraft()}
              disabled={loadingKit || outreachDrafts.length === 0}
            >
              Copy edited draft
            </Button>
          </>
        }
      >
        {loadingKit ? (
          <div className="flex items-center gap-2 text-sm text-slate-500">
            <Spinner className="h-4 w-4" />
            Preparing profile-based drafts…
          </div>
        ) : applicationKit && outreachDrafts.length > 0 ? (
          <div className="space-y-4">
            <p className="rounded-lg bg-amber-50 p-3 text-sm text-amber-900">
              These editable templates use information in your profile and this listing. Review every claim before using them. Nothing is submitted automatically.
            </p>
            <label className="block text-sm font-medium text-slate-700" htmlFor="application-draft-medium">
              Draft type
              <select
                id="application-draft-medium"
                className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2"
                value={selectedDraftIndex}
                onChange={(event) => setSelectedDraftIndex(Number(event.target.value))}
              >
                {outreachDrafts.map((draft, index) => (
                  <option key={draft.medium} value={index}>{readableLabel(draft.medium)}</option>
                ))}
              </select>
            </label>
            {(() => {
              const draft = draftEdits[selectedDraftIndex] ?? outreachDrafts[selectedDraftIndex];
              if (!draft) return null;
              return (
                <div className="space-y-3">
                  {draft.subject !== null && (
                    <label className="block text-sm font-medium text-slate-700" htmlFor="application-draft-subject">
                      Subject
                      <input
                        id="application-draft-subject"
                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2"
                        value={draft.subject ?? ""}
                        onChange={(event) => setDraftEdits((current) => ({
                          ...current,
                          [selectedDraftIndex]: { ...draft, subject: event.target.value },
                        }))}
                      />
                    </label>
                  )}
                  <label className="block text-sm font-medium text-slate-700" htmlFor="application-draft-body">
                    Draft text
                    <textarea
                      id="application-draft-body"
                      rows={14}
                      className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm"
                      value={draft.body}
                      onChange={(event) => setDraftEdits((current) => ({
                        ...current,
                        [selectedDraftIndex]: { ...draft, body: event.target.value },
                      }))}
                    />
                  </label>
                </div>
              );
            })()}
            <div className="text-xs text-slate-500">
              {applicationKit.contact.name && <span>{applicationKit.contact.name}</span>}
              {applicationKit.contact.email && <span>{applicationKit.contact.name ? " · " : ""}{applicationKit.contact.email}</span>}
              {applicationKit.contact.portfolio && <span> · {applicationKit.contact.portfolio}</span>}
            </div>
            {/^https?:\/\//i.test(applicationKit.apply_url) ? (
              <a
                href={applicationKit.apply_url}
                target="_blank"
                rel="noopener noreferrer"
                className="text-sm font-medium text-indigo-700 underline"
              >
                Open original listing to apply
              </a>
            ) : (
              <p className="text-sm text-slate-500">No safe external application URL is available.</p>
            )}
          </div>
        ) : (
          <p className="text-sm text-slate-500">No editable drafts are available for this opportunity.</p>
        )}
      </Modal>

      <Modal
        open={Boolean(metadataLead)}
        title={`Edit opportunity metadata: ${metadataLead?.title ?? ""}`}
        onClose={() => setMetadataLead(null)}
        footer={
          <>
            <Button variant="secondary" onClick={() => setMetadataLead(null)}>Cancel</Button>
            <Button
              loading={savingMetadata}
              disabled={loadingMetadata || !opportunityMetadata}
              onClick={() => void saveOpportunityMetadata()}
            >
              Save metadata
            </Button>
          </>
        }
      >
        {loadingMetadata ? (
          <div className="flex items-center gap-2 text-sm text-slate-500">
            <Spinner className="h-4 w-4" />
            Loading opportunity metadata…
          </div>
        ) : opportunityMetadata ? (
          <div className="grid gap-4 sm:grid-cols-2">
            <label className="block text-sm font-medium text-slate-700" htmlFor="metadata-employment">
              Employment type
              <select
                id="metadata-employment"
                className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2"
                value={opportunityMetadata.employment_type ?? ""}
                onChange={(event) => setOpportunityMetadata((current) => current && ({
                  ...current,
                  employment_type: event.target.value || null,
                }))}
              >
                <option value="">Not specified</option>
                {["full_time", "part_time", "internship", "freelance", "contract", "temporary", "entry_level"].map((value) => (
                  <option key={value} value={value}>{readableLabel(value)}</option>
                ))}
              </select>
            </label>
            <label className="block text-sm font-medium text-slate-700" htmlFor="metadata-location-scope">
              Location scope
              <select
                id="metadata-location-scope"
                className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2"
                value={opportunityMetadata.location_scope ?? ""}
                onChange={(event) => setOpportunityMetadata((current) => current && ({
                  ...current,
                  location_scope: event.target.value || null,
                }))}
              >
                <option value="">Not specified</option>
                <option value="nepal">Nepal</option>
                <option value="remote">Remote</option>
                <option value="international">International</option>
              </select>
            </label>
            <label className="block text-sm font-medium text-slate-700" htmlFor="metadata-expiry">
              Expiry date
              <input
                id="metadata-expiry"
                type="date"
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2"
                value={opportunityMetadata.expiry_date ?? ""}
                onChange={(event) => setOpportunityMetadata((current) => current && ({
                  ...current,
                  expiry_date: event.target.value || null,
                }))}
              />
            </label>
            <label className="block text-sm font-medium text-slate-700" htmlFor="metadata-verification">
              Verification
              <select
                id="metadata-verification"
                className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2"
                value={opportunityMetadata.verification_status}
                onChange={(event) => setOpportunityMetadata((current) => current && ({
                  ...current,
                  verification_status: event.target.value,
                }))}
              >
                <option value="unverified">Unverified</option>
                <option value="source_verified">Source verified</option>
                <option value="needs_review">Needs review</option>
              </select>
            </label>
            <label className="block text-sm font-medium text-slate-700 sm:col-span-2" htmlFor="metadata-source-url">
              Original source URL
              <input
                id="metadata-source-url"
                type="url"
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2"
                value={opportunityMetadata.original_source_url ?? ""}
                onChange={(event) => setOpportunityMetadata((current) => current && ({
                  ...current,
                  original_source_url: event.target.value || null,
                }))}
              />
            </label>
            {opportunityMetadata.last_checked_at && (
              <p className="text-xs text-slate-500 sm:col-span-2">
                Last checked: {opportunityMetadata.last_checked_at}
              </p>
            )}
          </div>
        ) : null}
      </Modal>
    </div>
  );
}
