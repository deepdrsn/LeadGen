import type { Application, Profile, Stats } from "../types";

export interface PratikContext {
  loaded: boolean;
  stats: Stats;
  profile: Profile;
  keywords: string[];
  sources: string[];
  applications: Application[];
  linkedinConnected: boolean;
}

const count = (n: number) => n.toLocaleString();

function section(title: string, body: string) {
  return `${title}\n${body}`;
}

function skillSummary(profile: Profile): string {
  if (profile.skills.length === 0) {
    return "You haven't added any skills yet — head to Settings → My profile & CV and drop a few in. That's what lets me (and the scorer) work out what you're best at.";
  }
  const top = profile.skills.slice(0, 3).join(", ");
  const rest = profile.skills.length > 3 ? ` (plus ${count(profile.skills.length - 3)} more)` : "";
  return `Your top skills are ${top}${rest}. ${
    profile.title ? `Your headline is "${profile.title}", so that's what I pitch you as.` : "Add a title in Settings and I'll use it as your headline."
  }`;
}

function leadHealth(stats: Stats): string {
  const newish = stats.new_leads;
  const total = stats.total_leads;
  if (total === 0) {
    return `You have ${count(total)} leads right now, so there's nothing to score yet. Kick things off by running a scrape or importing a job URL on the Leads page.`;
  }
  return `You've got ${count(total)} leads in total, ${count(newish)} of them still fresh. ${
    stats.applied_leads > 0 ? `${count(stats.applied_leads)} have moved past application.` : "None applied yet — pick your strongest fit and fire off outreach."
  }`;
}

