import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { api } from "../api";
import { askPratik, SUGGESTED_QUESTIONS, type PratikContext } from "../lib/assistant";
import type { Profile, Stats } from "../types";
import { Icon } from "./Icon";

interface AskCtx {
  open: () => void;
}

const AskContext = createContext<AskCtx | null>(null);

export function useAsk(): AskCtx {
  const ctx = useContext(AskContext);
  if (!ctx) throw new Error("useAsk must be used inside <AskPratikProvider>");
  return ctx;
}

const EMPTY_STATS: Stats = {
  total_leads: 0,
  new_leads: 0,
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
};

const EMPTY_PROFILE: Profile = {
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
};

interface Msg {
  id: number;
  from: "user" | "pratik";
  text: string;
}

const GREETING =
  "Hey, I'm Pratik 👋 Ask me about opportunities, scraping, applications, your profile, or skills. I answer from your live data.";

function AskProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const [closing, setClosing] = useState(false);
  const [messages, setMessages] = useState<Msg[]>([]);
  const [input, setInput] = useState("");
  const [typing, setTyping] = useState(false);
  const ctxRef = useRef<PratikContext | null>(null);
  const ctxPromiseRef = useRef<Promise<void> | null>(null);
  const nextId = useRef(1);
  const bottomRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const loadContext = useCallback(async () => {
    try {
      const [stats, profile, keywords, sources, applications, linkedin] = await Promise.all([
        api.stats(),
        api.getProfile(),
        api.getKeywords(),
        api.getSources(),
        api.listApplications(),
        api.linkedinStatus(),
      ]);
      ctxRef.current = {
        loaded: true,
        stats,
        profile,
        keywords: keywords.keywords,
        sources: sources.keywords,
        applications,
        linkedinConnected: linkedin.connected,
      };
    } catch {
      ctxRef.current = {
        loaded: false,
        stats: EMPTY_STATS,
        profile: EMPTY_PROFILE,
        keywords: [],
        sources: [],
        applications: [],
        linkedinConnected: false,
      };
    }
  }, []);

  const openWidget = useCallback(() => {
    setOpen(true);
    setClosing(false);
    ctxPromiseRef.current ??= loadContext();
  }, [loadContext]);

  const closeWidget = useCallback(() => {
    setClosing(true);
    window.setTimeout(() => {
      setOpen(false);
      setClosing(false);
    }, 170);
  }, []);

  // Seed the conversation the first time it opens.
  useEffect(() => {
    if (open && messages.length === 0) {
      setMessages([{ id: nextId.current++, from: "pratik", text: GREETING }]);
    }
  }, [open, messages.length]);

  // Keep the latest message in view.
  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [messages, typing]);

  // Focus the input when opened.
  useEffect(() => {
    if (open && !closing) window.setTimeout(() => inputRef.current?.focus(), 180);
  }, [open, closing]);

  const fallbackCtx = (): PratikContext => ({
    loaded: false,
    stats: EMPTY_STATS,
    profile: EMPTY_PROFILE,
    keywords: [],
    sources: [],
    applications: [],
    linkedinConnected: false,
  });

  const send = useCallback(
    async (raw: string) => {
      const text = raw.trim();
      if (!text) return;
      setInput("");
      setMessages((m) => [...m, { id: nextId.current++, from: "user", text }]);
      setTyping(true);
      if (!ctxRef.current) {
        try {
          await ctxPromiseRef.current;
        } catch {}
      }
      await new Promise((r) => window.setTimeout(r, 700));
      const answer = askPratik(text, ctxRef.current ?? fallbackCtx());
      setMessages((m) => [...m, { id: nextId.current++, from: "pratik", text: answer }]);
      setTyping(false);
    },
    [],
  );

  const value = useMemo(() => ({ open: openWidget }), [openWidget]);
  const hasConversation = messages.length > 1;

  return (
    <AskContext.Provider value={value}>
      {children}

      {/* Launcher */}
      <div className="fixed bottom-5 right-5 z-40 flex items-center gap-3">
        {!open && (
          <button
            type="button"
            onClick={openWidget}
            className="animate-pop-in hidden items-center gap-2 rounded-full border border-white/20 bg-slate-900 py-2 pl-3 pr-4 text-sm font-semibold text-white shadow-lg transition hover:bg-slate-800 sm:inline-flex"
          >
            <Icon name="sparkles" className="h-4 w-4 text-fuchsia-400" />
            Ask Pratik
          </button>
        )}
        <button
          type="button"
          onClick={open ? closeWidget : openWidget}
          aria-label={open ? "Close Pratik" : "Ask Pratik"}
          aria-expanded={open}
          className="relative grid h-14 w-14 place-items-center rounded-full bg-gradient-to-br from-indigo-500 via-violet-500 to-fuchsia-500 text-white shadow-xl shadow-indigo-500/40 transition-transform hover:scale-105 active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-fuchsia-400"
        >
          {!open && <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-fuchsia-400 opacity-40" />}
          <Icon name={open ? "close" : "sparkles"} className="relative z-10 h-6 w-6" />
        </button>
      </div>

      {/* Chat popup */}
      {open && (
        <div
          role="dialog"
          aria-label="Chat with Pratik"
          className={`fixed bottom-24 right-4 z-40 flex h-[30rem] w-[calc(100vw-2rem)] max-w-sm flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl transition-all duration-150 sm:right-6 ${closing ? "translate-y-3 scale-95 opacity-0" : "animate-pop-in"}`}
        >
          <header className="bg-gradient-to-r from-indigo-600 via-violet-600 to-fuchsia-600 px-4 py-3 text-white">
            <div className="flex items-center gap-3">
              <div className="relative">
                <span className="grid h-10 w-10 place-items-center rounded-full bg-white/20">
                  <Icon name="sparkles" className="h-5 w-5" />
                </span>
                <span className="absolute -bottom-0.5 -right-0.5 h-3 w-3 rounded-full border-2 border-indigo-600 bg-emerald-400" />
              </div>
              <div className="min-w-0 flex-1">
                <p className="text-sm font-bold">Pratik</p>
                <p className="text-[11px] text-indigo-100">Your AI freelancer sidekick</p>
              </div>
              <button
                type="button"
                onClick={closeWidget}
                aria-label="Close chat"
                className="grid h-8 w-8 place-items-center rounded-full text-indigo-100 transition-colors hover:bg-white/15 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/50"
              >
                <Icon name="close" className="h-4 w-4" />
              </button>
            </div>
          </header>

          <div className="flex-1 space-y-3 overflow-y-auto bg-slate-50 px-4 py-4">
            {messages.map((m) => (
              <div key={m.id} className={`flex ${m.from === "user" ? "justify-end" : "justify-start"}`}>
                <div
                  className={`max-w-[85%] whitespace-pre-line rounded-2xl px-3.5 py-2.5 text-sm leading-relaxed ${
                    m.from === "user"
                      ? "rounded-br-md bg-gradient-to-r from-indigo-500 to-violet-500 text-white"
                      : "rounded-bl-md border border-slate-200 bg-white text-slate-700"
                  }`}
                >
                  {m.text}
                </div>
              </div>
            ))}

            {typing && (
              <div className="flex justify-start">
                <div className="flex items-center gap-1.5 rounded-2xl rounded-bl-md border border-slate-200 bg-white px-4 py-3">
                  {[0, 1, 2].map((i) => (
                    <span
                      key={i}
                      className="h-2 w-2 animate-bounce rounded-full bg-indigo-400"
                      style={{ animationDelay: `${i * 120}ms` }}
                    />
                  ))}
                </div>
              </div>
            )}

            {!hasConversation && (
              <div className="flex flex-wrap gap-2 pt-1">
                {SUGGESTED_QUESTIONS.map((q) => (
                  <button
                    key={q}
                    type="button"
                    onClick={() => void send(q)}
                    className="rounded-full border border-indigo-200 bg-indigo-50 px-3 py-1.5 text-xs font-medium text-indigo-700 transition-colors hover:bg-indigo-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-indigo-400"
                  >
                    {q}
                  </button>
                ))}
              </div>
            )}

            <div ref={bottomRef} />
          </div>

          <form
            className="flex items-center gap-2 border-t border-slate-200 bg-white px-3 py-3"
            onSubmit={(e) => {
              e.preventDefault();
              void send(input);
            }}
          >
            <label htmlFor="ask-input" className="sr-only">
              Ask Pratik
            </label>
            <input
              id="ask-input"
              ref={inputRef}
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder="Ask Pratik anything…"
              autoComplete="off"
              className="min-w-0 flex-1 rounded-xl border border-slate-300 bg-slate-50 px-3.5 py-2 text-sm focus:border-indigo-400 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            />
            <button
              type="submit"
              disabled={!input.trim()}
              aria-label="Send message"
              className="grid h-10 w-10 shrink-0 place-items-center rounded-xl bg-gradient-to-r from-indigo-500 to-violet-500 text-white transition-transform hover:scale-105 active:scale-95 disabled:cursor-not-allowed disabled:opacity-40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-indigo-400"
            >
              <Icon name="send" className="h-4 w-4" />
            </button>
          </form>
        </div>
      )}
    </AskContext.Provider>
  );
}

export {
  AskProvider as AskPratikProvider,
  type PratikContext,
};

export function AskPratikCard() {
  const { open } = useAsk();
  return (
    <button
      type="button"
      onClick={open}
      className="group flex w-full items-center gap-4 rounded-2xl border border-indigo-100 bg-gradient-to-r from-indigo-50 via-violet-50 to-fuchsia-50 px-5 py-4 text-left transition-all hover:border-indigo-300 hover:shadow-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-indigo-400"
    >
      <span className="grid h-12 w-12 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-indigo-500 via-violet-500 to-fuchsia-500 text-white shadow-lg shadow-indigo-500/30 transition-transform group-hover:scale-105">
        <Icon name="sparkles" className="h-6 w-6" />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-sm font-bold text-slate-900">Need a hand? Ask Pratik</span>
        <span className="block truncate text-sm text-slate-500">
          Opportunities, applications, your skills — I answer from your live data in a tap.
        </span>
      </span>
      <span className="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-white text-indigo-600 shadow-sm transition-transform group-hover:translate-x-0.5">
        <Icon name="arrowUp" className="h-4 w-4 -rotate-90" />
      </span>
    </button>
  );
}