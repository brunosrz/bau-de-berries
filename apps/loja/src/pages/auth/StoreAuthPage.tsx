import { useEffect, useMemo, useState } from "react";
import { Eye, EyeOff } from "lucide-react";
import {
  ApiError,
  loginEmailAccount,
  registerEmailAccount,
} from "@baudeberries/api-client/graphql";
import { m } from "../../paraglide/messages.js";
import { localizeHref } from "../../paraglide/runtime.js";
import { Link, useLocation, useNavigate } from "../../router/compat.js";
import { useAuth } from "../../hooks/useAuth.js";
import { normalizeStoreReturnTarget } from "../../lib/account-url.js";

type AuthMode = "login" | "register";

const TERMS_VERSION = "2026-12-08";
const RETURN_TARGET_KEY = "baudeberries-store-auth-return";

export default function StoreAuthPage({ mode }: { mode: AuthMode }) {
  const isRegister = mode === "register";
  const capacitorApp = import.meta.env.VITE_CAPACITOR_APP === "store";
  const location = useLocation();
  const navigate = useNavigate();
  const { currentUser, isAuthenticated, isLoading, refreshCurrentUser } = useAuth();
  const [origin, setOrigin] = useState("");
  const [returnTo, setReturnTo] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [showConfirmation, setShowConfirmation] = useState(false);
  const [ageConfirmed, setAgeConfirmed] = useState(false);
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [registrationSent, setRegistrationSent] = useState(false);

  useEffect(() => {
    setOrigin(window.location.origin);
    const requested = new URLSearchParams(window.location.search).get("returnTo");
    const target = requested
      ? normalizeStoreReturnTarget(requested, window.location.origin)
      : readSavedReturnTarget(window.location.origin);
    setReturnTo(target);
    if (requested) saveReturnTarget(target);
    if (new URLSearchParams(window.location.search).get("auth") === "failed") {
      setError(m.account_oauth_failed());
    }
  }, []);

  useEffect(() => {
    if (!isLoading && isAuthenticated && currentUser) {
      clearSavedReturnTarget();
      navigate(destinationFor(returnTo), { replace: true });
    }
  }, [currentUser, isAuthenticated, isLoading, navigate, returnTo]);

  const providerUrls = useMemo(() => {
    if (!origin || (isRegister && (!ageConfirmed || !termsAccepted))) return null;
    const apiUrl = new URL(import.meta.env.VITE_API_URL ?? "http://localhost:8787/graphql");
    const apiPrefix = apiUrl.pathname.replace(/\/$/, "").replace(/\/graphql$/, "");
    const params = new URLSearchParams({
      returnTo: capacitorApp ? "https://loja.baudeberries.com" : origin,
      returnPath: localizeHref(isRegister ? "/register" : "/login"),
    });
    if (capacitorApp) params.set("mobileApp", "store");
    if (isRegister) {
      params.set("ageConfirmed", "1");
      params.set("termsVersion", TERMS_VERSION);
    }
    return {
      google: `${apiUrl.origin}${apiPrefix}/auth/google/start?${params}`,
      github: `${apiUrl.origin}${apiPrefix}/auth/github/start?${params}`,
    };
  }, [ageConfirmed, capacitorApp, isRegister, origin, termsAccepted]);

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    setRegistrationSent(false);
    const data = new FormData(event.currentTarget);
    const email = String(data.get("email") ?? "").trim();
    const password = String(data.get("password") ?? "");

    if (isRegister) {
      if (!ageConfirmed) {
        setError(m.social_age_required());
        return;
      }
      if (!termsAccepted) {
        setError(m.social_email_terms_required());
        return;
      }
      if (password !== String(data.get("passwordConfirmation") ?? "")) {
        setError(m.social_password_confirmation_error());
        return;
      }
    }

    setIsSubmitting(true);
    try {
      if (isRegister) {
        await registerEmailAccount({
          email,
          password,
          displayName: String(data.get("displayName") ?? "").trim(),
          ageConfirmed: true,
          termsAccepted: true,
          termsVersion: TERMS_VERSION,
          confirmationSubject: m.social_email_confirmation_subject(),
          confirmationBody: m.social_email_confirmation_body({
            verificationUrl: "{verificationUrl}",
          }),
          ...(capacitorApp
            ? {
                mobileApp: "store" as const,
                returnTo: "https://loja.baudeberries.com",
              }
            : {}),
        });
        setRegistrationSent(true);
      } else {
        await loginEmailAccount({ email, password });
        await refreshCurrentUser();
        clearSavedReturnTarget();
        navigate(destinationFor(returnTo), { replace: true });
      }
    } catch (cause) {
      setError(authErrorMessage(cause));
    } finally {
      setIsSubmitting(false);
    }
  }

  const termsUrl = `${import.meta.env.VITE_ACCOUNT_APP_ORIGIN || "https://www.baudeberries.com"}/terms`;
  const privacyUrl = `${import.meta.env.VITE_ACCOUNT_APP_ORIGIN || "https://www.baudeberries.com"}/privacy`;
  const authStatus = location.search.get("auth");

  return (
    <main className="auth-page">
      <aside className="auth-stage" aria-label={m.store_auth_stage_headline()}>
        <div className="auth-stage-posters" aria-hidden="true">
          {Array.from({ length: 12 }, (_, index) => (
            <div key={index} className={`auth-poster ${index % 5 === 2 ? "lit" : ""}`} />
          ))}
        </div>
        <div className="auth-stage-content">
          <span className="auth-brand">
            Baú<span className="accent"> de Berries</span>
          </span>
        </div>
        <div className="auth-stage-copy">
          <h2 className="auth-stage-headline">{m.store_auth_stage_headline()}</h2>
          <p className="auth-stage-sub">{m.store_auth_stage_description()}</p>
        </div>
      </aside>

      <section className="auth-panel">
        <div className="auth-card">
          <span className="auth-card-brand">
            Baú<span className="accent"> de Berries</span>
          </span>
          <p className="auth-kicker">{m.account_auth_kicker()}</p>
          <h1 className="auth-heading">
            {isRegister ? m.account_register_title() : m.store_auth_welcome()}
          </h1>
          <p className="auth-subtitle">
            {isRegister ? m.account_register_description() : m.account_login_description()}
          </p>

          {authStatus === "failed" ? (
            <p className="auth-error" role="alert">
              {m.account_oauth_failed()}
            </p>
          ) : null}

          {isRegister ? (
            <div className="auth-consents">
              <label>
                <input
                  type="checkbox"
                  checked={ageConfirmed}
                  onChange={(event) => setAgeConfirmed(event.currentTarget.checked)}
                />
                <span>{m.social_age_confirmation()}</span>
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={termsAccepted}
                  onChange={(event) => setTermsAccepted(event.currentTarget.checked)}
                />
                <span>
                  {m.social_terms_acceptance_prefix()} <a href={termsUrl}>{m.terms_page_title()}</a>
                  {m.social_terms_acceptance_middle()}{" "}
                  <a href={privacyUrl}>{m.privacy_page_title()}</a>.
                </span>
              </label>
            </div>
          ) : null}

          <div className="auth-providers">
            <a
              className="btn-primary"
              href={providerUrls?.google}
              aria-disabled={!providerUrls}
              tabIndex={providerUrls ? undefined : -1}
              onClick={(event) => {
                if (!providerUrls) event.preventDefault();
              }}
            >
              {isRegister ? m.social_register_with_google() : m.social_login_with_google()}
            </a>
            <a
              className="btn-outline"
              href={providerUrls?.github}
              aria-disabled={!providerUrls}
              tabIndex={providerUrls ? undefined : -1}
              onClick={(event) => {
                if (!providerUrls) event.preventDefault();
              }}
            >
              {isRegister ? m.social_register_with_github() : m.social_login_with_github()}
            </a>
          </div>

          <form className="auth-form" onSubmit={(event) => void submit(event)}>
            {isRegister ? (
              <div className="form-group">
                <label htmlFor="displayName">{m.account_display_name()}</label>
                <input
                  id="displayName"
                  name="displayName"
                  autoComplete="name"
                  maxLength={80}
                  required
                />
              </div>
            ) : null}
            <div className="form-group">
              <label htmlFor="email">{m.account_email()}</label>
              <input
                id="email"
                name="email"
                type="email"
                autoComplete="email"
                maxLength={254}
                required
              />
            </div>
            <div className="form-group">
              <label htmlFor="password">{m.account_password()}</label>
              <span className="auth-password-control">
                <input
                  id="password"
                  name="password"
                  type={showPassword ? "text" : "password"}
                  autoComplete={isRegister ? "new-password" : "current-password"}
                  minLength={12}
                  maxLength={1024}
                  required
                />
                <button
                  type="button"
                  onClick={() => setShowPassword((visible) => !visible)}
                  aria-label={showPassword ? m.social_password_hide() : m.social_password_show()}
                  aria-pressed={showPassword}
                >
                  {showPassword ? <EyeOff aria-hidden="true" /> : <Eye aria-hidden="true" />}
                </button>
              </span>
            </div>
            {isRegister ? (
              <div className="form-group">
                <label htmlFor="passwordConfirmation">{m.account_confirm_password()}</label>
                <span className="auth-password-control">
                  <input
                    id="passwordConfirmation"
                    name="passwordConfirmation"
                    type={showConfirmation ? "text" : "password"}
                    autoComplete="new-password"
                    minLength={12}
                    maxLength={1024}
                    required
                  />
                  <button
                    type="button"
                    onClick={() => setShowConfirmation((visible) => !visible)}
                    aria-label={
                      showConfirmation
                        ? m.social_password_confirmation_hide()
                        : m.social_password_confirmation_show()
                    }
                    aria-pressed={showConfirmation}
                  >
                    {showConfirmation ? <EyeOff aria-hidden="true" /> : <Eye aria-hidden="true" />}
                  </button>
                </span>
              </div>
            ) : null}
            {error ? (
              <p className="auth-error" role="alert">
                {error}
              </p>
            ) : null}
            {registrationSent ? (
              <p className="form-success" role="status" aria-live="polite">
                {m.social_email_sent()}
              </p>
            ) : null}
            <button
              className="btn-primary"
              type="submit"
              disabled={isSubmitting || (isRegister && (!ageConfirmed || !termsAccepted))}
            >
              {isSubmitting
                ? m.store_saving()
                : isRegister
                  ? m.account_create_account()
                  : m.account_sign_in()}
            </button>
          </form>

          <p className="auth-footer">
            {isRegister ? m.account_have_account() : m.account_need_account()}{" "}
            <Link to={isRegister ? "/login" : "/register"} className="accent">
              {isRegister ? m.account_sign_in() : m.account_create_account()}
            </Link>
          </p>
        </div>
      </section>
    </main>
  );
}

