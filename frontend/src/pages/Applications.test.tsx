import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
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
});
