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
});
