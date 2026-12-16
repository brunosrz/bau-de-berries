import { useEffect, useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { Eye, EyeOff } from 'lucide-react';
import {
  ApiError,
  getAccountSession,
  loginEmailAccount,
  registerEmailAccount,
  requestPasswordReset,
  resetAccountPassword,
  startLocalAccountSession,
} from '@baudeberries/api-client/graphql';
import type { AccountSession } from '@baudeberries/api-client/graphql';
import { SiteHeader } from './SiteHeader.js';
import { m } from '../paraglide/messages.js';
import { localizeHref } from '../paraglide/runtime.js';

type AuthMode = 'login' | 'register';

const TERMS_VERSION = '2026-12-08';
const SOCIAL_PRODUCTION_HOST = 'social.baudeberries.com';
const STORE_PRODUCTION_HOST = 'loja.baudeberries.com';
const VERCEL_TEAM_SUFFIX = '-brunos-projects-3974b54d.vercel.app';
const RETURN_TARGET_KEY = 'baudeberries-account-return-target';

export function AccountAuthPage({ mode }: { mode: AuthMode }) {
  const queryClient = useQueryClient();
  const isRegister = mode === 'register';
  const capacitorApp = import.meta.env.VITE_CAPACITOR_APP === 'site';
  const [origin, setOrigin] = useState('');
  const [returnTo, setReturnTo] = useState('');
  const [authStatus, setAuthStatus] = useState('');
  const [ageConfirmed, setAgeConfirmed] = useState(false);
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [showPassword, setShowPassword] = useState(false);
  const [showConfirmation, setShowConfirmation] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [registrationSent, setRegistrationSent] = useState(false);
  const [recovery, setRecovery] = useState<'request' | 'reset' | null>(null);
  const [resetToken, setResetToken] = useState('');

  useEffect(() => {
    setOrigin(window.location.origin);
    const fragment = new URLSearchParams(window.location.hash.slice(1));
    const token = fragment.get('resetToken');
    if (token) {
      setResetToken(token);
      setRecovery('reset');
      window.history.replaceState(
        null,
        '',
        window.location.pathname + window.location.search,
      );
    }

    const params = new URLSearchParams(window.location.search);
    const requestedTarget = safeReturnTarget(
      params.get('returnTo'),
      window.location.origin,
    );
    const storedTarget = loadReturnTarget(window.location.origin);
    const target = requestedTarget || storedTarget;
    setReturnTo(target);
    if (requestedTarget) saveReturnTarget(requestedTarget);
    setAuthStatus(
      params.get('email') === 'verified'
        ? 'verified'
        : (params.get('auth') ?? ''),
    );
  }, []);

  const session = useQuery({
    queryKey: ['account-session'],
    queryFn: getAccountSession,
    staleTime: 0,
    refetchOnMount: 'always',
    retry: false,
  });
  const account = session.data?.account?.active ? session.data.account : null;
  const login = useMutation({
    mutationFn: loginEmailAccount,
    onSuccess: (value) => {
      queryClient.setQueryData<AccountSession>(['account-session'], value);
      goToReturnTarget(returnTo);
    },
  });
  const register = useMutation({
    mutationFn: registerEmailAccount,
    onMutate: () => setRegistrationSent(false),
    onSuccess: () => setRegistrationSent(true),
  });
  const localLogin = useMutation({
    mutationFn: (user: 'alice' | 'bob') => startLocalAccountSession(user),
    onSuccess: (value) => {
      queryClient.setQueryData<AccountSession>(['account-session'], value);
      goToReturnTarget(returnTo);
    },
  });

  const apiUrl = useMemo(
    () =>
      new URL(import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql'),
    [],
  );
  const apiPath = apiUrl.pathname.replace(/\/$/, '').replace(/\/graphql$/, '');
  const oauthParameters = new URLSearchParams({
    returnTo: capacitorApp ? 'https://www.baudeberries.com' : origin,
    returnPath: localizeHref('/login'),
  });
  if (capacitorApp) oauthParameters.set('mobileApp', 'site');
  if (isRegister) {
    oauthParameters.set('ageConfirmed', '1');
    oauthParameters.set('termsVersion', TERMS_VERSION);
  }
  const googleUrl = `${apiUrl.origin}${apiPath}/auth/google/start?${oauthParameters}`;
  const githubUrl = `${apiUrl.origin}${apiPath}/auth/github/start?${oauthParameters}`;

  return (
    <main className="min-h-screen bg-[#09090b] text-white">
      <SiteHeader activePath={isRegister ? '/register' : '/login'} />
      <section className="mx-auto w-full max-w-3xl px-5 py-10 sm:px-8 sm:py-16">
        <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
          {m.account_auth_kicker()}
        </p>
        <h1 className="font-display mt-3 text-3xl font-semibold tracking-tight sm:text-4xl">
          {isRegister ? m.account_register_title() : m.account_login_title()}
        </h1>
        <p className="mt-3 max-w-2xl text-sm leading-6 text-white/60">
          {isRegister
            ? m.account_register_description()
            : m.account_login_description()}
        </p>

        {authStatus === 'failed' ? (
          <p
            role="alert"
            className="mt-5 rounded-xl border border-rose-200/20 p-4 text-sm text-rose-100"
          >
            {m.account_oauth_failed()}
          </p>
        ) : null}

        {recovery && !isRegister ? (
          <PasswordRecovery
            mode={recovery}
            token={resetToken}
            onBack={() => {
              setRecovery(null);
              setResetToken('');
            }}
          />
        ) : account ? (
          <div className="mt-7 rounded-2xl border border-emerald-200/20 bg-emerald-200/[.05] p-6">
            <p role="status" className="text-sm leading-6 text-emerald-100">
              {authStatus === 'verified'
                ? m.account_email_verified()
                : m.account_already_signed_in()}
            </p>
            <p className="mt-2 font-semibold">{account.displayName}</p>
            <div className="mt-5 flex flex-wrap gap-3">
              {returnTo ? (
                <a
                  href={returnTo}
                  className="rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950"
                >
                  {m.account_continue()}
                </a>
              ) : null}
              <Link
                to="/dashboard"
                className="rounded-full border border-white/20 px-5 py-3 text-sm text-white"
              >
                {m.dashboard_nav()}
              </Link>
            </div>
          </div>
        ) : (
          <section className="mt-7 rounded-2xl border border-white/10 bg-white/[.025] p-5 sm:p-7">
            {isRegister ? (
              <div className="mb-5 grid gap-4">
                <label className="flex items-start gap-3 text-sm text-white/75">
                  <input
                    type="checkbox"
                    checked={ageConfirmed}
                    onChange={(event) =>
                      setAgeConfirmed(event.currentTarget.checked)
                    }
                    className="mt-1 accent-sky-300"
                  />
                  {m.social_age_confirmation()}
                </label>
                <label className="flex items-start gap-3 text-sm text-white/75">
                  <input
                    type="checkbox"
                    checked={termsAccepted}
                    onChange={(event) =>
                      setTermsAccepted(event.currentTarget.checked)
                    }
                    className="mt-1 accent-sky-300"
                  />
                  <span>
                    {m.social_terms_acceptance_prefix()}{' '}
                    <Link
                      to="/terms"
                      className="text-sky-200 underline underline-offset-4"
                    >
                      {m.terms_page_title()}
                    </Link>
                    {m.social_terms_acceptance_middle()}{' '}
                    <Link
                      to="/privacy"
                      className="text-sky-200 underline underline-offset-4"
                    >
                      {m.privacy_page_title()}
                    </Link>
                    .
                  </span>
                </label>
              </div>
            ) : null}

            <div className="grid gap-3 sm:grid-cols-2">
              <a
                href={origin ? googleUrl : undefined}
                aria-disabled={!origin}
                className="rounded-full bg-white px-4 py-3 text-center text-sm font-semibold text-zinc-950 aria-disabled:opacity-40"
              >
                {isRegister
                  ? m.social_register_with_google()
                  : m.social_login_with_google()}
              </a>
              <a
                href={origin ? githubUrl : undefined}
                aria-disabled={!origin}
                className="rounded-full border border-white/20 px-4 py-3 text-center text-sm text-white aria-disabled:opacity-40"
              >
                {isRegister
                  ? m.social_register_with_github()
                  : m.social_login_with_github()}
              </a>
            </div>

            {import.meta.env.DEV && !isRegister ? (
              <div className="mt-3 flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => localLogin.mutate('alice')}
                  className="rounded-full border border-amber-200/20 px-4 py-2.5 text-sm text-amber-100"
                >
                  {m.social_local_login_alice()}
                </button>
                <button
                  type="button"
                  onClick={() => localLogin.mutate('bob')}
                  className="rounded-full border border-amber-200/20 px-4 py-2.5 text-sm text-amber-100"
                >
                  {m.social_local_login_bob()}
                </button>
              </div>
            ) : null}

            <form
              className="mt-6 grid gap-4 border-t border-white/10 pt-6"
              onSubmit={(event) => {
                event.preventDefault();
                setFormError(null);
                setRegistrationSent(false);
                const data = new FormData(event.currentTarget);
                const email = String(data.get('email') ?? '').trim();
                const password = String(data.get('password') ?? '');
                if (!isRegister) {
                  login.mutate({ email, password });
                  return;
                }
                if (!ageConfirmed || !termsAccepted) {
                  setFormError(
                    !ageConfirmed
                      ? m.social_age_required()
                      : m.social_email_terms_required(),
                  );
                  return;
                }
                if (
                  password !== String(data.get('passwordConfirmation') ?? '')
                ) {
                  setFormError(m.social_password_confirmation_error());
                  return;
                }
                register.mutate({
                  email,
                  password,
                  displayName: String(data.get('displayName') ?? ''),
                  ageConfirmed: true,
                  termsAccepted: true,
                  termsVersion: TERMS_VERSION,
                  confirmationSubject: m.social_email_confirmation_subject(),
                  confirmationBody: m.social_email_confirmation_body({
                    verificationUrl: '{verificationUrl}',
                  }),
                  ...(capacitorApp
                    ? {
                        mobileApp: 'site' as const,
                        returnTo: 'https://www.baudeberries.com',
                      }
                    : {}),
                });
              }}
            >
              {isRegister ? (
                <label className="text-sm text-white/70">
                  {m.account_display_name()}
                  <input
                    name="displayName"
                    autoComplete="name"
                    required
                    maxLength={80}
                    className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-black/25 px-3 text-white"
                  />
                </label>
              ) : null}
              <label className="text-sm text-white/70">
                {m.account_email()}
                <input
                  name="email"
                  type="email"
                  autoComplete="email"
                  required
                  maxLength={254}
                  className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-black/25 px-3 text-white"
                />
              </label>
              <PasswordField
                label={m.account_password()}
                name="password"
                visible={showPassword}
                onToggle={() => setShowPassword((value) => !value)}
                autoComplete={isRegister ? 'new-password' : 'current-password'}
              />
              {isRegister ? (
                <PasswordField
                  label={m.account_confirm_password()}
                  name="passwordConfirmation"
                  visible={showConfirmation}
                  onToggle={() => setShowConfirmation((value) => !value)}
                  autoComplete="new-password"
                />
              ) : null}
              <button
                type="submit"
                disabled={
                  (isRegister && (!ageConfirmed || !termsAccepted)) ||
                  login.isPending ||
                  register.isPending
                }
                className="min-h-11 w-fit rounded-full border border-white/20 px-5 py-3 text-sm text-white disabled:cursor-not-allowed disabled:opacity-40"
              >
                {isRegister ? m.account_create_account() : m.account_sign_in()}
              </button>
            </form>

            {!isRegister ? (
              <button
                type="button"
                onClick={() => setRecovery('request')}
                className="mt-4 text-sm text-sky-200 underline underline-offset-4"
              >
                {m.account_forgot_password()}
              </button>
            ) : null}
            {formError || login.isError || register.isError ? (
              <p role="alert" className="mt-4 text-sm text-rose-200">
                {formError ??
                  describeAuthError(
                    login.isError ? login.error : register.error,
                  )}
              </p>
            ) : null}
            {registrationSent ? (
              <div
                role="status"
                aria-live="polite"
                className="mt-4 rounded-xl border border-emerald-200/20 bg-emerald-200/[.06] p-4 text-sm leading-6 text-emerald-100"
              >
                {m.social_email_sent()}
              </div>
            ) : null}
            <p className="mt-5 border-t border-white/10 pt-5 text-sm text-white/60">
              {isRegister ? m.account_have_account() : m.account_need_account()}{' '}
              <Link
                to={isRegister ? '/login' : '/register'}
                className="text-sky-200 underline underline-offset-4"
              >
                {isRegister ? m.account_sign_in() : m.account_create_account()}
              </Link>
            </p>
          </section>
        )}
      </section>
    </main>
  );
}

function PasswordRecovery({
  mode,
  token,
  onBack,
}: {
  mode: 'request' | 'reset';
  token: string;
  onBack: () => void;
}) {
  const [visible, setVisible] = useState(false);
  const [confirmVisible, setConfirmVisible] = useState(false);
  const [done, setDone] = useState(false);
  const [failed, setFailed] = useState(false);
  const [pending, setPending] = useState(false);
  return (
    <section className="mt-7 rounded-2xl border border-white/10 bg-white/[.025] p-5 sm:p-7">
      <h2 className="text-xl font-semibold">{m.account_reset_title()}</h2>
      {done ? (
        <p role="status" className="mt-4 text-emerald-100">
          {mode === 'request'
            ? m.account_reset_sent()
            : m.account_reset_success()}
        </p>
      ) : (
        <form
          className="mt-5 grid gap-4"
          onSubmit={async (event) => {
            event.preventDefault();
            const data = new FormData(event.currentTarget);
            const password = String(data.get('password') ?? '');
            setFailed(false);
            if (mode === 'reset' && password !== data.get('confirmation')) {
              setFailed(true);
              return;
            }
            setPending(true);
            try {
              if (mode === 'request')
                await requestPasswordReset(String(data.get('email') ?? ''));
              else await resetAccountPassword(token, password);
              setDone(true);
            } catch {
              setFailed(true);
            } finally {
              setPending(false);
            }
          }}
        >
          {mode === 'request' ? (
            <label className="text-sm text-white/70">
              {m.account_email()}
              <input
                name="email"
                type="email"
                autoComplete="email"
                required
                className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-black/25 px-3 text-white"
              />
            </label>
          ) : (
            <>
              <PasswordField
                label={m.account_password()}
                name="password"
                visible={visible}
                onToggle={() => setVisible((v) => !v)}
                autoComplete="new-password"
              />
              <PasswordField
                label={m.account_confirm_password()}
                name="confirmation"
                visible={confirmVisible}
                onToggle={() => setConfirmVisible((v) => !v)}
                autoComplete="new-password"
              />
            </>
          )}
          <button
            disabled={pending}
            className="w-fit rounded-full border border-white/20 px-5 py-3 text-sm disabled:opacity-40"
          >
            {mode === 'request'
              ? m.account_reset_request()
              : m.account_reset_submit()}
          </button>
          {failed ? (
            <p role="alert" className="text-sm text-rose-200">
              {m.account_reset_error()}
            </p>
          ) : null}
        </form>
      )}
      <button
        type="button"
        onClick={onBack}
        className="mt-5 text-sm text-sky-200 underline underline-offset-4"
      >
        {m.account_reset_back()}
      </button>
    </section>
  );
}

function PasswordField({
  label,
  name,
  visible,
  onToggle,
  autoComplete,
}: {
  label: string;
  name: string;
  visible: boolean;
  onToggle: () => void;
  autoComplete: string;
}) {
  return (
    <label className="text-sm text-white/70">
      {label}
      <span className="mt-2 flex min-h-11 overflow-hidden rounded-xl border border-white/15 bg-black/25 focus-within:border-sky-200/60">
        <input
          name={name}
          type={visible ? 'text' : 'password'}
          autoComplete={autoComplete}
          required
          minLength={12}
          maxLength={1024}
          className="min-w-0 flex-1 bg-transparent px-3 text-white outline-none"
        />
        <button
          type="button"
          onClick={onToggle}
          aria-label={
            visible ? m.social_password_hide() : m.social_password_show()
          }
          aria-pressed={visible}
          className="grid w-11 shrink-0 place-items-center text-white/60 hover:text-white"
        >
          {visible ? (
            <EyeOff size={18} aria-hidden="true" />
          ) : (
            <Eye size={18} aria-hidden="true" />
          )}
        </button>
      </span>
    </label>
  );
}

function safeReturnTarget(value: string | null, origin: string): string {
  if (!value) return '';
  try {
    const target = new URL(value, origin);
    const isLocal = target.origin === origin && target.pathname.startsWith('/');
    const isProductionSocial =
      target.protocol === 'https:' &&
      target.hostname === SOCIAL_PRODUCTION_HOST;
    const isProductionStore =
      target.protocol === 'https:' && target.hostname === STORE_PRODUCTION_HOST;
    const isSocialPreview =
      target.protocol === 'https:' &&
      target.hostname.startsWith('bau-de-berries-') &&
      target.hostname.endsWith(VERCEL_TEAM_SUFFIX);
    const isStorePreview =
      target.protocol === 'https:' &&
      (target.hostname.startsWith('bau-de-berries-store-git-') ||
        target.hostname.startsWith('bau-de-berries-loja-git-')) &&
      target.hostname.endsWith(VERCEL_TEAM_SUFFIX);
    return isLocal ||
      isProductionSocial ||
      isProductionStore ||
      isSocialPreview ||
      isStorePreview
      ? target.toString()
      : '';
  } catch {
    return '';
  }
}

function goToReturnTarget(target: string) {
  try {
    window.localStorage.removeItem(RETURN_TARGET_KEY);
  } catch {
    // Redirect still works when browser storage is unavailable.
  }
  if (!target) {
    window.location.assign(localizeHref('/dashboard'));
    return;
  }
  if (new URL(target).origin === window.location.origin) {
    const url = new URL(target);
    window.location.assign(`${url.pathname}${url.search}${url.hash}`);
  } else {
    window.location.assign(target);
  }
}

function saveReturnTarget(target: string) {
  try {
    window.localStorage.setItem(
      RETURN_TARGET_KEY,
      JSON.stringify({ target, expiresAt: Date.now() + 30 * 60 * 1000 }),
    );
  } catch {
    // The login flow remains usable without preserving the originating app.
  }
}

function loadReturnTarget(origin: string): string {
  try {
    const value = window.localStorage.getItem(RETURN_TARGET_KEY);
    if (!value) return '';
    const saved = JSON.parse(value) as {
      target?: unknown;
      expiresAt?: unknown;
    };
    if (
      typeof saved.target !== 'string' ||
      typeof saved.expiresAt !== 'number' ||
      saved.expiresAt < Date.now()
    ) {
      window.localStorage.removeItem(RETURN_TARGET_KEY);
      return '';
    }
    return safeReturnTarget(saved.target, origin);
  } catch {
    return '';
  }
}

function describeAuthError(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.code === 'TERMS_REQUIRED') return m.social_email_terms_error();
    if (error.code === 'AGE_CONFIRMATION_REQUIRED')
      return m.social_age_required();
    if (error.code === 'INVALID_CREDENTIALS' || error.status === 401)
      return m.social_email_invalid_credentials();
    if (error.code === 'EMAIL_DELIVERY_UNAVAILABLE')
      return m.social_email_delivery_error();
    if (error.status === 429) return m.social_email_rate_limit();
    if (error.status >= 500 || error.code === 'UNAVAILABLE')
      return m.social_email_service_error();
    if (error.status === 403 || error.status === 404)
      return m.social_email_configuration_error();
    if (error.status === 400 || error.status === 413)
      return m.social_email_input_error();
  }
  if (error instanceof TypeError) return m.social_email_network_error();
  return m.social_email_unexpected_error();
}
