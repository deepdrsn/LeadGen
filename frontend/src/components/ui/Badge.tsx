import type { ReactNode } from "react";

type BadgeTone = "vividorange" | "frenchroast" | "softbrown" | "orangey-greige";

const badgeColors: Record<BadgeTone, { bg: string; text: string; border: string }> = {
  vividorange: { bg: "#FF5C00", text: "white", border: "#FF5C00" },
  frenchroast: { bg: "#3E2407", text: "#F7F0E8", border: "#3E2407" },
  softbrown: { bg: "#796758", text: "#F7F0E8", border: "#796758" },
  "orangey-greige": { bg: "#F7F0E8", text: "#3E2407", border: "#F7F0E8" },
};

export function Badge({
  tone = "vividorange" as BadgeTone,
  className,
  children,
}: {
  tone?: BadgeTone;
  className?: string;
  children: ReactNode;
}) {
  const color = badgeColors[tone];

  // Use className as additional classes if provided
  const baseClasses = `inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium ` +
    (color.bg ? `bg-${color.bg}` : "") +
    (color.text ? `text-${color.text}` : "") +
    (color.border ? `border-${color.border}` : "") +
    " transition-colors hover:opacity-90";

  return (
    <span className={`${baseClasses} ${className || ""}`}>
      {children}
    </span>
  );
}

/** Map status strings to badge tones using our brand palette */
export function statusTone(status: string): BadgeTone {
  const key = status.toLowerCase();
  const toneMap: Record<string, BadgeTone> = {
    new: "vividorange",
    shortlisted: "frenchroast",
    applied: "softbrown",
    responded: "orangey-greige",
    won: "vividorange",
    lost: "frenchroast",
    archived: "orangey-greige",
    active: "vividorange",
    inactive: "orangey-greige",
    blacklisted: "frenchroast",
    draft: "orangey-greige",
    deployed: "frenchroast",
    funded: "vividorange",
    in_progress: "orangey-greige",
    submitted: "frenchroast",
    completed: "vividorange",
    disputed: "frenchroast",
    refunded: "orangey-greige",
    upwork: "vividorange",
    freelancer: "frenchroast",
    fiverr: "vividorange",
    indeed: "frenchroast",
    remotive: "vividorange",
    weworkremotely: "vividorange",
    remoteok: "frenchroast",
    linkedin: "orangey-greige",
    facebook: "vividorange",
    manual: "orangey-greige",
    saved: "orangey-greige",
    replied: "orangey-greige",
    interviewed: "frenchroast",
    hired: "vividorange",
    offered: "frenchroast",
    rejected: "frenchroast",
    closed: "orangey-greige",
  };
  return toneMap[key] ?? "vividorange";
}

/** Human-readable label for status values */
export function displayLabel(status: string): string {
  const key = status.toLowerCase();
  const labels: Record<string, string> = {
    new: "New",
    shortlisted: "Shortlisted",
    applied: "Applied",
    responded: "Responded",
    won: "Won",
    lost: "Lost",
    archived: "Archived",
    active: "Active",
    inactive: "Inactive",
    blacklisted: "Blacklisted",
    draft: "Draft",
    deployed: "Deployed",
    funded: "Funded",
    in_progress: "In Progress",
    submitted: "Submitted",
    completed: "Completed",
    disputed: "Disputed",
    refunded: "Refunded",
    upwork: "Upwork",
    freelancer: "Freelancer",
    fiverr: "Fiverr",
    indeed: "Indeed",
    remotive: "Remotive",
    weworkremotely: "WeWorkRemotely",
    remoteok: "RemoteOK",
    linkedin: "LinkedIn",
    facebook: "Facebook",
    manual: "Manual",
    saved: "Saved",
    replied: "Replied",
    interviewed: "Interviewed",
    hired: "Hired",
    offered: "Offered",
    rejected: "Rejected",
    closed: "Closed",
  };
  return labels[key] || key.charAt(0).toUpperCase() + key.slice(1);
}