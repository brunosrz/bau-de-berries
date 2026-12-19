import { createFileRoute, Link, redirect } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { LogOut, MapPin, Settings, Shield, UserRound } from 'lucide-react';
import { useEffect, useState } from 'react';
import { SiteHeader } from '../components/SiteHeader.js';
import {
  beginAccountOAuthLink,
  deleteSiteAccount,
  getAccountSession,
  getSiteAccounts,
  logoutAccountSession,
  updateSocialProfile,
  updateSiteAccountRoles,
  type AccountSession,
  type SiteRole,
} from '@baudeberries/api-client/graphql';
import { m } from '../paraglide/messages.js';
import { getLocale, setLocale } from '../paraglide/runtime.js';

const LOCATION_STORAGE_KEY = 'bau-de-berries-dashboard-location';

export const Route = createFileRoute('/dashboard')({
  beforeLoad: async () => {
    // A browser route guard avoids showing even the account shell to guests.
    // The API still authorizes every protected operation independently.
    if (typeof window === 'undefined') return;
    const session = await getAccountSession().catch(() => null);
    if (!session?.account?.active)
      throw redirect({ to: '/login', search: { returnTo: '/dashboard' } });
  },
  head: () => ({
    meta: [{ name: 'robots', content: 'noindex, nofollow' }],
  }),
  component: DashboardPage,
});

