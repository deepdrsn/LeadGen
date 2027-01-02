import { useEffect, useState } from "react";
import { api, auth } from "../api";
import { AUTOMATED_SOURCES, type Profile, type Resume } from "../types";
import Button from "../components/Button";
import Spinner from "../components/Spinner";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";
import Modal from "../components/Modal";

const ALL_SOURCES = AUTOMATED_SOURCES;
const EMPLOYMENT_OPTIONS = [
  { id: "full_time", label: "Full-time" },
  { id: "part_time", label: "Part-time" },
  { id: "internship", label: "Internship" },
  { id: "freelance", label: "Freelance" },
  { id: "entry_level", label: "Entry-level" },
];

export default function Settings() {
  const [keywordsText, setKeywordsText] = useState("");
  const [sources, setSources] = useState<string[]>([...ALL_SOURCES]);
  const [savingKeywords, setSavingKeywords] = useState(false);
  const [savingSources, setSavingSources] = useState(false);
  const { notify } = useToast();

  // Security controls
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [changingPassword, setChangingPassword] = useState(false);
  const [recoveryKey, setRecoveryKey] = useState<string | null>(null);
  const [generatingKey, setGeneratingKey] = useState(false);

  // Resume review modal state
  const [reviewingResume, setReviewingResume] = useState<Resume | null>(null);
  const [reviewSkills, setReviewSkills] = useState("");
  const [reviewEducation, setReviewEducation] = useState("");
  const [reviewExperience, setReviewExperience] = useState("");
  const [reviewCerts, setReviewCerts] = useState("");
  const [reviewProjects, setReviewProjects] = useState("");
  const [reviewSummary, setReviewSummary] = useState("");
  const [savingReview, setSavingReview] = useState(false);
  const [applyingResumeId, setApplyingResumeId] = useState<number | null>(null);

  // Auto-discovery settings
  const [autoEnabled, setAutoEnabled] = useState(false);
  const [autoInterval, setAutoInterval] = useState(30);
  const [autoThreshold, setAutoThreshold] = useState(75);
  const [savingAuto, setSavingAuto] = useState(false);

  const saveKeywords = async () => {
    setSavingKeywords(true);
    try {
      await api.saveKeywords(keywordsText.split(",").map((value) => value.trim()).filter(Boolean));
      notify("Keywords saved");
      setSavingKeywords(false);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to save keywords", "error");
      setSavingKeywords(false);
    }
  };

  const saveSources = async () => {
    setSavingSources(true);
    try {
      await api.saveSources(sources);
      notify("Sources saved");
      setSavingSources(false);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to save sources", "error");
      setSavingSources(false);
    }
  };

  const [profile, setProfile] = useState<Profile | null>(null);
  const [profileDraft, setProfileDraft] = useState<Profile | null>(null);
  const [editProfileOpen, setEditProfileOpen] = useState(false);
  const [savingProfile, setSavingProfile] = useState(false);
  const [loadingProfile, setLoadingProfile] = useState(true);
  const [resumes, setResumes] = useState<Resume[]>([]);
  const [uploadingResume, setUploadingResume] = useState(false);

  useEffect(() => {
    void loadProfile();
    void loadSettings();
    void loadResumes();
  }, []);

  const loadResumes = async () => {
    try {
      setResumes(await api.listResumes());
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load resumes", "error");
    }
  };

  const uploadResume = async (file: File) => {
    setUploadingResume(true);
    try {
      const resume = await api.uploadResume(file);
      setResumes((current) => [resume, ...current]);
      notify("Resume uploaded and extracted for review");
    } catch (e) {
      notify(e instanceof Error ? e.message : "Resume upload failed", "error");
    } finally {
      setUploadingResume(false);
    }
  };

  const loadSettings = async () => {
    try {
      const [keywords, sourceSettings, auto] = await Promise.all([
        api.getKeywords(),
        api.getSources(),
        api.getAutoUpdateSettings(),
      ]);
      setKeywordsText(keywords.keywords.join(", "));
      setSources(sourceSettings.keywords);
      setAutoEnabled(auto.enabled);
      setAutoInterval(auto.interval_mins);
      setAutoThreshold(auto.threshold);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load settings", "error");
    }
  };

  const openResumeReview = (resume: Resume) => {
    const ext = resume.extracted_json;
    setReviewingResume(resume);
    setReviewSkills((ext?.skills ?? []).join(", "));
    setReviewEducation((ext?.education ?? []).join("\n"));
    setReviewExperience((ext?.experience ?? []).join("\n"));
    setReviewCerts((ext?.certifications ?? []).join("\n"));
    setReviewProjects((ext?.projects ?? []).join("\n"));
    setReviewSummary(ext?.summary ?? "");
  };

  const saveResumeReview = async (confirmed: boolean) => {
    if (!reviewingResume) return;
    setSavingReview(true);
    const lines = (raw: string) =>
      raw
        .split(/\r?\n/)
        .map((s) => s.trim())
        .filter(Boolean);
    try {
      const updated = await api.reviewResume(reviewingResume.id, {
        skills: reviewSkills.split(",").map((s) => s.trim()).filter(Boolean),
        education: lines(reviewEducation),
        experience: lines(reviewExperience),
        certifications: lines(reviewCerts),
        projects: lines(reviewProjects),
        summary: reviewSummary,
        confirmed,
      });
      setResumes((current) =>
        current.map((item) => (item.id === updated.id ? updated : item)),
      );
      setReviewingResume(null);
      notify(confirmed ? "Resume extraction confirmed" : "Resume review saved");
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to save resume review", "error");
    } finally {
      setSavingReview(false);
    }
  };

  const applyResume = async (resumeId: number) => {
    setApplyingResumeId(resumeId);
    try {
      const updatedProfile = await api.applyResumeToProfile(resumeId, false);
      setProfile(updatedProfile);
      notify("Extracted resume details merged into your profile");
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to apply resume to profile", "error");
    } finally {
      setApplyingResumeId(null);
    }
  };

  const saveAutoDiscovery = async () => {
    setSavingAuto(true);
    try {
      await api.saveAutoUpdateSettings({
        enabled: autoEnabled,
        interval_mins: autoInterval,
        threshold: autoThreshold,
      });
      notify("Auto-discovery settings saved");
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to save auto-discovery settings", "error");
    } finally {
      setSavingAuto(false);
    }
  };

  const handleChangePassword = async () => {
    if (!currentPassword || newPassword.length < 8) {
      notify("Enter your current password and a new password (8+ chars)", "error");
      return;
    }
    setChangingPassword(true);
    try {
      const result = await api.changePassword(currentPassword, newPassword);
      auth.setToken(result.token);
      setCurrentPassword("");
      setNewPassword("");
      notify("Password updated");
    } catch (e) {
      notify(e instanceof Error ? e.message : "Password update failed", "error");
    } finally {
      setChangingPassword(false);
    }
  };

  const handleGenerateRecoveryKey = async () => {
    setGeneratingKey(true);
    try {
      const res = await api.createRecoveryKey();
      setRecoveryKey(res.recovery_key);
      notify("New single-use recovery key generated");
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to generate recovery key", "error");
    } finally {
      setGeneratingKey(false);
    }
  };

  const loadProfile = async () => {
    setLoadingProfile(true);
    try {
      const p = await api.getProfile();
      setProfile(p);
      setLoadingProfile(false);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load profile", "error");
      setLoadingProfile(false);
    }
  };

  const openProfileEditor = () => {
    if (profile) {
      setProfileDraft({
        ...profile,
        skills: [...(profile.skills ?? [])],
        preferred_categories: [...(profile.preferred_categories ?? [])],
        preferred_employment_types: [...(profile.preferred_employment_types ?? [])],
        preferred_locations: [...(profile.preferred_locations ?? [])],
      });
      setEditProfileOpen(true);
    }
  };

  const saveProfile = async () => {
    if (!profileDraft) return;
    setSavingProfile(true);
    try {
      await api.saveProfile(profileDraft);
      setProfile(profileDraft);
      setEditProfileOpen(false);
      notify("Profile saved");
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to save profile", "error");
    } finally {
      setSavingProfile(false);
    }
  };

  if (loadingProfile && !profile) {
    return (
      <div className="min-h-screen flex items-center justify-center py-24">
        <Spinner className="h-8 w-8" />
        <p className="mt-4 text-slate-500">Loading profile…</p>
      </div>
    );
  }

  return (
    <div className="space-y-5">
      <div className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-description">Manage your profile, resume, discovery keywords, and sources</p>
        </div>
        <Modal
          open={editProfileOpen}
          title="Edit profile"
          onClose={() => setEditProfileOpen(false)}
          footer={
            <>
              <Button variant="secondary" onClick={() => setEditProfileOpen(false)}>Cancel</Button>
              <Button loading={savingProfile} onClick={() => void saveProfile()}>Save profile</Button>
            </>
          }
        >
          {profileDraft && (
            <div className="grid gap-4 sm:grid-cols-2">
              {([
                ["name", "Name"],
                ["title", "Title"],
                ["email", "Email"],
                ["location", "Location"],
                ["rate", "Rate"],
                ["experience", "Experience"],
                ["availability", "Availability"],
                ["portfolio", "Portfolio"],
                ["linkedin", "LinkedIn"],
                ["github", "GitHub"],
                ["upwork", "Upwork"],
                ["fiverr", "Fiverr"],
                ["freelancer", "Freelancer"],
                ["twitter", "Twitter / X"],
                ["website", "Website"],
                ["education", "Education"],
                ["certifications", "Certifications"],
              ] as const).map(([key, label]) => (
                <div key={key}>
                  <label className="block text-sm font-medium text-slate-700" htmlFor={`profile-${key}`}>{label}</label>
                  <input
                    id={`profile-${key}`}
                    value={profileDraft[key] ?? ""}
                    onChange={(e) => setProfileDraft((current) => current ? { ...current, [key]: e.target.value || null } : current)}
                    className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
                  />
                </div>
              ))}
              <div>
                <label className="block text-sm font-medium text-slate-700" htmlFor="profile-remote-pref">
                  Remote preference
                </label>
                <select
                  id="profile-remote-pref"
                  value={profileDraft.remote_preference ?? "any"}
                  onChange={(e) =>
                    setProfileDraft((current) =>
                      current ? { ...current, remote_preference: e.target.value } : current,
                    )
                  }
                  className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none"
                >
                  <option value="any">Any (Remote, Hybrid, or On-site)</option>
                  <option value="remote_only">Remote only</option>
                  <option value="hybrid">Hybrid / Flexible</option>
                  <option value="onsite">On-site</option>
                </select>
              </div>
              <div className="flex items-end pb-2">
                <label className="flex items-center gap-2 text-sm text-slate-700">
                  <input
                    type="checkbox"
                    checked={profileDraft.entry_level_ok}
                    onChange={(e) =>
                      setProfileDraft((current) =>
                        current ? { ...current, entry_level_ok: e.target.checked } : current,
                      )
                    }
                    className="h-4 w-4 rounded border-slate-300"
                  />
                  Open to entry-level &amp; internship roles
                </label>
              </div>
              <div className="sm:col-span-2">
                <label className="block text-sm font-medium text-slate-700" htmlFor="profile-categories">
                  Preferred job categories (comma-separated)
                </label>
                <input
                  id="profile-categories"
                  value={profileDraft.preferred_categories.join(", ")}
                  onChange={(e) =>
                    setProfileDraft((current) =>
                      current
                        ? {
                            ...current,
                            preferred_categories: e.target.value
                              .split(",")
                              .map((s) => s.trim())
                              .filter(Boolean),
                          }
                        : current,
                    )
                  }
                  className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none"
                  placeholder="Full-Stack, Backend, Data Analysis"
                />
              </div>
              <div className="sm:col-span-2">
                <label className="block text-sm font-medium text-slate-700" htmlFor="profile-pref-locations">
                  Preferred locations (comma-separated)
                </label>
                <input
                  id="profile-pref-locations"
                  value={profileDraft.preferred_locations.join(", ")}
                  onChange={(e) =>
                    setProfileDraft((current) =>
                      current
                        ? {
                            ...current,
                            preferred_locations: e.target.value
                              .split(",")
                              .map((s) => s.trim())
                              .filter(Boolean),
                          }
                        : current,
                    )
                  }
                  className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none"
                  placeholder="Kathmandu, Nepal, Remote"
                />
              </div>
              <div className="sm:col-span-2">
                <span className="block text-sm font-medium text-slate-700">
                  Preferred employment types
                </span>
                <div className="mt-1.5 flex flex-wrap gap-2">
                  {EMPLOYMENT_OPTIONS.map((opt) => {
                    const checked = profileDraft.preferred_employment_types.includes(opt.id);
                    return (
                      <label
                        key={opt.id}
                        className={`flex cursor-pointer items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium ${
                          checked
                            ? "border-indigo-500 bg-indigo-50 text-indigo-700"
                            : "border-slate-200 bg-white text-slate-600"
                        }`}
                      >
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={() =>
                            setProfileDraft((current) =>
                              current
                                ? {
                                    ...current,
                                    preferred_employment_types: checked
                                      ? current.preferred_employment_types.filter((t) => t !== opt.id)
                                      : [...current.preferred_employment_types, opt.id],
                                  }
                                : current,
                            )
                          }
                          className="h-3.5 w-3.5"
                        />
                        {opt.label}
                      </label>
                    );
                  })}
                </div>
              </div>
              <div className="sm:col-span-2">
                <label className="block text-sm font-medium text-slate-700" htmlFor="profile-skills">Skills</label>
                <input
                  id="profile-skills"
                  value={profileDraft.skills.join(", ")}
                  onChange={(e) => setProfileDraft((current) => current ? {
                    ...current,
                    skills: e.target.value.split(",").map((skill) => skill.trim()).filter(Boolean),
                  } : current)}
                  className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
                  placeholder="React, TypeScript, Rust"
                />
              </div>
              <div className="sm:col-span-2">
                <label className="block text-sm font-medium text-slate-700" htmlFor="profile-bio">Bio</label>
                <textarea
                  id="profile-bio"
                  rows={3}
                  value={profileDraft.bio ?? ""}
                  onChange={(e) => setProfileDraft((current) => current ? { ...current, bio: e.target.value || null } : current)}
                  className="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
                />
              </div>
            </div>
          )}
        </Modal>
      </div>

      <div className="grid gap-6">
        {/* Profile section */}
        <div>
          <h2 className="mb-3 font-semibold text-slate-900">My Profile & CV</h2>
          {profile ? (
            <div className="rounded-xl bg-white border border-slate-200 p-6">
              <div className="grid grid-cols-2 gap-4 mb-4">
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Name</label>
                  <p className="text-slate-600">{profile.name || "—"}</p>
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Title</label>
                  <p className="text-slate-600">{profile.title || "—"}</p>
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Rate</label>
                  <p className="text-slate-600">{profile.rate || "—"}</p>
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Location</label>
                  <p className="text-slate-600">{profile.location || "—"}</p>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-4">
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Skills</label>
                  <p className="text-slate-500">
                    {profile.skills.length > 0
                      ? profile.skills.slice(0, 8).join(", ") + (profile.skills.length > 8 ? ` +${profile.skills.length - 8} more` : "")
                      : "No skills added"}
                  </p>
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Experience</label>
                  <p className="text-slate-500">{profile.experience || "—"}</p>
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Education</label>
                  <p className="text-slate-500">{profile.education || "—"}</p>
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Preferences</label>
                  <p className="text-slate-500 text-sm">
                    {[
                      profile.remote_preference ? `Remote: ${profile.remote_preference}` : null,
                      profile.preferred_employment_types?.length
                        ? profile.preferred_employment_types.join(", ")
                        : null,
                      profile.preferred_locations?.length
                        ? profile.preferred_locations.join(", ")
                        : null,
                    ]
                      .filter(Boolean)
                      .join(" · ") || "—"}
                  </p>
                </div>
              </div>

              <div className="mt-4">
                <label className="block text-sm font-medium text-slate-700 mb-1">Bio</label>
                <p className="text-slate-500 text-sm">{profile.bio || "—"}</p>
              </div>
            </div>
          ) : (
            <div className="rounded-xl border border-slate-300 bg-white/20 p-6 text-center">
              <Icon name="user" className="h-12 w-12 text-slate-400 mb-4" />
              <h3 className="font-semibold text-slate-700">Add your profile</h3>
              <p className="text-sm text-slate-500">
                Complete your profile with skills, rate, location and bio to enable lead scoring and personalized outreach.
              </p>
            </div>
          )}

          <Button
            variant="secondary"
            size="sm"
            onClick={openProfileEditor}
            disabled={!profile}
          >
            Edit Profile
          </Button>
        </div>

        {/* Resume section */}
        <div>
          <h2 className="mb-3 font-semibold text-slate-900">Resume</h2>
          <div className="rounded-xl bg-white border border-slate-200 p-6">
            <input
              type="file"
              accept=".pdf,.docx,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
              disabled={uploadingResume}
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) void uploadResume(file);
                event.target.value = "";
              }}
              className="block w-full text-sm text-slate-600"
              aria-label="Upload resume"
            />
            {resumes.length === 0 ? (
              <p className="mt-3 text-sm text-slate-500">No resume uploaded.</p>
            ) : (
              <div className="mt-4 space-y-3">
                {resumes.map((resume) => (
                  <div key={resume.id} className="rounded-lg border border-slate-200 p-4">
                    <div className="flex items-center justify-between gap-3">
                      <div>
                        <p className="font-medium text-slate-900">{resume.filename}</p>
                        <p className="text-xs text-slate-500">
                          {Math.ceil(resume.size / 1024)} KB · {resume.status}
                        </p>
                      </div>
                      <div className="flex flex-wrap gap-2">
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() => openResumeReview(resume)}
                        >
                          Review &amp; Edit
                        </Button>
                        <Button
                          variant="primary"
                          size="sm"
                          disabled={
                            resume.status !== "confirmed"
                            || resume.extracted_json?.review_required !== false
                          }
                          loading={applyingResumeId === resume.id}
                          onClick={() => void applyResume(resume.id)}
                        >
                          Merge to Profile
                        </Button>
                        <Button
                          variant="danger"
                          size="sm"
                          onClick={async () => {
                            try {
                              await api.deleteResume(resume.id);
                              setResumes((current) => current.filter((item) => item.id !== resume.id));
                              notify("Resume deleted");
                            } catch (e) {
                              notify(e instanceof Error ? e.message : "Resume delete failed", "error");
                            }
                          }}
                        >
                          Delete
                        </Button>
                      </div>
                    </div>
                    {resume.extracted_json && (
                      <div className="mt-3 text-sm text-slate-600 space-y-1">
                        <p>
                          <span className="font-medium">Extracted skills:</span>{" "}
                          {resume.extracted_json.skills?.join(", ") || "None detected"}
                        </p>
                        {resume.extracted_json.education?.length ? (
                          <p>
                            <span className="font-medium">Education:</span>{" "}
                            {resume.extracted_json.education.join("; ")}
                          </p>
                        ) : null}
                        {resume.extracted_json.projects?.length ? (
                          <p>
                            <span className="font-medium">Projects:</span>{" "}
                            {resume.extracted_json.projects.join("; ")}
                          </p>
                        ) : null}
                        {resume.extracted_json.review_required ? (
                          <p className="text-xs text-amber-700">
                            Pending your review — click Review &amp; Edit to verify before merging into your profile.
                          </p>
                        ) : (
                          <p className="text-xs text-emerald-700">
                            Reviewed and confirmed by you.
                          </p>
                        )}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Keywords section */}
        <div>
          <h2 className="mb-3 font-semibold text-slate-900">Search Keywords</h2>
          <p className="text-sm text-slate-500 mb-3">
            Keywords help match leads with your skills. Use comma-separated terms.
          </p>
          <div>
            <input
              type="text"
              value={keywordsText}
              onChange={(e) => setKeywordsText(e.target.value)}
              placeholder="e.g. react, typescript, javascript, aws, docker"
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:border-green-600 focus:outline-none"
              aria-label="Search keywords"
            />
          </div>
          <div className="mt-3">
            <Button
              variant="green"
              size="sm"
              onClick={saveKeywords}
              disabled={savingKeywords}
            >
              {savingKeywords ? "Saving…" : "Save Keywords"}
            </Button>
          </div>
        </div>

        {/* Sources section */}
        <div>
          <h2 className="mb-3 font-semibold text-slate-900">Job Sources</h2>
          <p className="text-sm text-slate-500 mb-3">
            Select permitted public RSS feeds and APIs. Import other listings by URL.
          </p>
          <div className="grid grid-cols-2 gap-2">
            {ALL_SOURCES.map((source) => (
              <div
                key={source}
                className={`flex items-center gap-2 rounded-lg px-3 py-1.5 text-sm ${
                  sources.includes(source)
                    ? "bg-green-50 text-green-600"
                    : "text-slate-500 hover:bg-slate-100 hover:text-slate-700"
                }`}
              >
                <input
                  type="checkbox"
                  checked={sources.includes(source)}
                  onChange={() =>
                    setSources(
                      sources.includes(source)
                        ? sources.filter((s) => s !== source)
                        : [...sources, source]
                    )
                  }
                  className="rounded border-green-500 w-4 h-4 focus-visible:ring-green-500"
                />
                <span className="font-medium text-slate-700">{source}</span>
              </div>
            ))}
          </div>
          <div className="mt-3">
            <Button
              variant="sunglow"
              size="sm"
              onClick={saveSources}
              disabled={savingSources}
            >
              {savingSources ? "Saving…" : "Save Sources"}
            </Button>
          </div>
        </div>

        {/* Auto-Discovery section */}
        <div className="rounded-xl bg-white border border-slate-200 p-6">
          <h2 className="mb-2 font-semibold text-slate-900">Auto-Discovery &amp; Queue Threshold</h2>
          <p className="text-sm text-slate-500 mb-4">
            Poll only the automated sources selected above, at the interval below. The worker checks settings every 30 seconds; first discovery starts within 30 seconds after enabling. Manual-only sources are not scraped automatically.
          </p>
          <div className="grid gap-4 sm:grid-cols-3">
            <label className="flex items-center gap-2 text-sm text-slate-700">
              <input
                type="checkbox"
                checked={autoEnabled}
                onChange={(e) => setAutoEnabled(e.target.checked)}
                className="h-4 w-4 rounded"
              />
              Enable background discovery
            </label>
            <div>
              <label className="block text-xs font-medium text-slate-600" htmlFor="auto-interval">
                Interval (minutes, min 10)
              </label>
              <input
                id="auto-interval"
                type="number"
                min={10}
                step={1}
                value={autoInterval}
                onChange={(e) => setAutoInterval(Number(e.target.value) || 10)}
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600" htmlFor="auto-threshold">
                Auto-queue score threshold (0–100)
              </label>
              <input
                id="auto-threshold"
                type="number"
                min={0}
                max={100}
                step={1}
                value={autoThreshold}
                onChange={(e) => setAutoThreshold(Number(e.target.value) || 0)}
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
              />
            </div>
          </div>
          <div className="mt-4">
            <Button variant="secondary" size="sm" loading={savingAuto} onClick={() => void saveAutoDiscovery()}>
              Save Auto-Discovery
            </Button>
          </div>
        </div>

        {/* Account Security section */}
        <div className="rounded-xl bg-white border border-slate-200 p-6">
          <h2 className="mb-2 font-semibold text-slate-900">Account Security &amp; Recovery</h2>
          <p className="text-sm text-slate-500 mb-4">
            Update your password or generate a single-use offline recovery key in case you forget your password.
          </p>
          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <label className="block text-sm font-medium text-slate-700" htmlFor="sec-cur-pass">
                Current password
              </label>
              <input
                id="sec-cur-pass"
                type="password"
                value={currentPassword}
                onChange={(e) => setCurrentPassword(e.target.value)}
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-700" htmlFor="sec-new-pass">
                New password (8+ chars)
              </label>
              <input
                id="sec-new-pass"
                type="password"
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
              />
            </div>
          </div>
          <div className="mt-4 flex flex-wrap items-center gap-3">
            <Button variant="secondary" size="sm" loading={changingPassword} onClick={() => void handleChangePassword()}>
              Change Password
            </Button>
            <Button variant="primary" size="sm" loading={generatingKey} onClick={() => void handleGenerateRecoveryKey()}>
              Generate Recovery Key
            </Button>
          </div>
          {recoveryKey && (
            <div className="mt-4 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900">
              <p className="font-medium">Save this single-use recovery key now (shown once):</p>
              <div className="mt-1 flex items-center justify-between gap-2">
                <code className="font-mono font-bold tracking-wider">{recoveryKey}</code>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={async () => {
                    await navigator.clipboard.writeText(recoveryKey);
                    notify("Recovery key copied");
                  }}
                >
                  Copy
                </Button>
              </div>
            </div>
          )}
        </div>
      </div>

      <Modal
        open={Boolean(reviewingResume)}
        title={`Review extracted resume: ${reviewingResume?.filename ?? ""}`}
        onClose={() => setReviewingResume(null)}
        footer={
          <>
            <Button variant="secondary" onClick={() => setReviewingResume(null)}>
              Cancel
            </Button>
            <Button variant="secondary" loading={savingReview} onClick={() => void saveResumeReview(false)}>
              Save Draft
            </Button>
            <Button loading={savingReview} onClick={() => void saveResumeReview(true)}>
              Confirm Extraction
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <div>
            <label className="block text-sm font-medium text-slate-700" htmlFor="rev-skills">
              Skills (comma-separated)
            </label>
            <input
              id="rev-skills"
              value={reviewSkills}
              onChange={(e) => setReviewSkills(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
            />
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-700" htmlFor="rev-summary">
              Summary
            </label>
            <input
              id="rev-summary"
              value={reviewSummary}
              onChange={(e) => setReviewSummary(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
            />
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-700" htmlFor="rev-edu">
              Education (one per line)
            </label>
            <textarea
              id="rev-edu"
              rows={2}
              value={reviewEducation}
              onChange={(e) => setReviewEducation(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
            />
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-700" htmlFor="rev-exp">
              Experience (one per line)
            </label>
            <textarea
              id="rev-exp"
              rows={3}
              value={reviewExperience}
              onChange={(e) => setReviewExperience(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
            />
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-700" htmlFor="rev-proj">
              Projects (one per line)
            </label>
            <textarea
              id="rev-proj"
              rows={2}
              value={reviewProjects}
              onChange={(e) => setReviewProjects(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
            />
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-700" htmlFor="rev-cert">
              Certifications (one per line)
            </label>
            <textarea
              id="rev-cert"
              rows={2}
              value={reviewCerts}
              onChange={(e) => setReviewCerts(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
            />
          </div>
        </div>
      </Modal>
    </div>
  );
}