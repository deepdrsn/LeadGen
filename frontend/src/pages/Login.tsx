import { useState, type FormEvent } from "react";
import { api, auth } from "../api";
import Button from "../components/Button";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toast";

type Mode = "login" | "register" | "recover";
type Field = "username" | "password" | "confirm" | "recoveryKey";
type FieldErrors = Partial<Record<Field, string>>;

function validUsername(name: string): string | undefined {
  if (!name) return "Username is required";
  if (name.length < 3 || name.length > 64) return "Username must be 3-64 characters";
  if (!/^[A-Za-z0-9._-]+$/.test(name))
    return "Usernames can only contain letters, digits, _ - .";
  return undefined;
}

const FEATURES = [
  { icon: "leads", title: "Leads that actually fit", desc: "Scored against your skills, so the good ones float to the top." },
  { icon: "send", title: "One-click outreach", desc: "Personalised proposals, LinkedIn messages and emails." },
  { icon: "activity", title: "Application pipeline", desc: "Track saved → applied → hired in one board." },
  { icon: "fileText", title: "Resume & skill insights", desc: "Review your experience and spot skills to build." },
] as const;

const FLOATING_CHIPS = [
  { icon: "leads", label: "38 new leads", tone: "from-indigo-500/20 text-indigo-300" },
  { icon: "briefcase", label: "3 interviews", tone: "from-emerald-500/20 text-emerald-300" },
];

