import { useEffect, useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Eye,
  EyeOff,
  Globe,
  LockKeyhole,
  Mail,
  UserRound,
} from 'lucide-react';
import {
  ApiError,
  authorizeSocialMobileSession,
  getAccountSession,
  loginEmailAccount,
  registerEmailAccount,
  requestPasswordReset,
  resetAccountPassword,
  startLocalAccountSession,
} from '@baudeberries/api-client/graphql';
import type { AccountSession } from '@baudeberries/api-client/graphql';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { validateRegistrationStep } from '../lib/account-registration.js';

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
  const socialMobile =
    typeof window !== 'undefined' &&
    new URLSearchParams(window.location.search).get('mobileApp') === 'social';
  const [origin, setOrigin] = useState('');
  const [returnTo, setReturnTo] = useState('');
  const [authStatus, setAuthStatus] = useState('');
  const [step, setStep] = useState(1);
  const [provider, setProvider] = useState<'google' | 'github' | null>(null);
  const [fields, setFields] = useState({
    email: '',
    password: '',
    confirmation: '',
    displayName: '',
  });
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
      if (socialMobile && value.csrfToken) {
        void returnToSocialApp(value.csrfToken);
      } else {
        goToReturnTarget(returnTo);
      }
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
  if (socialMobile) oauthParameters.set('mobileApp', 'social');
  if (isRegister) {
    oauthParameters.set('ageConfirmed', '1');
    oauthParameters.set('termsVersion', TERMS_VERSION);
  }
  const googleUrl = `${apiUrl.origin}${apiPath}/auth/google/start?${oauthParameters}`;
  const githubUrl = `${apiUrl.origin}${apiPath}/auth/github/start?${oauthParameters}`;

  const updateField = (name: keyof typeof fields, value: string) =>
    setFields((previous) => ({ ...previous, [name]: value }));
  const changeStep = (next: number) => {
    setFormError(null);
    register.reset();
    setStep(next);
  };
  const startProvider = (name: 'google' | 'github') => {
    setProvider(name);
    changeStep(2);
  };
  const oauthUrl = (name: 'google' | 'github') =>
    name === 'google' ? googleUrl : githubUrl;
  const submit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setFormError(null);
    setRegistrationSent(false);
    if (!isRegister) {
      login.mutate({ email: fields.email.trim(), password: fields.password });
      return;
    }
    const issue = validateRegistrationStep({
      ...fields,
      step,
      provider,
      ageConfirmed,
      termsAccepted,
    });
    if (issue) {
      const messages = {
        password_mismatch: m.social_password_confirmation_error(),
        age_required: m.social_age_required(),
        terms_required: m.social_email_terms_error(),
        name_required: m.social_email_input_error(),
      };
      setFormError(messages[issue]);
      return;
    }
    if (step === 1) {
      setProvider(null);
      changeStep(2);
      return;
    }
    if (provider) {
      if (origin) window.location.assign(oauthUrl(provider));
      return;
    }
    register.mutate({
      email: fields.email.trim(),
      password: fields.password,
      displayName: fields.displayName.trim(),
      ageConfirmed: true,
      termsAccepted: true,
      termsVersion: TERMS_VERSION,
      confirmationSubject: m.social_email_confirmation_subject(),
      confirmationBody: m.social_email_confirmation_body({
        verificationUrl: '{verificationUrl}',
      }),
      ...(socialMobile
        ? {
            mobileApp: 'social' as const,
            returnTo: 'https://www.baudeberries.com',
          }
        : capacitorApp
          ? {
              mobileApp: 'site' as const,
              returnTo: 'https://www.baudeberries.com',
            }
          : {}),
    });
  };

  return (
    <main className="min-h-screen bg-[#101116] text-white lg:grid lg:grid-cols-[minmax(320px,42%)_1fr]">
      <aside className="relative overflow-hidden border-b border-white/10 bg-[#171922] lg:min-h-screen lg:border-r lg:border-b-0">
        <div className="relative z-10 flex h-full flex-col justify-between px-6 py-6 lg:px-12 lg:py-10">
          <a
            href={localizeHref('/')}
            aria-label={m.account_flow_home()}
            className="font-display flex w-fit items-center gap-3 text-lg font-semibold"
          >
            <img
              src="/brand/favicon-options/favicon-option-3-128.png"
              alt=""
              className="size-10"
            />
            {m.site_name()}
          </a>
          <div className="hidden max-w-lg pb-8 lg:block">
            <img
              src="/images/platform/home-developer.webp"
              alt=""
              className="mb-8 w-full object-contain"
            />
            <p className="font-display text-4xl font-semibold tracking-tight text-sky-300">
              {m.account_flow_welcome()}
            </p>
            <p className="mt-3 max-w-md text-base leading-7 text-white/70">
              {m.account_flow_brand_description()}
            </p>
          </div>
        </div>
      </aside>
      <section className="flex min-h-[75vh] items-center justify-center px-5 py-10 sm:px-10 lg:min-h-screen lg:py-14">
        <div className="w-full max-w-lg">
          <p className="font-mono text-[10px] tracking-[.24em] text-sky-300 uppercase">
            {m.account_auth_kicker()}
          </p>
          {isRegister && !account ? (
            <p className="mt-5 text-sm text-white/55" aria-live="polite">
              {m.account_flow_step({
                current: registrationSent ? 3 : step,
                total: 3,
              })}
            </p>
          ) : null}
          <h1 className="font-display mt-2 text-3xl font-semibold tracking-tight sm:text-4xl">
            {registrationSent
              ? m.account_flow_verify()
              : isRegister
                ? step === 2
                  ? m.account_flow_profile()
                  : m.account_register_title()
                : m.account_login_title()}
          </h1>
          <p className="mt-3 text-sm leading-6 text-white/65">
            {registrationSent
              ? m.account_flow_confirm_email()
              : isRegister && step === 2
                ? m.account_flow_consent()
                : isRegister
                  ? m.account_register_description()
                  : m.account_login_description()}
          </p>

          {authStatus === 'unlinked' ? (
            <p role="alert" className="mt-4 text-sm text-amber-200">
              {m.account_oauth_unlinked()}
            </p>
          ) : authStatus === 'failed' ? (
            <p role="alert" className="mt-4 text-sm text-rose-200">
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
            <div className="mt-6 rounded-2xl border border-white/10 bg-white/[.04] p-5">
              <p role="status" className="text-sm text-emerald-200">
                {authStatus === 'verified'
                  ? m.account_email_verified()
                  : m.account_already_signed_in()}
              </p>
              <p className="mt-2 font-semibold">{account.displayName}</p>
              <div className="mt-5 flex flex-wrap gap-3">
                {socialMobile && session.data?.csrfToken ? (
                  <button
                    type="button"
                    onClick={() =>
                      void returnToSocialApp(session.data!.csrfToken!)
                    }
                    className="rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950"
                  >
                    {m.account_continue()}
                  </button>
                ) : returnTo ? (
                  <a
                    href={returnTo}
                    className="rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950"
                  >
                    {m.account_continue()}
                  </a>
                ) : null}
                <Link
                  to="/dashboard"
                  className="rounded-full border border-white/20 px-5 py-3 text-sm"
                >
                  {m.dashboard_nav()}
                </Link>
              </div>
            </div>
          ) : registrationSent ? (
            <div
              role="status"
              className="mt-6 rounded-2xl border border-emerald-200/20 bg-emerald-200/[.05] p-5"
            >
              <CheckCircle2
                className="mb-3 text-emerald-200"
                aria-hidden="true"
              />
              <p className="text-sm leading-6 text-emerald-100">
                {m.social_email_sent()}
              </p>
              <Link
                to="/login"
                className="mt-4 inline-block text-sm text-sky-200 underline"
              >
                {m.account_sign_in()}
              </Link>
            </div>
          ) : (
            <>
              {!isRegister || step === 1 ? (
                <>
                  <div className="mt-6 grid grid-cols-2 gap-3">
                    {(['google', 'github'] as const).map((name) =>
                      isRegister ? (
                        <button
                          key={name}
                          type="button"
                          onClick={() => startProvider(name)}
                          className="flex min-h-11 items-center justify-center gap-2 rounded-full border border-white/20 px-4 text-sm hover:bg-white/10"
                        >
                          {name === 'google'
                            ? m.account_flow_google()
                            : m.account_flow_github()}
                        </button>
                      ) : (
                        <a
                          key={name}
                          href={origin ? oauthUrl(name) : undefined}
                          className="flex min-h-11 items-center justify-center gap-2 rounded-full border border-white/20 px-4 text-sm hover:bg-white/10"
                        >
                          {name === 'google'
                            ? m.account_flow_google()
                            : m.account_flow_github()}
                        </a>
                      ),
                    )}
                  </div>
                  <div className="my-5 flex items-center gap-3 text-xs text-white/45">
                    <span className="h-px flex-1 bg-white/10" />
                    {m.account_flow_or()}
                    <span className="h-px flex-1 bg-white/10" />
                  </div>
                </>
              ) : null}
              <form className="grid gap-4" onSubmit={submit}>
                {!isRegister || step === 1 ? (
                  <>
                    <label className="text-sm text-white/75">
                      {m.account_email()}
                      <span className="mt-2 flex min-h-12 items-center gap-3 rounded-xl border border-white/15 bg-white/[.04] px-3 focus-within:border-sky-300">
                        <Mail
                          size={18}
                          className="shrink-0 text-white/45"
                          aria-hidden="true"
                        />
                        <input
                          name="email"
                          type="email"
                          autoComplete="email"
                          required
                          maxLength={254}
                          value={fields.email}
                          onChange={(event) =>
                            updateField('email', event.currentTarget.value)
                          }
                          placeholder={m.account_flow_email_placeholder()}
                          className="min-w-0 flex-1 bg-transparent text-white outline-none"
                        />
                      </span>
                    </label>
                    <PasswordField
                      label={m.account_password()}
                      name="password"
                      visible={showPassword}
                      onToggle={() => setShowPassword((value) => !value)}
                      autoComplete={
                        isRegister ? 'new-password' : 'current-password'
                      }
                      value={fields.password}
                      onChange={(value) => updateField('password', value)}
                    />
                    {isRegister ? (
                      <p className="text-xs text-white/50">
                        {m.account_flow_password_hint()}
                      </p>
                    ) : null}
                    {isRegister ? (
                      <PasswordField
                        label={m.account_confirm_password()}
                        name="passwordConfirmation"
                        visible={showConfirmation}
                        onToggle={() => setShowConfirmation((value) => !value)}
                        autoComplete="new-password"
                        value={fields.confirmation}
                        onChange={(value) => updateField('confirmation', value)}
                      />
                    ) : null}
                  </>
                ) : (
                  <>
                    {provider ? (
                      <p className="text-sm text-white/65">
                        {m.account_flow_provider_consent({
                          provider: provider === 'google' ? 'Google' : 'GitHub',
                        })}
                      </p>
                    ) : (
                      <label className="text-sm text-white/75">
                        {m.account_display_name()}
                        <span className="mt-2 flex min-h-12 items-center gap-3 rounded-xl border border-white/15 bg-white/[.04] px-3 focus-within:border-sky-300">
                          <UserRound
                            size={18}
                            className="text-white/45"
                            aria-hidden="true"
                          />
                          <input
                            name="displayName"
                            required
                            maxLength={80}
                            autoComplete="name"
                            value={fields.displayName}
                            onChange={(event) =>
                              updateField(
                                'displayName',
                                event.currentTarget.value,
                              )
                            }
                            placeholder={m.account_flow_name_placeholder()}
                            className="min-w-0 flex-1 bg-transparent text-white outline-none"
                          />
                        </span>
                      </label>
                    )}
                    <label className="flex items-start gap-3 text-sm text-white/75">
                      <input
                        type="checkbox"
                        required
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
                        required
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
                          target="_blank"
                          rel="noopener noreferrer"
                          className="text-sky-200 underline"
                        >
                          {m.terms_page_title()}
                        </Link>
                        {m.social_terms_acceptance_middle()}{' '}
                        <Link
                          to="/privacy"
                          target="_blank"
                          rel="noopener noreferrer"
                          className="text-sky-200 underline"
                        >
                          {m.privacy_page_title()}
                        </Link>
                        .
                      </span>
                    </label>
                  </>
                )}
                {formError || login.isError || register.isError ? (
                  <p role="alert" className="text-sm text-rose-200">
                    {formError ??
                      describeAuthError(
                        login.isError ? login.error : register.error,
                      )}
                  </p>
                ) : null}
                <div className="mt-2 flex flex-wrap items-center justify-between gap-3">
                  {isRegister && step === 2 ? (
                    <button
                      type="button"
                      onClick={() => {
                        setProvider(null);
                        changeStep(1);
                      }}
                      className="flex min-h-11 items-center gap-2 rounded-full border border-white/20 px-5 text-sm"
                    >
                      <ArrowLeft size={16} aria-hidden="true" />
                      {m.account_flow_back()}
                    </button>
                  ) : !isRegister ? (
                    <button
                      type="button"
                      onClick={() => setRecovery('request')}
                      className="text-sm text-sky-200 underline"
                    >
                      {m.account_forgot_password()}
                    </button>
                  ) : (
                    <span />
                  )}
                  <button
                    type="submit"
                    disabled={login.isPending || register.isPending}
                    className="flex min-h-11 items-center gap-2 rounded-full bg-sky-300 px-6 text-sm font-semibold text-zinc-950 hover:bg-sky-200 disabled:opacity-50"
                  >
                    {isRegister
                      ? step === 1
                        ? m.account_flow_next()
                        : m.account_create_account()
                      : m.account_sign_in()}
                    <ArrowRight size={16} aria-hidden="true" />
                  </button>
                </div>
              </form>
              {import.meta.env.DEV && !isRegister ? (
                <div className="mt-4 flex gap-3">
                  <button
                    type="button"
                    onClick={() => localLogin.mutate('alice')}
                  >
                    {m.social_local_login_alice()}
                  </button>
                  <button
                    type="button"
                    onClick={() => localLogin.mutate('bob')}
                  >
                    {m.social_local_login_bob()}
                  </button>
                </div>
              ) : null}
              <p className="mt-6 border-t border-white/10 pt-5 text-sm text-white/60">
                {isRegister
                  ? m.account_have_account()
                  : m.account_need_account()}{' '}
                <a
                  href={
                    localizeHref(isRegister ? '/login' : '/register') +
                    (socialMobile
                      ? '?mobileApp=social'
                      : returnTo
                        ? '?returnTo=' + encodeURIComponent(returnTo)
                        : '')
                  }
                  className="text-sky-200 underline underline-offset-4"
                >
                  {isRegister
                    ? m.account_sign_in()
                    : m.account_create_account()}
                </a>
              </p>
            </>
          )}
          <div className="mt-6 flex flex-wrap items-center gap-4 text-xs text-white/55">
            <label className="flex items-center gap-2">
              <Globe size={15} aria-hidden="true" />
              <select
                aria-label={m.account_flow_language()}
                value={getLocale()}
                onChange={(event) => {
                  const locale = event.currentTarget.value;
                  if (locale === 'pt' || locale === 'en' || locale === 'es') {
                    window.location.assign(
                      localizeHref(isRegister ? '/register' : '/login', {
                        locale,
                      }) +
                        (socialMobile
                          ? '?mobileApp=social'
                          : returnTo
                            ? '?returnTo=' + encodeURIComponent(returnTo)
                            : ''),
                    );
                  }
                }}
                className="rounded border border-white/15 bg-zinc-900 px-2 py-1 text-white"
              >
                <option value="pt" lang="pt">
                  Português
                </option>
                <option value="en" lang="en">
                  English
                </option>
                <option value="es" lang="es">
                  Español
                </option>
              </select>
            </label>
            <Link to="/terms" className="hover:text-white">
              {m.terms_page_title()}
            </Link>
            <Link to="/privacy" className="hover:text-white">
              {m.privacy_page_title()}
            </Link>
          </div>
        </div>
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
  value,
  onChange,
}: {
  label: string;
  name: string;
  visible: boolean;
  onToggle: () => void;
  autoComplete: string;
  value?: string;
  onChange?: (value: string) => void;
}) {
  return (
    <div className="text-sm text-white/70">
      <label htmlFor={name}>{label}</label>
      <span className="mt-2 flex min-h-11 overflow-hidden rounded-xl border border-white/15 bg-black/25 focus-within:border-sky-200/60">
        <LockKeyhole
          size={18}
          className="ml-3 self-center text-white/45"
          aria-hidden="true"
        />
        <input
          id={name}
          name={name}
          value={value}
          onChange={
            onChange
              ? (event) => onChange(event.currentTarget.value)
              : undefined
          }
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
    </div>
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

async function returnToSocialApp(csrfToken: string) {
  try {
    const code = await authorizeSocialMobileSession(csrfToken);
    window.location.assign(
      `baudeberries-social://auth/callback?code=${encodeURIComponent(code)}`,
    );
  } catch {
    window.location.assign(
      localizeHref('/login') + '?mobileApp=social&auth=failed',
    );
  }
}
