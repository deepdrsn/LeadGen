import type {
  ApiMessage,
  Application,
  ApplicationHistoryEvent,
  ApplicationUpdate,
  ApplyKit,
  AutoUpdateSettings,
  Client,
  LeadFilters,
  KeywordSetting,
  Lead,
  MatchExplanation,
  NewApplication,
  NewClient,
  NewLead,
  UpdateLead,
  OutreachDraft,
  Profile,
  OpportunityMetadata,
  OpportunityFreshness,
  RecommendationEvaluation,
  Resume,
  ScrapeResponse,
  SkillGapReport,
  Stats,
} from "./types";

const BASE = (import.meta.env.VITE_API_URL as string | undefined) ?? "";

const TOKEN_KEY = "leadgen_token";

function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

/** When the token dies, nudge the app back to the login screen. */
function emitUnauthorized() {
  window.dispatchEvent(new Event("leadgen:unauthorized"));
}

export const auth = {
  getToken,
  setToken(token: string) {
    localStorage.setItem(TOKEN_KEY, token);
  },
  clearToken() {
    localStorage.removeItem(TOKEN_KEY);
  },
};

async function request<T>(path: string, init?: RequestInit, timeoutMs = 20000): Promise<T> {
  const headers: Record<string, string> = {
    "Content-Type": "application/json",
    ...(init?.headers as Record<string, string> | undefined),
  };
  const token = getToken();
  if (token) headers["Authorization"] = `Bearer ${token}`;

  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  let res: Response;
  try {
    res = await fetch(`${BASE}${path}`, { ...init, headers, signal: controller.signal });
  } catch {
    if (controller.signal.aborted) {
      throw new Error(`Request timed out after ${Math.round(timeoutMs / 1000)}s`);
    }
    throw new Error("Cannot reach the backend. Is `cargo run` server running on :8080?");
  } finally {
    clearTimeout(timer);
  }
  if (
    res.status === 401 &&
    !path.startsWith("/login") &&
    !path.startsWith("/register") &&
    !path.startsWith("/auth/recover-password")
  ) {
    auth.clearToken();
    emitUnauthorized();
  }
  if (!res.ok) {
    let message = `${res.status} ${res.statusText}`;
    try {
      const bodyText = await res.text();
      if (bodyText) {
        try {
          const body: unknown = JSON.parse(bodyText);
          if (typeof body === "string") message = body;
          else if (
            body &&
            typeof body === "object" &&
            "message" in body &&
            typeof body.message === "string"
          ) message = body.message;
          else message = bodyText;
        } catch {
          message = bodyText;
        }
      }
    } catch {
      /* keep fallback message */
    }
    throw new Error(message);
  }
  if (res.status === 204) return undefined as T;
  return res.json();
}

