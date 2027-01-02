import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { ToastProvider } from "../components/Toast";
import { api } from "../api";
import Discover from "./Discover";
import type { Lead } from "../types";

vi.mock("../api", () => ({
  api: {
    stats: vi.fn(),
    listLeads: vi.fn(),
    listOpportunityFreshness: vi.fn(),
    listDuplicates: vi.fn(),
    scrape: vi.fn(),
    detectDuplicates: vi.fn(),
    resolveDuplicate: vi.fn(),
    updateOpportunityFreshness: vi.fn(),
    leadMatch: vi.fn(),
    leadSkillGap: vi.fn(),
    addApplication: vi.fn(),
    applyKit: vi.fn(),
    leadOutreach: vi.fn(),
    getOpportunityMetadata: vi.fn(),
    updateOpportunityMetadata: vi.fn(),
  },
}));

function createLead(id: number): Lead {
  return {
    id,
    source: "indeed",
    title: `Opportunity ${id}`,
    description: "A sample listing used to test the discovery page.",
    url: `https://example.test/jobs/${id}`,
    budget: null,
    budget_min: null,
    budget_max: null,
    currency: null,
    location: "Remote",
    technologies: "React",
    client_name: `Company ${id}`,
    posted_date: null,
    status: "new",
    score: 80,
    notes: null,
    created_at: "2026-01-01",
  };
}

function renderDiscover() {
  return render(
    <MemoryRouter initialEntries={["/app/discover"]}>
      <ToastProvider>
        <Discover />
      </ToastProvider>
    </MemoryRouter>,
  );
}

describe("Discover opportunities", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.stats).mockResolvedValue({
      total_leads: 5,
      new_leads: 5,
      applied_leads: 0,
      won_leads: 0,
      total_clients: 0,
      active_clients: 0,
      total_applications: 0,
      interviewed: 0,
      hired: 0,
      by_source: [],
      top_technologies: [],
      due_applications: 0,
      status_distribution: [],
      application_trend: [],
    });
    vi.mocked(api.listLeads).mockResolvedValue(Array.from({ length: 5 }, (_, index) => createLead(index + 1)));
    vi.mocked(api.listOpportunityFreshness).mockResolvedValue([]);
    vi.mocked(api.listDuplicates).mockResolvedValue([]);
  });

  it("paginates actual API results and reports the visible range", async () => {
    const user = userEvent.setup();
    renderDiscover();

    expect(await screen.findByText("Opportunity 1")).toBeInTheDocument();
    expect(screen.getByText("Showing 1–4 of 5 results")).toBeInTheDocument();
    expect(screen.queryByText("Opportunity 5")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Next page" }));
    expect(await screen.findByText("Opportunity 5")).toBeInTheDocument();
    expect(screen.getByText("Showing 5–5 of 5 results")).toBeInTheDocument();
    expect(screen.queryByText("Opportunity 1")).not.toBeInTheDocument();
  });

  it("passes toolbar filters through to the real leads API", async () => {
    const user = userEvent.setup();
    renderDiscover();
    await screen.findByText("Opportunity 1");

    await user.selectOptions(screen.getByRole("combobox", { name: "Filter by source" }), "indeed");
    await waitFor(() => {
      expect(api.listLeads).toHaveBeenLastCalledWith(
        expect.objectContaining({ source: "indeed", limit: 1000 }),
      );
    });
  });

  it("loads both application APIs and lets the user edit and copy a draft", async () => {
    const user = userEvent.setup();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    const lead = createLead(1);
    const draft = { medium: "email", subject: "Application", body: "Original text" };
    vi.mocked(api.applyKit).mockResolvedValue({
      lead,
      apply_url: lead.url,
      source: lead.source,
      outreach: [draft],
      contact: { name: null, email: null, portfolio: null, github: null, linkedin: null },
    });
    vi.mocked(api.leadOutreach).mockResolvedValue([draft]);
    renderDiscover();
    await screen.findByText("Opportunity 1");

    await user.click(screen.getAllByRole("button", { name: /draft application/i })[0]);
    const editor = await screen.findByLabelText(/draft text/i);
    expect(api.applyKit).toHaveBeenCalledWith(lead.id);
    expect(api.leadOutreach).toHaveBeenCalledWith(lead.id);
    await user.clear(editor);
    await user.type(editor, "Edited and reviewed");
    await user.click(screen.getByRole("button", { name: /copy edited draft/i }));
    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith("Subject: Application\n\nEdited and reviewed");
    });
    expect(screen.getByRole("link", { name: /open original listing to apply/i })).toHaveAttribute(
      "href",
      lead.url,
    );
  });

  it("loads, edits, and saves supported opportunity metadata", async () => {
    const user = userEvent.setup();
    const lead = createLead(1);
    vi.mocked(api.getOpportunityMetadata).mockResolvedValue({
      lead_id: lead.id,
      employment_type: null,
      location_scope: null,
      expiry_date: null,
      last_checked_at: null,
      verification_status: "unverified",
      original_source_url: null,
      duplicate_of: null,
      review_status: "active",
      availability_override: null,
    });
    renderDiscover();
    await screen.findByText("Opportunity 1");
    const menu = document.querySelector('summary[aria-label="More actions for Opportunity 1"]');
    if (!menu) throw new Error("Opportunity action menu is missing");
    await user.click(menu);
    await user.click(screen.getAllByRole("button", { name: /edit metadata/i })[0]);
    await user.selectOptions(await screen.findByLabelText(/employment type/i), "internship");
    await user.selectOptions(screen.getAllByLabelText(/^verification$/i)[1], "source_verified");
    await user.click(screen.getByRole("button", { name: /save metadata/i }));

    await waitFor(() => {
      expect(api.getOpportunityMetadata).toHaveBeenCalledWith(lead.id);
      expect(api.updateOpportunityMetadata).toHaveBeenCalledWith(lead.id, expect.objectContaining({
        employment_type: "internship",
        verification_status: "source_verified",
      }));
    });
  });
});
