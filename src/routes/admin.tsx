import { createFileRoute } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { SiteHeader } from '../components/SiteHeader.js';
import {
  deleteSiteAccount,
  getForumSession,
  getSiteAccounts,
  updateSiteAccountRoles,
  type ForumSession,
  type SiteRole,
} from '../lib/graphql/operations.js';
import { m } from '../paraglide/messages.js';

export const Route = createFileRoute('/admin')({
  head: () => ({
    meta: [{ name: 'robots', content: 'noindex, nofollow' }],
  }),
  component: SiteAdminPage,
});

function SiteAdminPage() {
  const queryClient = useQueryClient();
  const [roleDrafts, setRoleDrafts] = useState<Record<string, SiteRole[]>>({});
  const session = useQuery({
    queryKey: ['forum-session'],
    queryFn: getForumSession,
  });
  const isSiteAdmin =
    session.data?.account?.roles.includes('site_admin') === true;
  const accounts = useQuery({
    queryKey: ['site-accounts'],
    queryFn: getSiteAccounts,
    enabled: isSiteAdmin,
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
        queryClient.invalidateQueries({ queryKey: ['forum-session'] }),
      ]);
    },
  });
  const deleteAccount = useMutation({
    mutationFn: ({ accountId, token }: { accountId: string; token: string }) =>
      deleteSiteAccount(accountId, token),
    onSuccess: async (_result, variables) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ['site-accounts'] }),
        queryClient.invalidateQueries({ queryKey: ['forum-posts'] }),
      ]);
      if (session.data?.account?.id === variables.accountId) {
        queryClient.setQueryData<ForumSession>(['forum-session'], {
          account: null,
          csrfToken: null,
        });
      }
    },
  });
  const csrfToken = session.data?.csrfToken ?? null;

  return (
    <main className="min-h-screen bg-[#09090b] text-white">
      <SiteHeader activePath="/admin" />
      <section className="mx-auto max-w-5xl px-5 py-12 sm:px-8 sm:py-16">
        <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
          {m.site_admin_nav()}
        </p>
        <h1 className="font-display mt-4 text-4xl font-semibold tracking-tight sm:text-5xl">
          {m.site_admin_title()}
        </h1>
        <p className="mt-4 max-w-3xl text-base leading-7 text-white/65">
          {m.site_admin_description()}
        </p>

        {session.isPending ? (
          <p className="mt-10 text-sm text-white/60" role="status">
            {m.site_admin_loading()}
          </p>
        ) : !session.data?.account ? (
          <p className="mt-10 rounded-2xl border border-white/10 p-5 text-sm text-white/70">
            {m.site_admin_login_required()}
          </p>
        ) : !isSiteAdmin ? (
          <p className="mt-10 rounded-2xl border border-rose-200/20 bg-rose-200/[.04] p-5 text-sm text-rose-100">
            {m.site_admin_access_denied()}
          </p>
        ) : (
          <section className="mt-10 rounded-2xl border border-white/10 bg-white/[.025] p-5 sm:p-7">
            {accounts.isPending ? (
              <p className="text-sm text-white/60" role="status">
                {m.site_admin_loading()}
              </p>
            ) : accounts.isError ||
              deleteAccount.isError ||
              updateRoles.isError ? (
              <p className="text-sm text-rose-200" role="alert">
                {m.forum_action_error()}
              </p>
            ) : null}
            <ul className="divide-y divide-white/10">
              {accounts.data?.map((account) => (
                <li
                  key={account.id}
                  className="grid gap-4 py-5 sm:grid-cols-[minmax(0,1fr)_auto_auto] sm:items-center"
                >
                  <span className="min-w-0 text-sm text-white/85">
                    <span className="block truncate font-medium">
                      {account.displayName}
                    </span>
                    <span className="mt-1 block truncate text-xs text-white/50">
                      {account.email ?? m.site_account_no_email()}
                    </span>
                  </span>
                  <div className="flex flex-wrap items-center gap-3">
                    <label
                      className="sr-only"
                      htmlFor={`site-roles-${account.id}`}
                    >
                      {m.site_account_roles_label({
                        name: account.displayName,
                      })}
                    </label>
                    <select
                      id={`site-roles-${account.id}`}
                      multiple
                      value={roleDrafts[account.id] ?? account.roles}
                      onChange={(event) =>
                        setRoleDrafts((drafts) => ({
                          ...drafts,
                          [account.id]: Array.from(
                            event.currentTarget.selectedOptions,
                            (option) => option.value as SiteRole,
                          ),
                        }))
                      }
                      className="min-h-20 rounded-xl border border-white/15 bg-black/30 px-3 py-2 text-xs text-white"
                    >
                      <option value="member">{m.site_role_member()}</option>
                      <option value="moderator">
                        {m.site_role_moderator()}
                      </option>
                      <option value="site_admin">{m.site_role_admin()}</option>
                    </select>
                    <button
                      type="button"
                      disabled={!csrfToken || updateRoles.isPending}
                      onClick={() =>
                        csrfToken &&
                        updateRoles.mutate({
                          accountId: account.id,
                          roles: roleDrafts[account.id] ?? account.roles,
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
                        accountId: account.id,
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
        )}
      </section>
    </main>
  );
}
