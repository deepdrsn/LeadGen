import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { ToastProvider } from "../components/Toast";
import { api } from "../api";
import type { Lead } from "../types";
import Leads from "./Leads";

vi.mock("../api", () => ({
  api: {
    listLeads: vi.fn(),
    convertLead: vi.fn(),
  },
}));

const lead: Lead = {
  id: 12,
  source: "manual",
  title: "Fictional Backend Role",
  description: "Synthetic test lead",
  url: "https://example.com/role",
  budget: null,
  budget_min: null,
  budget_max: null,
  currency: null,
  location: null,
  technologies: null,
  client_name: "Fictional Company",
  posted_date: null,
  status: "new",
  score: 0,
  notes: null,
  created_at: "2027-01-02T00:00:00Z",
};

describe("Lead conversion", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.listLeads).mockResolvedValue([lead]);
    vi.mocked(api.convertLead).mockResolvedValue({ message: "converted to client" });
  });

  it("connects the Leads action to the conversion API and refreshes the list", async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter>
        <ToastProvider>
          <Leads />
        </ToastProvider>
      </MemoryRouter>,
    );

    await screen.findByText("Fictional Backend Role");
    await user.click(screen.getByRole("button", { name: "Convert to client" }));

    await waitFor(() => {
      expect(api.convertLead).toHaveBeenCalledTimes(1);
      expect(api.convertLead).toHaveBeenCalledWith(lead.id);
      expect(api.listLeads).toHaveBeenCalledTimes(2);
    });
    expect(await screen.findByText("converted to client")).toBeInTheDocument();
  });
});
