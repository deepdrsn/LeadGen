import { useEffect } from "react";
import { Icon } from "./Icon";

const GREETINGS = ["Welcome back", "Good to see you", "Nice to have you here"];

export default function WelcomeOverlay({
  username,
  onDone,
}: {
  username: string;
  onDone: () => void;
}) {
  const greeting = GREETINGS[Math.min(GREETINGS.length - 1, username.length % GREETINGS.length)];

  useEffect(() => {
    const t = window.setTimeout(onDone, 2400);
    return () => window.clearTimeout(t);
  }, [onDone]);

  return (
    <div className="fixed inset-0 z-[100] grid place-items-center overflow-hidden bg-slate-950">
      <div className="blob left-1/4 top-1/4 h-72 w-72 bg-indigo-600" />
      <div className="blob right-1/4 bottom-1/4 h-72 w-72 bg-fuchsia-600" style={{ animationDelay: "2s" }} />
      <div className="absolute inset-0 grid place-items-center px-6">
        <div className="flex flex-col items-center text-center animate-pop-in">
          <div className="relative mb-8">
            <span className="welcome-ring absolute inset-0 border-2 border-indigo-400" />
            <span
              className="welcome-ring absolute inset-0 border-2 border-fuchsia-400"
              style={{ animationDelay: "0.35s" }}
            />
            <div className="relative grid h-24 w-24 place-items-center rounded-3xl bg-gradient-to-br from-indigo-500 via-violet-500 to-fuchsia-500 shadow-2xl shadow-indigo-500/40">
              <Icon name="sparkles" className="h-10 w-10 text-white" />
            </div>
          </div>
          <p className="text-sm uppercase tracking-widest text-slate-400">{greeting}</p>
          <h1 className="mt-2 text-4xl font-extrabold sm:text-5xl">
            <span className="text-gradient">@{username}</span>
          </h1>
          <div className="mt-5 flex items-center gap-2 text-sm text-slate-400">
            <span className="grid h-5 w-5 place-items-center rounded-full bg-emerald-500/20 text-emerald-400">
              <Icon name="check" className="h-3 w-3" />
            </span>
            Signed in
          </div>
          <div className="mt-10 h-1 w-56 overflow-hidden rounded-full bg-slate-800">
            <div className="shimmer h-full w-full" />
          </div>
          <p className="mt-3 text-xs text-slate-500">Preparing your dashboard…</p>
        </div>
      </div>
    </div>
  );
}