function DashboardPage() {
  const queryClient = useQueryClient();
  const [section, setSection] = useState<'user' | 'settings' | 'admin'>('user');
  const [roleDrafts, setRoleDrafts] = useState<Record<string, SiteRole[]>>({});
  const [displayName, setDisplayName] = useState('');
  const [location, setLocation] = useState('');
  const [locationSaved, setLocationSaved] = useState(false);
  const session = useQuery({
    queryKey: ['account-session'],
    queryFn: getAccountSession,
    staleTime: 0,
    refetchOnMount: 'always',
    refetchOnWindowFocus: true,
    retry: false,
  });
  const account = session.data?.account?.active ? session.data.account : null;
  const [oauthResult, setOauthResult] = useState('');
  useEffect(() => {
    const url = new URL(window.location.href);
    const result = url.searchParams.get('auth');
    if (result === 'link_failed' || result === 'linked') {
      setOauthResult(result);
      url.searchParams.delete('auth');
      window.history.replaceState(null, '', url);
    }
  }, []);
  const linkProvider = useMutation({
    mutationFn: (provider: 'google' | 'github') => {
      if (!session.data?.csrfToken) throw new Error('Missing session');
      return beginAccountOAuthLink(
        provider,
        session.data.csrfToken,
        window.location.origin,
      );
    },
    onSuccess: (url) => window.location.assign(url),
  });
  const isSiteAdmin = account?.roles.includes('site_admin') === true;
  const csrfToken = session.data?.csrfToken ?? null;
  useEffect(() => {
    setDisplayName(account?.displayName ?? '');
  }, [account?.id, account?.displayName]);
  useEffect(() => {
    try {
      setLocation(window.localStorage.getItem(LOCATION_STORAGE_KEY) ?? '');
    } catch {
      setLocation('');
    }
  }, []);
  const accounts = useQuery({
    queryKey: ['site-accounts'],
    queryFn: getSiteAccounts,
    enabled: Boolean(account && isSiteAdmin && section === 'admin'),
    staleTime: 0,
    retry: false,
  });
  const logout = useMutation({
    mutationFn: (token: string) => logoutAccountSession(token),
    onSuccess: () => {
      queryClient.setQueryData<AccountSession>(['account-session'], {
        account: null,
        csrfToken: null,
      });
      queryClient.removeQueries({ queryKey: ['site-accounts'] });
    },
  });
  const updateProfile = useMutation({
    mutationFn: ({ name, token }: { name: string; token: string }) =>
      updateSocialProfile({ displayName: name }, token),
    onSuccess: (value) => {
      queryClient.setQueryData(['account-session'], value);
    },
  });
  const updateRoles = useMutation({
    mutationFn: ({
      accountId,
      roles,
      token,
    }: {
      accountId: string;
      roles: SiteRole[];
      token: string;
    }) => updateSiteAccountRoles(accountId, roles, token),
    onSuccess: async (roles, variables) => {
      setRoleDrafts((current) => ({
        ...current,
        [variables.accountId]: roles,
      }));
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ['site-accounts'] }),
        queryClient.invalidateQueries({ queryKey: ['account-session'] }),
      ]);
    },
  });
  const deleteAccount = useMutation({
    mutationFn: ({ accountId, token }: { accountId: string; token: string }) =>
      deleteSiteAccount(accountId, token),
    onSuccess: async (_result, variables) => {
      queryClient.removeQueries({ queryKey: ['site-accounts'] });
      if (account?.id === variables.accountId) {
        queryClient.setQueryData<AccountSession>(['account-session'], {
          account: null,
          csrfToken: null,
        });
      } else {
        await queryClient.invalidateQueries({ queryKey: ['site-accounts'] });
      }
    },
  });

  return (
    <main className="min-h-screen bg-[#09090b] text-white">
      <SiteHeader activePath="/dashboard" />
      <div className="mx-auto flex max-w-7xl flex-col gap-8 px-5 py-8 sm:px-8 lg:flex-row lg:gap-12">
        {account ? (
          <aside className="rounded-2xl border border-white/10 bg-white/[.02] p-4 lg:sticky lg:top-6 lg:flex lg:min-h-[calc(100vh-9rem)] lg:w-60 lg:shrink-0 lg:flex-col lg:justify-between lg:rounded-none lg:border-0 lg:border-r lg:border-white/10 lg:bg-transparent lg:p-0 lg:pr-6">
            <div>
              <p className="px-3 font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
                {m.dashboard_nav()}
              </p>
              <p className="mt-3 truncate px-3 text-sm font-medium text-white/85">
                {account.displayName}
              </p>
              <nav
                aria-label={m.dashboard_sections()}
                className="mt-5 grid gap-1 sm:grid-cols-2 lg:grid-cols-1"
              >
                <button
                  type="button"
                  aria-current={section === 'user' ? 'page' : undefined}
                  onClick={() => setSection('user')}
                  className={`flex items-center gap-3 rounded-xl px-3 py-3 text-left text-sm transition ${section === 'user' ? 'bg-sky-300/15 text-sky-100' : 'text-white/60 hover:bg-white/[.06] hover:text-white'}`}
                >
                  <UserRound size={17} aria-hidden="true" />
                  {m.dashboard_account_section()}
                </button>
                <button
                  type="button"
                  aria-current={section === 'settings' ? 'page' : undefined}
                  onClick={() => setSection('settings')}
                  className={`flex items-center gap-3 rounded-xl px-3 py-3 text-left text-sm transition ${section === 'settings' ? 'bg-sky-300/15 text-sky-100' : 'text-white/60 hover:bg-white/[.06] hover:text-white'}`}
                >
                  <Settings size={17} aria-hidden="true" />
                  {m.dashboard_settings_section()}
                </button>
                {isSiteAdmin ? (
                  <button
                    type="button"
                    aria-current={section === 'admin' ? 'page' : undefined}
                    onClick={() => setSection('admin')}
                    className={`flex items-center gap-3 rounded-xl px-3 py-3 text-left text-sm transition ${section === 'admin' ? 'bg-sky-300/15 text-sky-100' : 'text-white/60 hover:bg-white/[.06] hover:text-white'}`}
                  >
                    <Shield size={17} aria-hidden="true" />
                    {m.dashboard_admin_section()}
                  </button>
                ) : null}
              </nav>
            </div>
            <div className="mt-5 border-t border-white/10 pt-4 lg:mt-8 lg:border-0 lg:pt-0">
              <button
                type="button"
                disabled={!csrfToken || logout.isPending}
                onClick={() => csrfToken && logout.mutate(csrfToken)}
                className="flex w-full items-center gap-3 rounded-xl px-3 py-3 text-left text-sm text-white/55 transition hover:bg-white/[.06] hover:text-white disabled:opacity-50"
              >
                <LogOut size={17} aria-hidden="true" />
                {m.dashboard_sign_out()}
              </button>
              {logout.isError ? (
                <p className="px-3 pt-2 text-sm text-rose-200" role="alert">
                  {m.social_action_error()}
                </p>
              ) : null}
            </div>
          </aside>
        ) : null}

        <section className="min-w-0 flex-1 py-2 sm:py-4">
          <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
            {m.dashboard_nav()}
          </p>
          <h1 className="font-display mt-4 text-3xl font-semibold tracking-tight sm:text-4xl">
            {section === 'admin' && isSiteAdmin
              ? m.site_admin_title()
              : section === 'settings'
                ? m.dashboard_settings_section()
                : m.dashboard_account_section()}
          </h1>
          <p className="mt-3 max-w-3xl text-base leading-7 text-white/65">
            {section === 'admin' && isSiteAdmin
              ? m.site_admin_description()
              : section === 'settings'
                ? m.dashboard_settings_description()
                : m.dashboard_account_description()}
          </p>

          {session.isPending || session.isFetching ? (
            <p className="mt-8 text-sm text-white/60" role="status">
              {m.dashboard_loading()}
            </p>
          ) : session.isError || !account ? (
            <div className="mt-8 rounded-2xl border border-white/10 p-5 text-sm text-white/70">
              <p>{m.dashboard_login_required()}</p>
              <Link
                to="/login"
                className="mt-4 inline-flex rounded-full bg-white px-4 py-2 font-semibold text-zinc-950"
              >
                {m.social_header_login()}
              </Link>
            </div>
          ) : section === 'user' ? (
            <section className="mt-8 rounded-2xl border border-white/10 bg-white/[.025] p-5 sm:p-7">
              <UserRound
                className="mb-5 text-sky-200"
                size={24}
                aria-hidden="true"
              />
              <h2 className="text-xl font-semibold">{account.displayName}</h2>
              <p className="mt-2 text-sm text-white/55">
                {m.dashboard_account_description()}
              </p>
              <form
                className="mt-7 grid max-w-xl gap-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end"
                onSubmit={(event) => {
                  event.preventDefault();
                  const name = displayName.trim();
                  if (csrfToken && name) {
                    updateProfile.mutate({ name, token: csrfToken });
                  }
                }}
              >
                <label className="grid gap-2 text-sm text-white/70">
                  {m.dashboard_public_name()}
                  <input
                    autoComplete="nickname"
                    maxLength={80}
                    minLength={1}
                    required
                    value={displayName}
                    onChange={(event) => {
                      updateProfile.reset();
                      setDisplayName(event.currentTarget.value);
                    }}
                    className="rounded-xl border border-white/15 bg-zinc-950 px-4 py-3 text-white outline-none focus:border-sky-300"
                  />
                </label>
                <button
                  type="submit"
                  disabled={
                    !csrfToken ||
                    updateProfile.isPending ||
                    !displayName.trim() ||
                    displayName.trim() === account.displayName
                  }
                  className="rounded-full border border-white/20 px-4 py-3 text-sm text-white/85 disabled:opacity-45"
                >
                  {m.dashboard_save_changes()}
                </button>
                {updateProfile.isError ? (
                  <p className="text-sm text-rose-200" role="alert">
                    {m.social_action_error()}
                  </p>
                ) : updateProfile.isSuccess ? (
                  <p className="text-sm text-emerald-200" role="status">
                    {m.dashboard_profile_saved()}
                  </p>
                ) : null}
              </form>
              <div className="mt-8 border-t border-white/10 pt-6">
                <h3 className="font-semibold">{m.dashboard_oauth_title()}</h3>
                <p className="mt-2 text-sm text-white/55">
                  {m.dashboard_oauth_description()}
                </p>
                <div className="mt-4 flex flex-wrap gap-3">
                  {(['google', 'github'] as const).map((provider) => (
                    <button
                      key={provider}
                      type="button"
                      disabled={linkProvider.isPending}
                      onClick={() => linkProvider.mutate(provider)}
                      className="rounded-full border border-white/20 px-4 py-2 text-sm disabled:opacity-45"
                    >
                      {m.dashboard_oauth_link({
                        provider: provider === 'google' ? 'Google' : 'GitHub',
                      })}
                    </button>
                  ))}
                </div>
                {linkProvider.isError || oauthResult === 'link_failed' ? (
                  <p role="alert" className="mt-3 text-sm text-rose-200">
                    {m.dashboard_oauth_error()}
                  </p>
                ) : null}
                {oauthResult === 'linked' ? (
                  <p role="status" className="mt-3 text-sm text-emerald-200">
                    {m.dashboard_oauth_success()}
                  </p>
                ) : null}
              </div>
            </section>
          ) : section === 'settings' ? (
            <section className="mt-8 rounded-2xl border border-white/10 bg-white/[.025] p-5 sm:p-7">
              <div
                className="grid max-w-xl gap-6"
                onChange={() => setLocationSaved(false)}
              >
                <label className="grid gap-2 text-sm text-white/70">
                  {m.dashboard_language_label()}
                  <select
                    value={getLocale()}
                    onChange={(event) => {
                      const locale = event.currentTarget.value;
                      if (locale === 'pt' || locale === 'en' || locale === 'es')
                        setLocale(locale);
                    }}
                    className="rounded-xl border border-white/15 bg-zinc-950 px-4 py-3 text-white outline-none focus:border-sky-300"
                  >
                    <option value="pt">{m.gallery_language_pt()}</option>
                    <option value="en">{m.gallery_language_en()}</option>
                    <option value="es" lang="es">
                      Español
                    </option>
                  </select>
                </label>
                <form
                  className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end"
                  onSubmit={(event) => {
                    event.preventDefault();
                    try {
                      const value = location.trim();
                      if (value)
                        window.localStorage.setItem(
                          LOCATION_STORAGE_KEY,
                          value,
                        );
                      else window.localStorage.removeItem(LOCATION_STORAGE_KEY);
                      setLocation(value);
                      setLocationSaved(true);
                    } catch {
                      setLocationSaved(false);
                    }
                  }}
                >
                  <label className="grid gap-2 text-sm text-white/70">
                    <span className="flex items-center gap-2">
                      <MapPin size={15} aria-hidden="true" />
                      {m.dashboard_location_label()}
                    </span>
                    <input
                      autoComplete="address-level2"
                      maxLength={100}
                      value={location}
                      onChange={(event) =>
                        setLocation(event.currentTarget.value)
                      }
                      placeholder={m.dashboard_location_placeholder()}
                      className="rounded-xl border border-white/15 bg-zinc-950 px-4 py-3 text-white outline-none focus:border-sky-300"
                    />
                  </label>
                  <button
                    type="submit"
                    className="rounded-full border border-white/20 px-4 py-3 text-sm text-white/85"
                  >
                    {m.dashboard_save_changes()}
                  </button>
                </form>
                <p
                  className="text-sm text-white/50"
                  role={locationSaved ? 'status' : undefined}
                >
                  {locationSaved
                    ? m.dashboard_location_saved()
                    : m.dashboard_location_description()}
                </p>
              </div>
            </section>
          ) : isSiteAdmin ? (
            <section className="mt-8 rounded-2xl border border-white/10 bg-white/[.025] p-5 sm:p-7">
              {accounts.isPending ? (
                <p className="mt-6 text-sm text-white/60" role="status">
                  {m.site_admin_loading()}
                </p>
              ) : accounts.isError ||
                deleteAccount.isError ||
                updateRoles.isError ? (
                <p className="mt-6 text-sm text-rose-200" role="alert">
                  {m.social_action_error()}
                </p>
              ) : null}
              <ul className="mt-4 divide-y divide-white/10">
                {accounts.data?.map((siteAccount) => (
                  <li
                    key={siteAccount.id}
                    className="grid gap-4 py-5 sm:grid-cols-[minmax(0,1fr)_auto_auto] sm:items-center"
                  >
                    <span className="min-w-0 text-sm text-white/85">
                      <span className="block truncate font-medium">
                        {siteAccount.displayName}
                      </span>
                      <span className="mt-1 block truncate text-xs text-white/50">
                        {siteAccount.email ?? m.site_account_no_email()}
                      </span>
                    </span>
                    <div className="flex flex-wrap items-center gap-2">
                      <label
                        className="sr-only"
                        htmlFor={`roles-${siteAccount.id}`}
                      >
                        {m.site_account_roles_label({
                          name: siteAccount.displayName,
                        })}
                      </label>
                      <select
                        id={`roles-${siteAccount.id}`}
                        multiple
                        value={roleDrafts[siteAccount.id] ?? siteAccount.roles}
                        onChange={(event) =>
                          setRoleDrafts((current) => ({
                            ...current,
                            [siteAccount.id]: Array.from(
                              event.currentTarget.selectedOptions,
                              (option) => option.value as SiteRole,
                            ),
                          }))
                        }
                        className="min-h-20 rounded-xl border border-white/15 bg-zinc-950 px-3 py-2 text-xs text-white"
                      >
                        <option value="member">{m.site_role_member()}</option>
                        <option value="moderator">
                          {m.site_role_moderator()}
                        </option>
                        <option value="site_admin">
                          {m.site_role_admin()}
                        </option>
                      </select>
                      <button
                        type="button"
                        disabled={!csrfToken || updateRoles.isPending}
                        onClick={() =>
                          csrfToken &&
                          updateRoles.mutate({
                            accountId: siteAccount.id,
                            roles:
                              roleDrafts[siteAccount.id] ?? siteAccount.roles,
                            token: csrfToken,
                          })
                        }
                        className="rounded-full border border-white/15 px-4 py-2 text-xs text-white/80 disabled:opacity-50"
                      >
                        {m.site_account_save_roles()}
                      </button>
                    </div>
                    <button
                      type="button"
                      disabled={!csrfToken || deleteAccount.isPending}
                      onClick={() =>
                        csrfToken &&
                        window.confirm(m.site_account_confirm_delete()) &&
                        deleteAccount.mutate({
                          accountId: siteAccount.id,
                          token: csrfToken,
                        })
                      }
                      className="justify-self-start rounded-full border border-rose-200/30 px-4 py-2 text-xs text-rose-100 disabled:opacity-50 sm:justify-self-end"
                    >
                      {m.site_account_delete()}
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
        </section>
      </div>
    </main>
  );
}
