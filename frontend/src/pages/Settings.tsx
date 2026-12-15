import { useEffect, useState } from "react";
import { api } from "../api";
import { SOURCES, type Profile, type Resume } from "../types";
import Button from "../components/Button";
import Spinner from "../components/Spinner";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";

const ALL_SOURCES = SOURCES.filter((s) => s !== "manual");

export default function Settings() {
  const [keywordsText, setKeywordsText] = useState("");
  const [sources, setSources] = useState<string[]>([...ALL_SOURCES]);
  const [savingKeywords, setSavingKeywords] = useState(false);
  const [savingSources, setSavingSources] = useState(false);
  const { notify } = useToast();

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
      const [keywords, sourceSettings] = await Promise.all([
        api.getKeywords(),
        api.getSources(),
      ]);
      setKeywordsText(keywords.keywords.join(", "));
      setSources(sourceSettings.keywords);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Failed to load settings", "error");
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

  if (loadingProfile && !profile) {
    return (
      <div className="min-h-screen flex items-center justify-center py-24">
        <Spinner className="h-8 w-8" />
        <p className="mt-4 text-slate-500">Loading profile…</p>
      </div>
    );
  }

  return (
    <div className="bg-white-lilac min-h-screen p-6 lg:p-8">
      <div className="border-b border-slate-200 bg-white-lilac pb-4">
        <div className="max-w-7xl mx-auto px-6">
          <div className="flex items-center justify-between">
            <h1 className="text-2xl font-bold text-slate-900">
              Settings
            </h1>
            <Button
              variant="gold"
              size="sm"
              onClick={() => navigator.clipboard.readText
                ? navigator.clipboard.readText()
                : alert("Clipboard not available")}
            >
              Copy
            </Button>
          </div>
        </div>
      </div>

      <div className="mt-6 grid gap-6">
        {/* Profile section */}
        <div>
          <h2 className="text-font-bold text-slate-900 mb-3">My Profile & CV</h2>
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
                      ? profile.skills.slice(0, 5).join(", ") + (profile.skills.length > 5 ? ` +${profile.skills.length - 5} more` : "")
                      : "No skills added"}
                  </p>
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-1">Experience</label>
                  <p className="text-slate-500">{profile.experience || "—"}</p>
                </div>
              </div>

              <div>
                <label className="block text-sm font-medium text-slate-700 mb-1">Bio</label>
                <p className="text-slate-500 truncate max-w-xs">{profile.bio || "—"}</p>
              </div>
            </div>
          ) : (
            <div className="rounded-xl border border-slate-300 bg-white/20 p-6 text-center">
              <Icon name="user" className="h-12 w-12 text-slate-400 mb-4" />
              <h3 className="text-font-bold text-slate-600">Add your profile</h3>
              <p className="text-sm text-slate-500">
                Complete your profile with skills, rate, location and bio to enable lead scoring and personalized outreach.
              </p>
            </div>
          )}

          <Button
            variant="sunglow"
            size="sm"
            onClick={() => notify("Profile editing coming soon")}
          >
            Edit Profile
          </Button>
        </div>

        {/* Resume section */}
        <div>
          <h2 className="text-font-bold text-slate-900 mb-3">Resume</h2>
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
                    {resume.extracted_json && (
                      <div className="mt-3 text-sm text-slate-600">
                        <p>
                          <span className="font-medium">Extracted skills:</span>{" "}
                          {resume.extracted_json.skills?.join(", ") || "None detected"}
                        </p>
                        {resume.extracted_json.education?.length ? (
                          <p className="mt-1">
                            <span className="font-medium">Education:</span>{" "}
                            {resume.extracted_json.education.join("; ")}
                          </p>
                        ) : null}
                        {resume.extracted_json.review_required && (
                          <p className="mt-2 text-xs text-amber-700">
                            Review this extraction before using it for recommendations.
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
          <h2 className="text-font-bold text-slate-900 mb-3">Search Keywords</h2>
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
          <h2 className="text-font-bold text-slate-900 mb-3">Job Sources</h2>
          <p className="text-sm text-slate-500 mb-3">
            Select which job sources to use when scraping.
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
      </div>
    </div>
  );
}