function destinationFor(target: string): string {
  if (!target || typeof window === "undefined") return "/";
  const url = new URL(normalizeStoreReturnTarget(target, window.location.origin));
  return `${url.pathname}${url.search}${url.hash}`;
}

function saveReturnTarget(target: string) {
  if (!target) return;
  try {
    localStorage.setItem(
      RETURN_TARGET_KEY,
      JSON.stringify({ target, expiresAt: Date.now() + 30 * 60_000 })
    );
  } catch {
    // Authentication remains available when storage is disabled.
  }
}

function readSavedReturnTarget(origin: string): string {
  try {
    const raw = localStorage.getItem(RETURN_TARGET_KEY);
    if (!raw) return "";
    const value = JSON.parse(raw) as { target?: unknown; expiresAt?: unknown };
    if (
      typeof value.target !== "string" ||
      typeof value.expiresAt !== "number" ||
      value.expiresAt < Date.now()
    ) {
      localStorage.removeItem(RETURN_TARGET_KEY);
      return "";
    }
    return normalizeStoreReturnTarget(value.target, origin);
  } catch {
    return "";
  }
}

function clearSavedReturnTarget() {
  try {
    localStorage.removeItem(RETURN_TARGET_KEY);
  } catch {
    // No-op when storage is disabled.
  }
}

function authErrorMessage(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.code === "INVALID_CREDENTIALS" || error.status === 401)
      return m.social_email_invalid_credentials();
    if (error.code === "EMAIL_DELIVERY_UNAVAILABLE") return m.social_email_delivery_error();
    if (error.status === 429) return m.social_email_rate_limit();
    if (error.status === 400 || error.status === 413) return m.social_email_input_error();
    if (error.status === 403 || error.status === 404) return m.social_email_configuration_error();
    if (error.status >= 500) return m.social_email_service_error();
  }
  if (error instanceof TypeError) return m.social_email_network_error();
  return m.social_email_unexpected_error();
}
