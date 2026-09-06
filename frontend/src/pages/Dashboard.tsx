import { useCallback, useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../api";
import type { Profile, Stats } from "../types";
import StatCard from "../components/StatCard";
import Spinner from "../components/Spinner";
import EmptyState from "../components/EmptyState";
import Button from "../components/Button";
import { Badge, statusTone } from "../components/Badge";
import { Icon } from "../components/Icon";
import { AskPratikCard } from "../components/AskPratik";
import { useToast } from "../components/Toast";
import { useSession } from "../session";

function timeOfDayGreeting() {
  const h = new Date().getHours();
  if (h < 12) return "Good morning";
  if (h < 18) return "Good afternoon";
  return "Good evening";
}

function todayLabel() {
  return new Date().toLocaleDateString(undefined, {
    weekday: "long",
    month: "long",
    day: "numeric",
  });
}

function withProtocol(url: string | null | undefined): string | null {
  if (!url || !url.trim()) return null;
  const u = url.trim();
  return /^https?:\/\//i.test(u) ? u : `https://${u}`;
}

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
};

export default function Dashboard() {
  const { username } = useSession();
  const [stats, setStats] = useState<Stats | null>(null);
  const [profile, setProfile] = useState<Profile>(EMPTY_PROFILE);
  const [loading, setLoading] = useState(true);
  const [scraping, setScraping] = useState(false);
  const { notify } = useToast();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [stat, prof] = await Promise.all([api.stats(), api.getProfile()]);
      setStats(stat);
      setProfile(prof);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load your dashboard", "error");
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  const runScrape = async () => {
    setScraping(true);
    try {
      const res = await api.scrape();
      notify(`Scraped sources — ${res.inserted} new leads (${res.total_found} found)`);
      if (res.errors.length) {
        res.errors.slice(0, 2).forEach((err) => notify(err, "info"));
      }
      await load();
    } catch (e) {
      notify(e instanceof Error ? e.message : "Scrape failed", "error");
    } finally {
      setScraping(false);
    }
  };

  const meta = useMemo(() => {
    const items: { icon: string; label: string }[] = [];
    if (profile.location) items.push({ icon: "globe", label: profile.location });
    if (profile.rate) items.push({ icon: "wallet", label: profile.rate });
    if (profile.experience) items.push({ icon: "briefcase", label: profile.experience });
    if (profile.availability) items.push({ icon: "check", label: profile.availability });
    return items;
  }, [profile]);

  const socials = useMemo(() => {
    const links: { label: string; icon: string; url: string }[] = [];
    const add = (label: string, icon: string, raw: string | null | undefined) => {
      const u = withProtocol(raw);
      if (u) links.push({ label, icon, url: u });
    };
    add("LinkedIn", "linkedin", profile.linkedin);
    add("Upwork", "briefcase", profile.upwork);
    add("Fiverr", "award", profile.fiverr);
    add("GitHub", "github", profile.github);
    add("X / Twitter", "twitter", profile.twitter);
    add("Portfolio", "globe", profile.portfolio);
    add("Website", "globe", profile.website);
    return links;
  }, [profile]);

  if (loading && !stats) {
    return (
      <div className="grid place-items-center py-24">
        <Spinner className="h-8 w-8" />
      </div>
    );
  }

  const s = stats ?? {
    total_leads: 0,
    new_leads: 0,
    applied_leads: 0,
    won_leads: 0,
    total_clients: 0,
    active_clients: 0,
    total_contracts: 0,
    total_applications: 0,
    interviewed: 0,
    hired: 0,
    by_source: [],
    top_technologies: [],
  };

  const maxSource = Math.max(1, ...s.by_source.map((x) => x.count));
  const maxTech = Math.max(1, ...s.top_technologies.map((x) => x.count));
  const initials = (profile.name || username).split(/\s+/).map((w) => w[0] ?? "").join("").slice(0, 2).toUpperCase();
  const specialty = profile.title || (profile.skills[0] ? `${profile.skills[0]} specialist` : "Freelancer");

  return (
    <div className="space-y-6">
      {/* ------------------------------- hero ------------------------------- */}
      <section className="animate-fade-in-down relative overflow-hidden rounded-2xl border border-slate-800 bg-slate-900 p-6 sm:p-8">
        <div className="absolute -right-10 -top-16 h-56 w-56 rounded-full bg-indigo-600/30 blur-3xl" />
        <div className="absolute right-24 -bottom-20 h-48 w-48 rounded-full bg-fuchsia-600/20 blur-3xl" />
        <div className="relative z-10 flex flex-wrap items-center justify-between gap-4">
          <div>
            <p className="text-xs font-medium uppercase tracking-wider text-indigo-300">{todayLabel()}</p>
            <h1 className="mt-1 text-2xl font-extrabold text-white sm:text-3xl">
              {timeOfDayGreeting()}, <span className="text-gradient">@{username}</span> 👋
            </h1>
            <p className="mt-2 max-w-xl text-sm text-slate-400">
              {specialty}. Your <span className="font-medium text-slate-200">{s.new_leads}</span> fresh leads and{" "}
              <span className="font-medium text-slate-200">{s.total_applications}</span> applications are waiting
              on you today.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button loading={scraping} icon={<Icon name="refresh" className="h-4 w-4" />} onClick={runScrape}>
              Run scrape
            </Button>
            <Link
              to="/leads"
              className="inline-flex items-center justify-center gap-2 rounded-lg border border-slate-700 bg-slate-800 px-3.5 py-2 text-sm font-medium text-white transition-colors hover:bg-slate-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-indigo-500"
            >
              View leads
            </Link>
          </div>
        </div>
      </section>

      {/* ---------------------------- quick stats --------------------------- */}
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4 lg:gap-4">
        <div className="animate-fade-in-up delay-100">
          <StatCard label="Total leads" value={s.total_leads} sub={`${s.new_leads} new`} icon={<Icon name="leads" className="h-5 w-5" />} />
        </div>
        <div className="animate-fade-in-up delay-200">
          <StatCard label="Applications" value={s.total_applications} sub={`${s.interviewed} interviewed`} icon={<Icon name="activity" className="h-5 w-5" />} />
        </div>
        <div className="animate-fade-in-up delay-300">
          <StatCard label="Won leads" value={s.won_leads} sub={`${s.hired} hired`} icon={<Icon name="check" className="h-5 w-5" />} />
        </div>
        <div className="animate-fade-in-up delay-500">
          <StatCard label="Clients" value={s.total_clients} sub={`${s.active_clients} active`} icon={<Icon name="clients" className="h-5 w-5" />} />
        </div>
      </div>

      {/* --------------------------- ask Pratik ---------------------------- */}
      <section className="animate-fade-in-up delay-200">
        <AskPratikCard />
      </section>

      {/* --------------------------- profile / CV --------------------------- */}
      <section className="animate-fade-in-up delay-300 overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-sm">
        <div className="h-24 bg-gradient-to-r from-indigo-600 via-violet-600 to-fuchsia-600" />
        <div className="px-5 pb-5 sm:px-7 sm:pb-7">
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div className="-mt-12 flex items-end gap-4">
              <span className="grid h-24 w-24 place-items-center rounded-2xl border-4 border-white bg-gradient-to-br from-indigo-500 to-fuchsia-500 text-2xl font-extrabold text-white shadow-lg">
                {initials}
              </span>
              <div className="pb-1">
                <h2 className="text-xl font-bold text-slate-900">
                  {profile.name || `@${username}`}
                </h2>
                <p className="text-sm text-indigo-600">{profile.title || "Freelancer"}</p>
              </div>
            </div>
            <div className="flex gap-2">
              {profile.skills.length > 0 && (
                <Link to="/settings">
                  <Button size="sm" variant="secondary">Edit profile</Button>
                </Link>
              )}
              <Button size="sm" icon={<Icon name="mail" className="h-4 w-4" />} onClick={() => notify("Your CV is ready to share — links open in a new tab.")}>
                Share CV
              </Button>
            </div>
          </div>

          {meta.length > 0 && (
            <div className="mt-5 flex flex-wrap gap-2">
              {meta.map((m) => (
                <span
                  key={m.label}
                  className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-slate-50 px-3 py-1 text-xs font-medium text-slate-600"
                >
                  <Icon name={m.icon} className="h-3.5 w-3.5 text-indigo-500" />
                  {m.label}
                </span>
              ))}
            </div>
          )}

          {profile.bio && <p className="mt-4 max-w-3xl text-sm leading-relaxed text-slate-600">{profile.bio}</p>}

          {profile.skills.length > 0 && (
            <div className="mt-5">
              <p className="text-xs font-semibold uppercase tracking-wider text-slate-400">Specialities</p>
              <div className="mt-2 flex flex-wrap gap-2">
                {profile.skills.map((skill, i) => (
                  <Badge key={skill} tone={i === 0 ? "indigo" : statusTone("saved")}>
                    {skill}
                  </Badge>
                ))}
              </div>
            </div>
          )}

          {(profile.education || profile.certifications) && (
            <div className="mt-5 grid gap-4 sm:grid-cols-2">
              {profile.education && (
                <div className="rounded-xl border border-slate-200 bg-slate-50 p-4">
                  <p className="text-xs font-semibold uppercase tracking-wider text-slate-400">Education</p>
                  <p className="mt-1 text-sm font-medium text-slate-800">{profile.education}</p>
                </div>
              )}
              {profile.certifications && (
                <div className="rounded-xl border border-slate-200 bg-slate-50 p-4">
                  <p className="text-xs font-semibold uppercase tracking-wider text-slate-400">Certifications</p>
                  <p className="mt-1 text-sm font-medium text-slate-800">{profile.certifications}</p>
                </div>
              )}
            </div>
          )}

          {socials.length > 0 && (
            <div className="mt-6 border-t border-slate-100 pt-4">
              <p className="text-xs font-semibold uppercase tracking-wider text-slate-400">Connect with me</p>
              <div className="mt-3 flex flex-wrap gap-2">
                {socials.map((link) => (
                  <a
                    key={link.label}
                    href={link.url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex items-center gap-2 rounded-lg border border-slate-200 bg-white px-3 py-2 text-xs font-medium text-slate-700 transition-colors hover:border-indigo-300 hover:bg-indigo-50 hover:text-indigo-700"
                  >
                    <Icon name={link.icon} className="h-4 w-4 text-indigo-500" />
                    {link.label}
                  </a>
                ))}
              </div>
            </div>
          )}

          {profile.skills.length === 0 && (
            <div className="mt-6 rounded-xl border border-dashed border-slate-300 bg-slate-50 p-4">
              <p className="text-sm text-slate-600">
                Add your skills and links to build a CV that gets you noticed — and lets us score leads just for you.
              </p>
              <Link to="/settings" className="mt-2 inline-block text-sm font-semibold text-indigo-600 hover:underline">
                Complete your profile →
              </Link>
            </div>
          )}
        </div>
      </section>

      <div className="grid gap-4 lg:grid-cols-2">
        <section className="animate-fade-in-up delay-300 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
          <h2 className="text-sm font-semibold text-slate-900">Leads by source</h2>
          {s.by_source.length === 0 ? (
            <p className="mt-3 text-sm text-slate-500">No leads yet — run a scrape to populate the pipeline.</p>
          ) : (
            <ul className="mt-4 space-y-3">
              {s.by_source.map((b) => (
                <li key={b.source}>
                  <div className="mb-1 flex items-center justify-between text-sm">
                    <Badge tone={statusTone(b.source)}>{b.source}</Badge>
                    <span className="font-medium text-slate-600">{b.count}</span>
                  </div>
                  <div className="h-2 overflow-hidden rounded-full bg-slate-100">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-indigo-500 to-fuchsia-500"
                      style={{ width: `${(b.count / maxSource) * 100}%` }}
                    />
                  </div>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="animate-fade-in-up delay-500 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
          <h2 className="text-sm font-semibold text-slate-900">Top technologies</h2>
          {s.top_technologies.length === 0 ? (
            <p className="mt-3 text-sm text-slate-500">
              Technologies are tagged when leads are scraped or added.
            </p>
          ) : (
            <ul className="mt-4 space-y-3">
              {s.top_technologies.map((t) => (
                <li key={t.tech}>
                  <div className="mb-1 flex items-center justify-between text-sm">
                    <span className="text-slate-700">{t.tech}</span>
                    <span className="font-medium text-slate-600">{t.count}</span>
                  </div>
                  <div className="h-2 overflow-hidden rounded-full bg-slate-100">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-violet-500 to-fuchsia-500"
                      style={{ width: `${(t.count / maxTech) * 100}%` }}
                    />
                  </div>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>

      {s.total_leads === 0 && (
        <EmptyState
          icon="leads"
          title="Your pipeline is empty"
          hint="Configure keywords in Settings, then run a scrape to pull matching jobs from Upwork, Freelancer and Fiverr."
        />
      )}
    </div>
  );
}