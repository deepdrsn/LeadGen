import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { ToastProvider } from "../components/Toast";
import { api } from "../api";
import type { Client } from "../types";
import Clients from "./Clients";

vi.mock("../api", () => ({
  api: {
    listClients: vi.fn(),
    updateClient: vi.fn(),
    addClient: vi.fn(),
    deleteClient: vi.fn(),
  },
}));

const client: Client = {
  id: 8,
  lead_id: 3,
  name: "Acme",
  email: null,
  company: "Acme Ltd",
  country: null,
  website: null,
  whatsapp: null,
  source: "manual",
  linkedin: null,
  past_work: null,
  preferences: null,
  status: "active",
  notes: null,
  created_at: "2026-01-01",
  updated_at: "2026-01-01",
};

describe("Client management", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.listClients).mockResolvedValue([client]);
    vi.mocked(api.updateClient).mockResolvedValue({ message: "updated" });
  });

  it("submits a client edit only once", async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter>
        <ToastProvider>
          <Clients />
        </ToastProvider>
      </MemoryRouter>,
    );

    await screen.findByText("Acme Ltd");
    await user.click(screen.getByTitle("Edit"));
    await user.clear(screen.getByLabelText(/name/i));
    await user.type(screen.getByLabelText(/name/i), "Updated Acme");
    await user.click(screen.getByRole("button", { name: /save changes/i }));

    await waitFor(() => {
      expect(api.updateClient).toHaveBeenCalledTimes(1);
      expect(api.updateClient).toHaveBeenCalledWith(
        expect.objectContaining({ id: client.id, name: "Updated Acme" }),
      );
    });
  });
});
