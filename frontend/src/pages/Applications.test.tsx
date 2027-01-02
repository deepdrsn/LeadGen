import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import Applications from "./Applications";
import { ToastProvider } from "../components/Toast";
import { api } from "../api";

vi.mock("../api", () => ({
  api: {
    applicationsDue: vi.fn(),
    listApplications: vi.fn(),
    updateApplication: vi.fn(),
    deleteApplication: vi.fn(),
    applicationHistory: vi.fn(),
  },
}));

describe("Applications follow-ups route", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("loads due applications when opened through the follow-ups route", async () => {
    vi.mocked(api.applicationsDue).mockResolvedValue([]);

    render(
      <MemoryRouter initialEntries={["/app/follow-ups"]}>
        <ToastProvider>
          <Applications />
        </ToastProvider>
      </MemoryRouter>,
    );

    expect(await screen.findByText("No follow-ups due")).toBeInTheDocument();
    expect(api.applicationsDue).toHaveBeenCalledTimes(1);
    expect(api.listApplications).not.toHaveBeenCalled();
  });

  it("saves a validated follow-up date-time as UTC", async () => {
    const user = userEvent.setup();
    vi.mocked(api.listApplications).mockResolvedValue([{
      id: 4,
      lead_id: 2,
      client_id: null,
      status: "applied",
      applied_at: null,
      replied_at: null,
      interviewed_at: null,
      offered_at: null,
      hired_at: null,
      company: "Acme",
      contact: null,
      next_scheduled: null,
      follow_up_count: 0,
      last_follow_up: null,
      notes: null,
      created_at: "2026-01-01",
      lead_title: "React developer",
      lead_url: null,
      lead_source: null,
      interview_date: null,
      outcome: null,
      resume_id: null,
      draft_cover_letter: null,
      draft_proposal: null,
    }]);
    vi.mocked(api.updateApplication).mockResolvedValue({ message: "updated" });

    render(
      <MemoryRouter initialEntries={["/app/applications"]}>
        <ToastProvider>
          <Applications />
        </ToastProvider>
      </MemoryRouter>,
    );
    await screen.findByText("React developer");
    await user.click(screen.getByRole("button", { name: "Edit" }));
    fireEvent.change(screen.getByLabelText(/next follow-up/i), {
      target: { value: "2026-07-14T09:30" },
    });
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(api.updateApplication).toHaveBeenCalledWith(4, expect.objectContaining({
        next_scheduled: new Date("2026-07-14T09:30").toISOString(),
      }));
    });
  });
});