export function askPratik(question: string, ctx: PratikContext): string {
  const q = question.toLowerCase().trim();

  if (!ctx.loaded) {
    return "I couldn't reach your data just now (the backend may be off). Try again in a moment — meanwhile, ask me anything about how the app works.";
  }

  // Greetings
  if (/^(hi|hii+|hello|hey|yo|namaste|hola|sup)\b/.test(q)) {
    return `Hey there! 👋 I'm Pratik, your freelance sidekick. I can tell you about your leads, scraping, applications, escrow, your profile — pretty much anything happening in here. What are we working on today?`;
  }

  if (/who are you|what are you|your name|are you a bot|are you ai/.test(q)) {
    return `I'm Pratik — the little AI that lives inside LeadGen. I read your live data (leads, profile, applications, keywords) so I can answer real questions, not just canned lines. I work fully offline too, so no API keys or data leaving your machine.`;
  }

  // Capabilities / help
  if (/what can you do|how can you help|help me|features|what do you do|how do you use|guide|tutorial|getting started|started/.test(q)) {
    return section(
      "Here's what I'm good at:",
      `• Leads — how many you have, what's fresh, what fits your skills\n• Scraping — how to pull new gigs from Indeed, Remotive, etc.\n• Applications — your pipeline from saved → hired\n• Escrow — explain the contract flow and payments\n• Profile & CV — your skills, links, and how scoring works\n\nTry one of the quick questions below, or just ask in plain English.`,
    );
  }

  // Scrape / find leads
  if (/(scrape|find .*(lead|job|gig)|get .*(lead|job|gig)|pull .*(lead|job|gig)|new (lead|job|gig)|sources|where do leads)/.test(q)) {
    const kw = ctx.keywords.length ? ctx.keywords.slice(0, 5).join(", ") : "none set yet";
    const srcTxt =
      ctx.sources.length === 0
        ? "your sources are unset"
        : `you're pulling from: ${ctx.sources.slice(0, 5).join(", ")}${ctx.sources.length > 5 ? "…" : ""}`;
    return section(
      "Finding leads — quick rundown:",
      `1. Set keywords in Settings (right now: ${kw})\n2. Make sure ${srcTxt}\n3. Hit "Run scrape" on the dashboard or Leads page — results land in your pipeline, scored against your profile.\n\nTip: Indeed, Remotive and WeWorkRemotely are the reliable ones. Upwork/Fiverr/Freelancer block bots, so use "Import URL" for those.`,
    );
  }

  // Lead stats
  if (/(how many (leads|gigs|jobs)|lead count|stats|total leads|new leads|pipeline|how.*i doing)/.test(q)) {
    return section(
      "Your numbers, live:",
      `📥 ${count(ctx.stats.total_leads)} total leads (${count(ctx.stats.new_leads)} new · ${count(ctx.stats.applied_leads)} applied · ${count(ctx.stats.won_leads)} won)\n📝 ${count(ctx.stats.total_applications)} applications (${count(ctx.stats.interviewed)} interviewed · ${count(ctx.stats.hired)} hired)\n🤝 ${count(ctx.stats.total_clients)} clients (${count(ctx.stats.active_clients)} active)\n\n${leadHealth(ctx.stats)}`,
    );
  }

  // Profile / CV / skills
  if (/(profile|cv|resume|skill|specialit|specialty|about me|what.*good at|best at)/.test(q)) {
    const name = ctx.profile.name || "there";
    return section(
      `About ${name}:`,
      `${skillSummary(ctx.profile)}\n\n${ctx.profile.rate ? `You charge ${ctx.profile.rate}.` : "You haven't set a rate yet — worth doing in Settings."} ${
        ctx.profile.location ? `You're based in ${ctx.profile.location}.` : ""
      }\n\nWant your full CV? The homepage shows it, and you can edit everything under Settings → My profile & CV.`,
    );
  }

  // Social links
  if (/(social|link(ed)?in|upwork|fiverr|freelancer|twitter|github|portfolio)/.test(q) && !/code|github.*issue/.test(q)) {
    const set = [ctx.profile.linkedin && "LinkedIn", ctx.profile.upwork && "Upwork", ctx.profile.fiverr && "Fiverr", ctx.profile.github && "GitHub", ctx.profile.website && "Website"].filter(Boolean);
    if (set.length === 0) {
      return `You haven't saved any social profiles yet. Add your LinkedIn, Upwork, Fiverr, GitHub and more under Settings → My profile & CV — they show up as "Connect with me" buttons on your homepage CV.`;
    }
    return `You've linked: ${set.join(", ")}. They appear as bright "Connect with me" buttons on your homepage CV so clients can find you. Add or tweak them anytime in Settings → My profile & CV.`;
  }

  // Applications
  if (/(application|applied|interview|offer|follow up|candidate|pipeline.*job)/.test(q)) {
    const total = ctx.applications.length;
    const applied = ctx.applications.filter((a) => a.status === "applied").length;
    const tried = ctx.applications.filter((a) => ["interviewed", "offered", "hired"].includes(a.status)).length;
    if (total === 0) {
      return `You have ${count(total)} applications tracked so far. On the Leads page, hit "Track application" on any lead to start one — then watch it move saved → applied → replied → interviewed → offered → hired.`;
    }
    return section(
      `Applications: ${count(total)} tracked (${count(applied)} mid-flight, ${count(tried)} advanced):`,
      `You can log follow-ups, set next steps and move stages from the Applications page. The dashboard also flags ones that are due for a nudge.`,
    );
  }

  // Clients
  if (/(client|convert)/.test(q)) {
    return `You have ${count(ctx.stats.total_clients)} clients, ${count(ctx.stats.active_clients)} active. Convert a won lead with "Convert to client" on the Leads page — then you can attach contracts and escrow to close the deal.`;
  }

  // Escrow / contracts / payment
  if (/(escrow|contract|payment|get paid|wallet|pay(ment)?|crypto|on.?chain|blockchain)/.test(q)) {
    return section(
      "Escrow, in plain words:",
      `A contract is funded on-chain, then the freelancer starts work, submits, and the client approves to release payment. Either side can dispute, and either party can refund/cancel before work starts. A mediator can also split funds 50/50.\n\nYou've got ${count(ctx.stats.total_contracts)} on record. Connect a wallet on the left sidebar to deploy a real one.`,
    );
  }

  // Checklist / scoring / improve
  if (/(improve|better|increase|raise|score|fit|rescore|rank)/.test(q)) {
    return section(
      "Want more/better fits? A few levers:",
      `• Add the exact skills clients search for in your profile — scoring keys off those.\n• Keep keywords tight; too many dilutes the signal.\n• Rescore leads from the Leads page after editing your profile.\n• Apply fast — recency gives you a small boost in scoring.\n\n${leadHealth(ctx.stats)}`,
    );
  }

  // LinkedIn connection
  if (/linkedin/.test(q)) {
    return ctx.linkedinConnected
      ? `You're connected to LinkedIn (official OAuth) — that's set up for research and outreach. Your profile link is ${
          ctx.profile.linkedin ? `saved as ${ctx.profile.linkedin}` : "not saved yet (Settings → My profile & CV)"
        }.`
      : `You're not connected to LinkedIn yet. In Settings → LinkedIn connection, paste your OAuth app's Client ID + Secret, save, then hit "Continue with LinkedIn". Official OAuth means no password scraping — fully legit.`;
  }

  // Can't do / fallback
  return section(
    "Hmm, that one's outside my wheelhouse — but I can help with:",
    `• "How many leads do I have?"\n• "How do I find leads?"\n• "What are my best skills?"\n• "How does escrow work?"\n• "How do I improve my scores?"\n\nType one of those, or rephrase — I read this stuff pretty well.`,
  );
}

export const SUGGESTED_QUESTIONS = [
  "How do I find more leads?",
  "How many leads do I have?",
  "What are my best skills?",
  "How does escrow work?",
  "How can I improve my fit scores?",
];