export const api = {
  login: (username: string, password: string) =>
    request<{ token: string; username: string; role?: string }>("/login", { method: "POST", body: JSON.stringify({ username, password }) }),
  register: (username: string, password: string) =>
    request<{ token: string; username: string; role?: string; message?: string }>("/register", {
      method: "POST",
      body: JSON.stringify({ username, password }),
    }),
    listOpportunityFreshness: () =>
      request<OpportunityFreshness[]>("/leads/freshness"),
    updateOpportunityFreshness: (id: number, availability_status: string) =>
      request<ApiMessage>(`/leads/${id}/freshness`, {
        method: "PUT",
        body: JSON.stringify({ availability_status }),
      }),
  logout: () => request<{ message?: string }>("/auth/logout", { method: "POST" }),
  authStatus: () => request<{ authenticated: boolean; username: string | null; role?: string | null }>("/auth/status"),
  refreshSession: () => request<{ message: string; expires_at: number }>("/auth/refresh", { method: "POST" }),
  changePassword: (current_password: string, new_password: string) =>
    request<ApiMessage & { token: string }>("/auth/change-password", {
      method: "POST",
      body: JSON.stringify({ current_password, new_password }),
    }),
  createRecoveryKey: () =>
    request<{ recovery_key: string; message: string }>("/auth/recovery-key", { method: "POST" }),
  recoverPassword: (username: string, recovery_key: string, new_password: string) =>
    request<{ token: string; username: string; role?: string; message?: string }>("/auth/recover-password", {
      method: "POST",
      body: JSON.stringify({ username, recovery_key, new_password }),
    }),

  stats: () => request<Stats>("/stats"),

  listLeads(params?: LeadFilters) {
    const qs = new URLSearchParams();
    if (params?.source) qs.set("source", params.source);
    if (params?.status) qs.set("status", params.status);
    if (params?.q) qs.set("q", params.q);
    if (params?.limit) qs.set("limit", String(params.limit));
    if (params?.location_scope) qs.set("location_scope", params.location_scope);
    if (params?.location) qs.set("location", params.location);
    if (params?.employment_type) qs.set("employment_type", params.employment_type);
    if (params?.verification_status) qs.set("verification_status", params.verification_status);
    if (params?.min_score !== undefined) qs.set("min_score", String(params.min_score));
    const suffix = qs.size ? `?${qs.toString()}` : "";
    return request<Lead[]>(`/leads${suffix}`);
  },
  addLead: (lead: NewLead) =>
    request<ApiMessage>("/leads", { method: "POST", body: JSON.stringify(lead) }),
  updateLead: (id: number, lead: UpdateLead) =>
    request<ApiMessage>(`/leads/${id}`, { method: "PUT", body: JSON.stringify(lead) }),
  deleteLead: (id: number) =>
    request<ApiMessage>(`/leads/${id}`, { method: "DELETE" }),
  updateLeadStatus: (id: number, status: string) =>
    request<ApiMessage>(`/leads/${id}/status`, {
      method: "PATCH",
      body: JSON.stringify({ status }),
    }),
  updateLeadNotes: (id: number, notes: string) =>
    request<ApiMessage>(`/leads/${id}/notes`, {
      method: "PATCH",
      body: JSON.stringify({ notes }),
    }),
  convertLead: (id: number) =>
    request<ApiMessage>(`/leads/${id}/to-client`, { method: "POST" }),
  importLeadUrl: (url: string) =>
    request<ApiMessage>("/leads/import", { method: "POST", body: JSON.stringify({ url }) }),
  rescoreLeads: () => request<{ message: string; updated: number }>("/leads/rescore", { method: "POST" }),
  leadMatch: (id: number) => request<MatchExplanation>(`/leads/${id}/match`),
  leadSkillGap: (id: number) => request<SkillGapReport>(`/leads/${id}/skill-gap`),
  skillGapSummary: () => request<SkillGapReport>("/skill-gap/summary"),
  evaluateRecommendations: () =>
    request<RecommendationEvaluation>("/recommendations/evaluate"),
  getOpportunityMetadata: (id: number) =>
    request<OpportunityMetadata>(`/leads/${id}/metadata`),
  updateOpportunityMetadata: (
    id: number,
    metadata: Partial<OpportunityMetadata>,
  ) => request<ApiMessage>(`/leads/${id}/metadata`, {
    method: "PUT",
    body: JSON.stringify(metadata),
  }),
  detectDuplicates: () =>
    request<{ stored: number; message: string }>("/leads/duplicates/detect", { method: "POST" }),
  listDuplicates: () =>
    request<Array<{
      id: number;
      lead_id: number;
      duplicate_lead_id: number;
      similarity: number;
      review_status: string;
      created_at: string;
      lead_title: string;
      duplicate_title: string;
    }>>("/leads/duplicates"),
  resolveDuplicate: (id: number, review_status: "confirmed_duplicate" | "dismissed") =>
    request<ApiMessage>(`/leads/duplicates/${id}`, {
      method: "PUT",
      body: JSON.stringify({ review_status }),
    }),
  leadOutreach: (id: number) => request<OutreachDraft[]>(`/leads/${id}/outreach`),

  queuedLeads: () => request<Lead[]>("/leads/queue"),
  applyKit: (id: number) => request<ApplyKit>(`/leads/${id}/apply`),
  applicationsDue: () => request<Application[]>("/applications/due"),

  getAutoUpdateSettings: () => request<AutoUpdateSettings>("/settings/auto-update"),
  saveAutoUpdateSettings: (s: {
    enabled?: boolean;
    interval_mins?: number;
    threshold?: number;
  }) => request<ApiMessage>("/settings/auto-update", {
    method: "PUT",
    body: JSON.stringify(s),
  }),

  listClients: (status?: string) =>
    request<Client[]>(`/clients${status ? `?status=${status}` : ""}`),
  addClient: (client: NewClient) =>
    request<ApiMessage>("/clients", { method: "POST", body: JSON.stringify(client) }),
  updateClient: (client: Client) =>
    request<ApiMessage>(`/clients/${client.id}`, {
      method: "PUT",
      body: JSON.stringify(client),
    }),
  deleteClient: (id: number) =>
    request<ApiMessage>(`/clients/${id}`, { method: "DELETE" }),

  getKeywords: () => request<KeywordSetting>("/settings/keywords"),
  saveKeywords: (keywords: string[]) =>
    request<ApiMessage>("/settings/keywords", {
      method: "PUT",
      body: JSON.stringify({ keywords }),
    }),
  getSources: () => request<KeywordSetting>("/settings/sources"),
  saveSources: (sources: string[]) =>
    request<ApiMessage>("/settings/sources", {
      method: "PUT",
      body: JSON.stringify({ keywords: sources }),
    }),

  scrape: (body: { sources?: string[]; keywords?: string[] } = {}) =>
    request<ScrapeResponse>(
      "/scrape",
      { method: "POST", body: JSON.stringify(body) },
      240_000,
    ),

  listApplications: () => request<Application[]>("/applications"),
  applicationHistory: (id: number) =>
    request<ApplicationHistoryEvent[]>(`/applications/${id}/history`),
  addApplication: (app: NewApplication) =>
    request<ApiMessage>("/applications", { method: "POST", body: JSON.stringify(app) }),
  updateApplication: (id: number, update: ApplicationUpdate) =>
    request<ApiMessage>(`/applications/${id}`, { method: "PATCH", body: JSON.stringify(update) }),
  deleteApplication: (id: number) =>
    request<ApiMessage>(`/applications/${id}`, { method: "DELETE" }),

  getProfile: () => request<Profile>("/profile"),
  saveProfile: (profile: Profile) =>
    request<ApiMessage>("/profile", { method: "PUT", body: JSON.stringify(profile) }),

  listResumes: () => request<Resume[]>("/resumes"),
  uploadResume: async (file: File): Promise<Resume> => {
    const form = new FormData();
    form.append("resume", file);
    const token = getToken();
    const headers: Record<string, string> = {};
    if (token) headers["Authorization"] = `Bearer ${token}`;
    const response = await fetch(`${BASE}/resumes`, {
      method: "POST",
      headers,
      body: form,
    });
    if (!response.ok) {
      let message = `${response.status} ${response.statusText}`;
      try {
        const body = await response.json();
        if (typeof body === "string" && body) message = body;
      } catch {
        /* keep fallback message */
      }
      throw new Error(message);
    }
    return response.json();
  },
  deleteResume: (id: number) =>
    request<ApiMessage>(`/resumes/${id}`, { method: "DELETE" }),
  reviewResume: (
    id: number,
    payload: {
      skills: string[];
      education: string[];
      experience: string[];
      certifications: string[];
      projects: string[];
      summary?: string;
      confirmed: boolean;
    },
  ) =>
    request<Resume>(`/resumes/${id}/review`, {
      method: "PUT",
      body: JSON.stringify(payload),
    }),
  applyResumeToProfile: (id: number, overwrite = false) =>
    request<Profile>(`/resumes/${id}/apply-to-profile`, {
      method: "POST",
      body: JSON.stringify({ overwrite }),
    }),

  getLinkedinSettings: () =>
    request<{ client_id: string; client_secret_set: boolean; redirect_uri: string }>("/settings/linkedin"),
  saveLinkedinSettings: (s: { client_id?: string; client_secret?: string; redirect_uri?: string }) =>
    request<ApiMessage>("/settings/linkedin", { method: "PUT", body: JSON.stringify(s) }),
  linkedinAuthUrl: (redirectUri?: string) =>
    request<{ url: string; state: string }>(
      `/linkedin/auth-url${redirectUri ? `?redirect_uri=${encodeURIComponent(redirectUri)}` : ""}`,
    ),
  linkedinCallback: (body: { code: string; state: string; redirect_uri?: string }) =>
    request<unknown>("/linkedin/callback", { method: "POST", body: JSON.stringify(body) }),
  linkedinStatus: () =>
    request<{ connected: boolean; configured: boolean; member_name: string; client_id: string }>(
      "/linkedin/status",
    ),
  listAdminUsers: () =>
    request<Array<{ username: string; role: "admin" | "user"; created_at: string }>>(
      "/admin/users",
    ),
  updateAdminRole: (username: string, role: "admin" | "user") =>
    request<ApiMessage>(`/admin/users/${encodeURIComponent(username)}/role`, {
      method: "PUT",
      body: JSON.stringify({ role }),
    }),
  deleteAdminUser: (username: string) =>
    request<ApiMessage>(`/admin/users/${encodeURIComponent(username)}`, {
      method: "DELETE",
    }),
};