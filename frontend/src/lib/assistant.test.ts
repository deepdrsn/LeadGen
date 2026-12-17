import { describe, expect, it } from "vitest";
import { askPratik, type PratikContext } from "./assistant";

const context: PratikContext = {
  loaded: true,
  stats: {
    total_leads: 2,
    new_leads: 1,
    applied_leads: 0,
    won_leads: 0,
    total_clients: 1,
    active_clients: 1,
    total_applications: 0,
    interviewed: 0,
    hired: 0,
    by_source: [],
    top_technologies: [],
    due_applications: 0,
    status_distribution: [],
    application_trend: [],
  },
  profile: {
    name: null,
    title: null,
    email: null,
    location: null,
    rate: null,
    skills: [],
    experience: null,
    availability: null,
    bio: null,
    portfolio: null,
    linkedin: null,
    github: null,
    upwork: null,
    fiverr: null,
    freelancer: null,
    twitter: null,
    website: null,
    education: null,
    certifications: null,
    preferred_categories: [],
    preferred_employment_types: [],
    preferred_locations: [],
    remote_preference: null,
    entry_level_ok: false,
  },
  keywords: [],
  sources: [],
  applications: [],
  linkedinConnected: false,
};

describe("assistant product guidance", () => {
  it("explains client conversion without promising escrow or payment features", () => {
    const answer = askPratik("How do I convert a lead to a client?", context);

    expect(answer).toContain("Convert a won lead");
    expect(answer).toContain("manage that client's details");
    expect(answer).not.toMatch(/escrow|wallet|blockchain|crypto|on-chain/i);
  });

  it("does not claim to support cryptocurrency payments", () => {
    const answer = askPratik("How do I pay with crypto?", context);

    expect(answer).toContain("outside my wheelhouse");
    expect(answer).not.toMatch(/escrow|wallet|blockchain|crypto|on-chain/i);
  });
});