export default function Login({ onSuccess }: { onSuccess?: (username: string, role?: string) => void }) {
  const [mode, setMode] = useState<Mode>("login");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [recoveryKey, setRecoveryKey] = useState("");
  const [errors, setErrors] = useState<FieldErrors>({});
  const [busy, setBusy] = useState(false);
  const [showPassword, setShowPassword] = useState(false);
  const { notify } = useToast();

  const switchMode = (next: Mode) => {
    setMode(next);
    setConfirm("");
    setRecoveryKey("");
    setErrors({});
  };

  const fieldError = (field: Field): string | undefined => {
    if (field === "username") return validUsername(username.trim());
    if (field === "recoveryKey") {
      if (mode === "recover" && !recoveryKey.trim()) return "Recovery key is required";
      return undefined;
    }
    if (field === "password") {
      if (!password) return "Password is required";
      if ((mode === "register" || mode === "recover") && password.length < 8)
        return "Password must be at least 8 characters";
      if ((mode === "register" || mode === "recover") && password.length > 128)
        return "Password must be at most 128 characters";
      return undefined;
    }
    if (mode === "register") {
      if (!confirm) return "Confirm your password";
      if (confirm !== password) return "Passwords do not match";
    }
    return undefined;
  };

  const invalidate = (field: Field) =>
    setErrors((prev) => ({ ...prev, [field]: fieldError(field) }));

  const clearError = (field: Field) =>
    setErrors((prev) => ({ ...prev, [field]: undefined }));

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const errs: FieldErrors = {
      username: fieldError("username"),
      password: fieldError("password"),
      confirm: fieldError("confirm"),
      recoveryKey: fieldError("recoveryKey"),
    };
    setErrors(errs);
    if (Object.values(errs).some(Boolean)) return;

    setBusy(true);
    try {
      const res =
        mode === "login"
          ? await api.login(username.trim(), password)
          : mode === "register"
            ? await api.register(username.trim(), password)
            : await api.recoverPassword(username.trim(), recoveryKey.trim(), password);
      auth.setToken(res.token);
      if (mode === "recover") notify("Password reset successful");
      if (res.role) onSuccess?.(res.username, res.role);
      else onSuccess?.(res.username);
    } catch (e) {
      notify(e instanceof Error ? e.message : "Something went wrong", "error");
    } finally {
      setBusy(false);
    }
  };

  const inputIcon = "pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-slate-500";
  const inputCls = (invalid: boolean) =>
    `w-full rounded-xl border bg-white/[0.06] py-2.5 pl-10 pr-4 text-sm text-white placeholder:text-slate-500 backdrop-blur transition focus:outline-none focus:ring-2 ${
      invalid
        ? "border-rose-500/60 focus:border-rose-400 focus:ring-rose-500/30"
        : "border-white/10 focus:border-indigo-400 focus:ring-indigo-500/30"
    }`;
  const label = "mb-1.5 block text-sm font-medium text-slate-300";
  const errorCls = "mt-1.5 text-xs text-rose-400";

  const fieldProps = (field: Field) => {
    const id = `login-${field}`;
    return {
      id,
      "aria-invalid": !!errors[field] || undefined,
      "aria-describedby": errors[field] ? `${id}-error` : undefined,
    };
  };

  return (
    <div className="relative min-h-screen overflow-hidden bg-slate-950">
      <div className="absolute inset-0 bg-gradient-to-br from-slate-950 via-indigo-950/40 to-fuchsia-950/30" />
      <div className="blob left-[8%] top-[12%] h-96 w-96 bg-indigo-600" />
      <div className="blob right-[10%] top-[6%] h-80 w-80 bg-fuchsia-600" style={{ animationDelay: "1.5s" }} />
      <div className="blob bottom-[4%] left-[35%] h-80 w-80 bg-violet-600" style={{ animationDelay: "3s" }} />

      <div className="relative z-10 mx-auto grid min-h-screen w-full max-w-6xl items-center gap-10 px-5 py-10 lg:grid-cols-2 lg:gap-16 lg:px-10">
        <section className="hidden lg:block animate-fade-in-up">
          <span className="inline-flex items-center gap-2 rounded-full border border-indigo-400/30 bg-indigo-500/10 px-3 py-1 text-xs font-medium text-indigo-300">
            <Icon name="sparkles" className="h-3.5 w-3.5" />
            Your opportunity command center
          </span>
          <h1 className="mt-6 text-5xl font-extrabold leading-tight text-white">
            Find work.<br />
            Show your fit.<br />
            <span className="text-gradient">Track progress.</span>
          </h1>
          <p className="mt-5 max-w-md text-lg text-slate-400">
            Discover relevant opportunities, tailor your outreach, and manage applications from one dashboard.
          </p>

          <ul className="mt-9 space-y-4">
            {FEATURES.map((f) => (
              <li key={f.title} className="flex items-start gap-3">
                <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl border border-white/10 bg-white/[0.06] text-indigo-300">
                  <Icon name={f.icon} className="h-5 w-5" />
                </span>
                <div>
                  <p className="text-sm font-semibold text-white">{f.title}</p>
                  <p className="text-sm text-slate-400">{f.desc}</p>
                </div>
              </li>
            ))}
          </ul>

          <div className="relative mt-10 flex gap-4">
            {FLOATING_CHIPS.map((c, i) => (
              <div
                key={c.label}
                className={`animate-fade-in-up delay-${(i + 1) * 100} inline-flex items-center gap-2 rounded-2xl border border-white/10 bg-gradient-to-br ${c.tone} px-4 py-3 backdrop-blur`}
              >
                <Icon name={c.icon} className="h-4 w-4" />
                <span className="text-xs font-medium">{c.label}</span>
              </div>
            ))}
          </div>
        </section>

        <section className="animate-pop-in">
          <div className="mx-auto w-full max-w-md rounded-3xl border border-white/10 bg-white/[0.05] p-7 shadow-2xl shadow-indigo-950/40 backdrop-blur-xl sm:p-9">
            <div className="mb-7 text-center">
              <div className="mx-auto mb-4 grid h-14 w-14 place-items-center rounded-2xl bg-gradient-to-br from-indigo-500 via-violet-500 to-fuchsia-500 shadow-lg shadow-indigo-500/40">
                <Icon name="briefcase" className="h-7 w-7 text-white" />
              </div>
              <h2 className="text-2xl font-bold text-white">
                {mode === "login"
                  ? "Welcome back"
                  : mode === "register"
                    ? "Let's set you up"
                    : "Recover access"}
              </h2>
              <p className="mt-1 text-sm text-slate-400">
                {mode === "login"
                  ? "Log in to pick up where you left off"
                  : mode === "register"
                    ? "Create an account — your data stays private to you"
                    : "Reset your password using your saved single-use recovery key"}
              </p>
            </div>

            <div className="mb-6 grid grid-cols-2 gap-1 rounded-xl border border-white/10 bg-slate-900/60 p-1">
              {(
                [
                  { key: "login", label: "Sign in" },
                  { key: "register", label: "Sign up" },
                ] as const
              ).map((tab) => (
                <button
                  key={tab.key}
                  type="button"
                  onClick={() => switchMode(tab.key)}
                  className={`rounded-lg py-2 text-sm font-semibold transition-all ${
                    mode === tab.key
                      ? "bg-gradient-to-r from-indigo-500 to-violet-500 text-white shadow"
                      : "text-slate-400 hover:text-white"
                  }`}
                >
                  {tab.label}
                </button>
              ))}
            </div>

            <form className="space-y-4" noValidate onSubmit={submit}>
              {mode === "register" && (
                <p className="animate-fade-in rounded-xl border border-indigo-400/20 bg-indigo-500/10 p-3 text-xs leading-relaxed text-indigo-200">
                  Each account gets its own isolated workspace — leads, profile, applications and settings belong only to you.
                </p>
              )}

              <div>
                <label className={label} htmlFor="login-username">
                  Username
                </label>
                <div className="relative">
                  <input
                    {...fieldProps("username")}
                    type="text"
                    autoComplete="username"
                    value={username}
                    onChange={(e) => {
                      setUsername(e.target.value);
                      clearError("username");
                    }}
                    onBlur={() => invalidate("username")}
                    autoFocus
                    className={inputCls(!!errors.username)}
                    placeholder="yourname"
                  />
                  <Icon name="user" className={`${inputIcon} h-4 w-4`} />
                </div>
                {errors.username && (
                  <p id="login-username-error" role="alert" className={errorCls}>
                    {errors.username}
                  </p>
                )}
              </div>

              {mode === "recover" && (
                <div>
                  <label className={label} htmlFor="login-recoveryKey">
                    Recovery key
                  </label>
                  <div className="relative">
                    <input
                      {...fieldProps("recoveryKey")}
                      type="text"
                      value={recoveryKey}
                      onChange={(e) => {
                        setRecoveryKey(e.target.value);
                        clearError("recoveryKey");
                      }}
                      onBlur={() => invalidate("recoveryKey")}
                      className={inputCls(!!errors.recoveryKey)}
                      placeholder="LG-XXXX-XXXX-XXXX"
                    />
                    <Icon name="lock" className={`${inputIcon} h-4 w-4`} />
                  </div>
                  {errors.recoveryKey && (
                    <p id="login-recoveryKey-error" role="alert" className={errorCls}>
                      {errors.recoveryKey}
                    </p>
                  )}
                </div>
              )}

              <div>
                <label className={label} htmlFor="login-password">
                  {mode === "recover" ? "New password" : "Password"}
                </label>
                <div className="relative">
                  <input
                    {...fieldProps("password")}
                    type={showPassword ? "text" : "password"}
                    autoComplete={mode === "login" ? "current-password" : "new-password"}
                    value={password}
                    onChange={(e) => {
                      setPassword(e.target.value);
                      clearError("password");
                      if (mode === "register") clearError("confirm");
                    }}
                    onBlur={() => invalidate("password")}
                    className={inputCls(!!errors.password)}
                    placeholder="••••••••"
                  />
                  <Icon name="lock" className={`${inputIcon} h-4 w-4`} />
                  <button
                    type="button"
                    onClick={() => setShowPassword((v) => !v)}
                    aria-label={showPassword ? "Hide password" : "Show password"}
                    className="absolute right-3 top-1/2 -translate-y-1/2 text-slate-500 transition-colors hover:text-slate-300 focus-visible:outline-none"
                  >
                    {showPassword ? (
                      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={2}>
                        <path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94" />
                        <path d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19" />
                        <path d="M14.12 14.12a3 3 0 1 1-4.24-4.24" />
                        <path d="m1 1 22 22" />
                      </svg>
                    ) : (
                      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={2}>
                        <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                        <circle cx="12" cy="12" r="3" />
                      </svg>
                    )}
                  </button>
                </div>
                {errors.password && (
                  <p id="login-password-error" role="alert" className={errorCls}>
                    {errors.password}
                  </p>
                )}
              </div>

              {mode === "register" && (
                <div>
                  <label className={label} htmlFor="login-confirm">
                    Confirm password
                  </label>
                  <div className="relative">
                    <input
                      {...fieldProps("confirm")}
                      type={showPassword ? "text" : "password"}
                      autoComplete="new-password"
                      value={confirm}
                      onChange={(e) => {
                        setConfirm(e.target.value);
                        clearError("confirm");
                      }}
                      onBlur={() => invalidate("confirm")}
                      className={inputCls(!!errors.confirm)}
                      placeholder="••••••••"
                    />
                    <Icon name="lock" className={`${inputIcon} h-4 w-4`} />
                  </div>
                  {errors.confirm && (
                    <p id="login-confirm-error" role="alert" className={errorCls}>
                      {errors.confirm}
                    </p>
                  )}
                </div>
              )}

              <Button
                className="w-full rounded-xl! bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 py-2.5! text-sm font-semibold shadow-lg shadow-indigo-500/30 transition-all hover:shadow-fuchsia-500/40 hover:brightness-110"
                loading={busy}
                type="submit"
              >
                {mode === "register"
                  ? "Create account"
                  : mode === "recover"
                    ? "Reset password"
                    : "Log in"}
              </Button>

              <p className="pt-2 text-center text-xs text-slate-400">
                {mode === "login" ? (
                  <>
                    New here?{" "}
                    <button
                      type="button"
                      onClick={() => switchMode("register")}
                      className="font-medium text-indigo-300 hover:text-indigo-200 hover:underline"
                    >
                      Create an account
                    </button>
                    {" · "}
                    <button
                      type="button"
                      onClick={() => switchMode("recover")}
                      className="font-medium text-indigo-300 hover:text-indigo-200 hover:underline"
                    >
                      Forgot password?
                    </button>
                  </>
                ) : (
                  <>
                    Already have an account?{" "}
                    <button
                      type="button"
                      onClick={() => switchMode("login")}
                      className="font-medium text-indigo-300 hover:text-indigo-200 hover:underline"
                    >
                      Log in
                    </button>
                  </>
                )}
              </p>
            </form>
          </div>
        </section>
      </div>
    </div>
  );
}