import { createFileRoute } from '@tanstack/react-router';
import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { Eye, EyeOff, Search } from 'lucide-react';
import ReactMarkdown from 'react-markdown';
import rehypeSanitize from 'rehype-sanitize';
import remarkGfm from 'remark-gfm';
import { ForumMediaPicker } from '../components/ForumMediaPicker.js';
import { ForumMarkdownLink } from '../components/ForumMarkdownLink.js';
import { ForumSidebar } from '../components/ForumSidebar.js';
import {
  createForumComment,
  createForumPost,
  deleteForumPost,
  getForumComments,
  getForumPosts,
  getForumSession,
  logoutForumSession,
  loginEmailForumAccount,
  registerEmailForumAccount,
  ForumApiError,
  reportForumPost,
  startLocalForumSession,
  searchForum,
  getForumNotifications,
  getForumNotificationPreferences,
  setForumRelationship,
  markForumNotification,
  markAllForumNotificationsRead,
  updateForumNotificationPreferences,
  setForumPostInteraction,
  type ForumMedia,
  type ForumNotificationPreferences,
  type ForumSession,
} from '@baudeberries/api-client/graphql';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';

type ForumPostType = 'project' | 'insight' | 'question' | 'discussion';

export const Route = createFileRoute('/')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    const languagePath = isEnglish ? '/en' : '';
    return {
      meta: [
        { title: `${m.page_forum_title()} | Baú de Berries` },
        { name: 'description', content: m.page_forum_desc() },
        { name: 'robots', content: 'index, follow' },
        { property: 'og:title', content: m.page_forum_title() },
        { property: 'og:description', content: m.page_forum_desc() },
        { property: 'og:type', content: 'website' },
        { name: 'twitter:card', content: 'summary_large_image' },
        { name: 'twitter:title', content: m.page_forum_title() },
        { name: 'twitter:description', content: m.page_forum_desc() },
        {
          name: 'twitter:image',
          content: `https://www.baudeberries.com/social-card-forum-${locale}.png`,
        },
        {
          property: 'og:image',
          content: `https://www.baudeberries.com/social-card-forum-${locale}.png`,
        },
      ],
      links: [
        {
          rel: 'canonical',
          href: `https://forum.baudeberries.com${languagePath}/`,
        },
        {
          rel: 'alternate',
          hrefLang: 'pt-BR',
          href: 'https://forum.baudeberries.com/',
        },
        {
          rel: 'alternate',
          hrefLang: 'en',
          href: 'https://forum.baudeberries.com/en/',
        },
        {
          rel: 'alternate',
          hrefLang: 'x-default',
          href: 'https://forum.baudeberries.com/',
        },
      ],
    };
  },
  component: ForumPage,
});

function ForumPage() {
  const isEnglish = getLocale() === 'en';
  const queryClient = useQueryClient();
  const [ageConfirmed, setAgeConfirmed] = useState(false);
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [emailResult, setEmailResult] = useState<{
    localVerifyUrl: string | null;
  } | null>(null);
  const [emailMode, setEmailMode] = useState<'login' | 'register'>('login');
  const [showPassword, setShowPassword] = useState(false);
  const [showPasswordConfirmation, setShowPasswordConfirmation] =
    useState(false);
  const [emailFormError, setEmailFormError] = useState<string | null>(null);
  const [searchText, setSearchText] = useState('');
  const [activeSearch, setActiveSearch] = useState('');
  const [activeFeed, setActiveFeed] = useState<'recent' | 'following' | 'hot'>(
    'recent',
  );
  const [notificationFilter, setNotificationFilter] = useState<
    'all' | 'unread' | 'history'
  >('all');
  const [postInteractions, setPostInteractions] = useState<
    Record<string, boolean>
  >({});
  const [siteOrigin, setSiteOrigin] = useState('');
  useEffect(() => {
    setSiteOrigin(window.location.origin);
    if (new URLSearchParams(window.location.search).get('signup') === '1') {
      setEmailMode('register');
    }
  }, []);
  const [postBodyMarkdown, setPostBodyMarkdown] = useState('');
  const [mediaPickerKey, setMediaPickerKey] = useState(0);
  const postBodyRef = useRef<HTMLTextAreaElement>(null);
  const postBodyValueRef = useRef('');
  const posts = useInfiniteQuery({
    queryKey: ['forum-posts', activeSearch, activeFeed],
    queryFn: ({ pageParam }) =>
      getForumPosts({
        first: 10,
        after: pageParam,
        search: activeSearch,
        feed: activeFeed,
      }),
    initialPageParam: null as string | null,
    getNextPageParam: (lastPage) =>
      lastPage.pageInfo.hasNextPage ? lastPage.pageInfo.endCursor : undefined,
  });
  const session = useQuery({
    queryKey: ['forum-session'],
    queryFn: getForumSession,
  });
  const login = useMutation({
    mutationFn: (account: 'alice' | 'bob') => startLocalForumSession(account),
    onSuccess: (value) => queryClient.setQueryData(['forum-session'], value),
  });
  const emailRegister = useMutation({
    mutationFn: registerEmailForumAccount,
    onMutate: () => setEmailResult(null),
    onSuccess: (result) => setEmailResult(result),
  });
  const emailPasswordLogin = useMutation({
    mutationFn: loginEmailForumAccount,
    onSuccess: (value) => queryClient.setQueryData(['forum-session'], value),
  });
  const logout = useMutation({
    mutationFn: (csrfToken: string) => logoutForumSession(csrfToken),
    onSuccess: () =>
      queryClient.setQueryData<ForumSession>(['forum-session'], {
        account: null,
        csrfToken: null,
      }),
  });
  const publish = useMutation({
    mutationFn: ({
      title,
      bodyMarkdown,
      projectUrl,
      postType,
      topic,
      csrfToken,
    }: {
      title: string;
      bodyMarkdown: string;
      projectUrl?: string;
      postType: ForumPostType;
      topic: string;
      csrfToken: string;
    }) =>
      createForumPost(
        { title, bodyMarkdown, projectUrl, postType, topic },
        csrfToken,
      ),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ['forum-posts'] });
    },
  });
  const deletePost = useMutation({
    mutationFn: ({ postId, token }: { postId: string; token: string }) =>
      deleteForumPost(postId, token),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ['forum-posts'] });
    },
  });
  const currentAccount = session.data?.account ?? null;
  const csrfToken = session.data?.csrfToken ?? null;
  const currentHandle = currentAccount
    ? `member-${currentAccount.id.replaceAll('-', '').slice(-12)}`
    : null;
  const peopleSearch = useQuery({
    queryKey: ['forum-people-search', activeSearch],
    queryFn: () => searchForum(activeSearch),
    enabled: activeSearch.length >= 2,
  });
  const notifications = useInfiniteQuery({
    queryKey: ['forum-notifications', notificationFilter],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      getForumNotifications(20, pageParam, notificationFilter),
    getNextPageParam: (lastPage) =>
      lastPage.pageInfo.hasNextPage
        ? (lastPage.pageInfo.endCursor ?? undefined)
        : undefined,
    enabled: Boolean(currentAccount && csrfToken),
  });
  const notificationPreferences = useQuery({
    queryKey: ['forum-notification-preferences'],
    queryFn: getForumNotificationPreferences,
    enabled: Boolean(currentAccount && csrfToken),
  });
  const followAccount = useMutation({
    mutationFn: ({ id, following }: { id: string; following: boolean }) =>
      setForumRelationship(id, 'follow', !following, csrfToken ?? ''),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: ['forum-people-search'],
      });
    },
  });
  const notificationAction = useMutation({
    mutationFn: (notificationId: string) =>
      markForumNotification(notificationId, true, csrfToken ?? ''),
    onSuccess: async () =>
      queryClient.invalidateQueries({ queryKey: ['forum-notifications'] }),
  });
  const postInteraction = useMutation({
    mutationFn: ({
      postId,
      kind,
      enabled,
    }: {
      postId: string;
      kind: 'reaction' | 'bookmark' | 'repost';
      enabled: boolean;
    }) => setForumPostInteraction(postId, kind, enabled, csrfToken ?? ''),
    onSuccess: (_result, variables) =>
      setPostInteractions((current) => ({
        ...current,
        [`${variables.postId}:${variables.kind}`]: variables.enabled,
      })),
  });
  const allNotificationsAction = useMutation({
    mutationFn: () => markAllForumNotificationsRead(csrfToken ?? ''),
    onSuccess: async () =>
      queryClient.invalidateQueries({ queryKey: ['forum-notifications'] }),
  });
  const notificationPreferencesAction = useMutation({
    mutationFn: (preferences: ForumNotificationPreferences) =>
      updateForumNotificationPreferences(preferences, csrfToken ?? ''),
    onSuccess: (preferences) =>
      queryClient.setQueryData(['forum-notification-preferences'], preferences),
  });
  const apiOrigin = new URL(
    import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql',
  ).origin;
  const apiPath = new URL(
    import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql',
  ).pathname
    .replace(/\/$/, '')
    .replace(/\/graphql$/, '');
  const termsVersion = '2026-12-08';
  const oauthParameters = new URLSearchParams({
    ageConfirmed: '1',
    termsVersion,
    returnTo: siteOrigin,
  });
  const googleAuthUrl = `${apiOrigin}${apiPath}/auth/google/start?${oauthParameters}`;
  const githubAuthUrl = `${apiOrigin}${apiPath}/auth/github/start?${oauthParameters}`;

  return (
    <main className="min-h-screen bg-[#09090b] text-white lg:grid lg:grid-cols-[15rem_minmax(0,1fr)]">
      <ForumSidebar
        signedIn={Boolean(currentAccount && csrfToken)}
        profileHref={currentHandle ? `/profile/${currentHandle}` : null}
        onLoginClick={() => {
          setEmailMode('login');
          document
            .getElementById('forum-auth')
            ?.scrollIntoView({ behavior: 'smooth' });
        }}
        onRegisterClick={() => {
          setEmailMode('register');
          document
            .getElementById('forum-auth')
            ?.scrollIntoView({ behavior: 'smooth' });
        }}
      />
      <section className="mx-auto w-full max-w-5xl px-5 py-8 sm:px-8 sm:py-12">
        <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
          {m.page_forum_kicker()}
        </p>
        <h1 className="font-display mt-4 text-4xl font-semibold tracking-tight sm:text-5xl">
          {m.page_forum_hero_title()}
        </h1>
        <p className="mt-4 max-w-3xl text-base leading-7 text-white/65">
          {m.page_forum_hero_copy()}
        </p>

        <div className="mt-8 flex flex-wrap items-center gap-3">
          <p className="text-sm text-white/50">
            {m.forum_hero_supporting_copy()}
          </p>
        </div>

        <section
          id="forum-auth"
          className="mt-8 scroll-mt-8 rounded-2xl border border-white/10 bg-white/[.025] p-5 sm:p-6"
        >
          {session.isLoading ? (
            <p className="text-sm text-white/55" role="status">
              {m.forum_loading()}
            </p>
          ) : currentAccount && csrfToken ? (
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-3">
                {safeForumAvatarUrl(currentAccount.avatarUrl) ? (
                  <img
                    src={
                      safeForumAvatarUrl(currentAccount.avatarUrl) ?? undefined
                    }
                    alt=""
                    referrerPolicy="no-referrer"
                    className="size-10 rounded-full object-cover"
                  />
                ) : null}
                <p className="text-sm text-white">
                  {currentAccount.displayName}
                </p>
              </div>
              <button
                type="button"
                onClick={() => logout.mutate(csrfToken)}
                disabled={logout.isPending}
                className="text-sm text-white/60 underline underline-offset-4"
              >
                {m.forum_logout()}
              </button>
            </div>
          ) : (
            <div>
              <h2 className="text-lg font-semibold text-white">
                {m.forum_signin_title()}
              </h2>
              <p className="mt-2 text-sm text-white/55">
                {m.forum_login_required()}
              </p>
              <label className="mt-4 flex items-start gap-3 text-sm text-white/75">
                <input
                  type="checkbox"
                  checked={ageConfirmed}
                  onChange={(event) => setAgeConfirmed(event.target.checked)}
                  className="mt-1 accent-sky-300"
                />
                {m.forum_age_confirmation()}
              </label>
              <label className="mt-3 flex items-start gap-3 text-sm text-white/75">
                <input
                  type="checkbox"
                  checked={termsAccepted}
                  onChange={(event) =>
                    setTermsAccepted(event.currentTarget.checked)
                  }
                  className="mt-1 accent-sky-300"
                />
                <span>
                  {m.forum_terms_acceptance_prefix()}{' '}
                  <a
                    href={`https://www.baudeberries.com${isEnglish ? '/en' : ''}/terms`}
                    target="_blank"
                    rel="noreferrer"
                    className="text-sky-200 underline underline-offset-4"
                  >
                    {m.forum_terms_link()}
                  </a>
                  {m.forum_terms_acceptance_middle()}{' '}
                  <a
                    href={`https://www.baudeberries.com${isEnglish ? '/en' : ''}/privacy`}
                    target="_blank"
                    rel="noreferrer"
                    className="text-sky-200 underline underline-offset-4"
                  >
                    {m.privacy_page_title()}
                  </a>
                  .
                </span>
              </label>
              <div className="mt-4 flex flex-wrap gap-3">
                <a
                  href={
                    ageConfirmed && termsAccepted && siteOrigin
                      ? googleAuthUrl
                      : undefined
                  }
                  aria-disabled={!ageConfirmed || !termsAccepted || !siteOrigin}
                  onClick={(event) => {
                    if (!ageConfirmed || !termsAccepted || !siteOrigin)
                      event.preventDefault();
                  }}
                  className={`rounded-full px-4 py-2.5 text-sm font-semibold ${ageConfirmed && termsAccepted && siteOrigin ? 'bg-white text-zinc-950' : 'cursor-not-allowed bg-white/10 text-white/35'}`}
                >
                  {m.forum_login_with_google()}
                </a>
                <a
                  href={
                    ageConfirmed && termsAccepted && siteOrigin
                      ? githubAuthUrl
                      : undefined
                  }
                  aria-disabled={!ageConfirmed || !termsAccepted || !siteOrigin}
                  onClick={(event) => {
                    if (!ageConfirmed || !termsAccepted || !siteOrigin)
                      event.preventDefault();
                  }}
                  className={`rounded-full border px-4 py-2.5 text-sm ${ageConfirmed && termsAccepted && siteOrigin ? 'border-white/20 text-white' : 'cursor-not-allowed border-white/10 text-white/35'}`}
                >
                  {m.forum_login_with_github()}
                </a>
                {import.meta.env.DEV ? (
                  <>
                    <button
                      type="button"
                      onClick={() => login.mutate('alice')}
                      className="rounded-full border border-amber-200/20 px-4 py-2.5 text-sm text-amber-100"
                    >
                      {m.forum_local_login_alice()}
                    </button>
                    <button
                      type="button"
                      onClick={() => login.mutate('bob')}
                      className="rounded-full border border-amber-200/20 px-4 py-2.5 text-sm text-amber-100"
                    >
                      {m.forum_local_login_bob()}
                    </button>
                  </>
                ) : null}
              </div>
              <form
                className="mt-5 grid gap-3 border-t border-white/10 pt-5 sm:grid-cols-[1fr_1fr_auto]"
                onSubmit={(event) => {
                  event.preventDefault();
                  const data = new FormData(event.currentTarget);
                  const email = String(data.get('email') ?? '');
                  const password = String(data.get('password') ?? '');
                  if (emailMode === 'login') {
                    setEmailFormError(null);
                    emailPasswordLogin.mutate({ email, password });
                  } else {
                    if (!ageConfirmed || !termsAccepted) {
                      setEmailFormError(
                        !ageConfirmed
                          ? m.forum_age_required()
                          : m.forum_email_terms_required(),
                      );
                      return;
                    }
                    const confirmation = String(
                      data.get('passwordConfirmation') ?? '',
                    );
                    if (password !== confirmation) {
                      setEmailFormError(m.forum_password_confirmation_error());
                      return;
                    }
                    setEmailFormError(null);
                    emailRegister.mutate({
                      email,
                      password,
                      displayName: String(data.get('displayName') ?? ''),
                      ageConfirmed,
                      termsAccepted: true,
                      termsVersion,
                      confirmationSubject: m.forum_email_confirmation_subject(),
                      confirmationBody: m.forum_email_confirmation_body({
                        verificationUrl: '{verificationUrl}',
                      }),
                    });
                  }
                }}
              >
                {emailMode === 'register' ? (
                  <label className="text-sm text-white/70">
                    {m.forum_display_name_label()}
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
                  {m.forum_email_label()}
                  <input
                    name="email"
                    type="email"
                    autoComplete="email"
                    required
                    maxLength={254}
                    className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-black/25 px-3 text-white"
                  />
                </label>
                <label className="text-sm text-white/70">
                  {m.forum_password_label()}
                  <span className="mt-2 flex min-h-11 overflow-hidden rounded-xl border border-white/15 bg-black/25 focus-within:border-sky-200/60">
                    <input
                      name="password"
                      type={showPassword ? 'text' : 'password'}
                      autoComplete={
                        emailMode === 'login'
                          ? 'current-password'
                          : 'new-password'
                      }
                      required
                      minLength={12}
                      maxLength={1024}
                      className="min-w-0 flex-1 bg-transparent px-3 text-white outline-none"
                    />
                    <button
                      type="button"
                      onClick={() => setShowPassword((visible) => !visible)}
                      aria-label={
                        showPassword
                          ? m.forum_password_hide()
                          : m.forum_password_show()
                      }
                      aria-pressed={showPassword}
                      className="grid w-11 shrink-0 place-items-center text-white/60 hover:text-white"
                    >
                      {showPassword ? (
                        <EyeOff size={18} aria-hidden="true" />
                      ) : (
                        <Eye size={18} aria-hidden="true" />
                      )}
                    </button>
                  </span>
                </label>
                {emailMode === 'register' ? (
                  <label className="text-sm text-white/70">
                    {m.forum_password_confirmation_label()}
                    <span className="mt-2 flex min-h-11 overflow-hidden rounded-xl border border-white/15 bg-black/25 focus-within:border-sky-200/60">
                      <input
                        name="passwordConfirmation"
                        type={showPasswordConfirmation ? 'text' : 'password'}
                        autoComplete="new-password"
                        required
                        minLength={12}
                        maxLength={1024}
                        className="min-w-0 flex-1 bg-transparent px-3 text-white outline-none"
                      />
                      <button
                        type="button"
                        onClick={() =>
                          setShowPasswordConfirmation((visible) => !visible)
                        }
                        aria-label={
                          showPasswordConfirmation
                            ? m.forum_password_confirmation_hide()
                            : m.forum_password_confirmation_show()
                        }
                        aria-pressed={showPasswordConfirmation}
                        className="grid w-11 shrink-0 place-items-center text-white/60 hover:text-white"
                      >
                        {showPasswordConfirmation ? (
                          <EyeOff size={18} aria-hidden="true" />
                        ) : (
                          <Eye size={18} aria-hidden="true" />
                        )}
                      </button>
                    </span>
                  </label>
                ) : null}
                <button
                  type="submit"
                  disabled={
                    (emailMode === 'register' &&
                      (!ageConfirmed || !termsAccepted)) ||
                    emailRegister.isPending ||
                    emailPasswordLogin.isPending
                  }
                  className="self-end rounded-full border border-white/20 px-4 py-3 text-sm text-white disabled:opacity-40"
                >
                  {emailMode === 'login'
                    ? m.forum_email_login()
                    : m.forum_email_register()}
                </button>
              </form>
              <button
                type="button"
                onClick={() => {
                  setEmailMode(emailMode === 'login' ? 'register' : 'login');
                  setEmailResult(null);
                  setEmailFormError(null);
                  emailRegister.reset();
                  emailPasswordLogin.reset();
                }}
                className="mt-3 text-sm text-sky-200 underline underline-offset-4"
              >
                {emailMode === 'login'
                  ? m.forum_email_create_account()
                  : m.forum_email_existing_account()}
              </button>
              {emailFormError ||
              emailRegister.isError ||
              emailPasswordLogin.isError ? (
                <p role="alert" className="mt-3 text-sm text-rose-200">
                  {emailFormError ??
                    describeEmailError(
                      emailRegister.isError
                        ? emailRegister.error
                        : emailPasswordLogin.error,
                    )}
                </p>
              ) : null}
              {emailResult ? (
                <div
                  role="status"
                  aria-live="polite"
                  className="mt-4 rounded-xl border border-emerald-200/20 bg-emerald-200/[.06] p-4 text-sm leading-6 text-emerald-100"
                >
                  <p>{m.forum_email_sent()}</p>
                  {import.meta.env.DEV && emailResult.localVerifyUrl ? (
                    <a
                      className="mt-2 inline-block underline"
                      href={emailResult.localVerifyUrl}
                    >
                      {m.forum_email_test_link()}
                    </a>
                  ) : null}
                </div>
              ) : null}
            </div>
          )}
        </section>

        {currentAccount && csrfToken ? (
          <section
            id="forum-notifications"
            className="mt-5 scroll-mt-6 rounded-2xl border border-white/10 bg-white/[.025] p-5"
          >
            <div className="flex flex-wrap items-center justify-between gap-3">
              <h2 className="text-lg font-semibold text-white">
                {m.forum_nav_notifications()}{' '}
                {notifications.data?.pages[0]?.unreadCount
                  ? `(${notifications.data.pages[0].unreadCount})`
                  : ''}
              </h2>
              {notifications.data?.pages[0]?.unreadCount ? (
                <button
                  type="button"
                  onClick={() => allNotificationsAction.mutate()}
                  className="text-sm text-sky-200 underline underline-offset-4"
                >
                  {m.forum_notifications_mark_all()}
                </button>
              ) : null}
            </div>
            <div
              className="mt-4 flex flex-wrap gap-2"
              role="group"
              aria-label={m.forum_notifications_filters()}
            >
              {(['all', 'unread', 'history'] as const).map((filter) => (
                <button
                  key={filter}
                  type="button"
                  aria-pressed={notificationFilter === filter}
                  onClick={() => setNotificationFilter(filter)}
                  className={`rounded-full border px-3 py-1.5 text-xs ${notificationFilter === filter ? 'border-sky-200/60 bg-sky-200/10 text-sky-100' : 'border-white/15 text-white/65'}`}
                >
                  {filter === 'all'
                    ? m.forum_notifications_all()
                    : filter === 'unread'
                      ? m.forum_notifications_new()
                      : m.forum_notifications_history()}
                </button>
              ))}
            </div>
            {notifications.isError ? (
              <p role="alert" className="mt-3 text-sm text-rose-200">
                {m.forum_load_error()}
              </p>
            ) : null}
            {!notifications.data?.pages.some((page) => page.nodes.length) ? (
              <p className="mt-3 text-sm text-white/55">
                {m.forum_notifications_empty()}
              </p>
            ) : (
              <ul className="mt-3 space-y-3">
                {notifications.data?.pages
                  .flatMap((page) => page.nodes)
                  .map((item) => (
                    <li
                      key={item.id}
                      className="flex items-center justify-between gap-3 border-t border-white/10 pt-3 text-sm text-white/70"
                    >
                      <span>
                        {item.actor?.displayName ?? m.page_forum_title()}{' '}
                        {item.kind === 'follow'
                          ? m.forum_notification_follow()
                          : item.kind === 'comment'
                            ? m.forum_notification_comment()
                            : item.kind === 'mention'
                              ? m.forum_notification_mention()
                              : item.kind === 'reaction'
                                ? m.forum_notification_reaction()
                                : item.kind === 'repost'
                                  ? m.forum_notification_repost()
                                  : ''}
                      </span>
                      {!item.readAt ? (
                        <button
                          type="button"
                          onClick={() => notificationAction.mutate(item.id)}
                          className="shrink-0 text-xs text-sky-200 underline underline-offset-4"
                        >
                          {m.forum_notifications_mark_read()}
                        </button>
                      ) : null}
                    </li>
                  ))}
              </ul>
            )}
            {notifications.hasNextPage ? (
              <button
                type="button"
                onClick={() => void notifications.fetchNextPage()}
                disabled={notifications.isFetchingNextPage}
                className="mt-4 rounded-full border border-white/15 px-4 py-2 text-sm text-sky-100 disabled:opacity-50"
              >
                {notifications.isFetchingNextPage
                  ? m.forum_loading()
                  : m.forum_notifications_load_more()}
              </button>
            ) : null}
            <details className="mt-5 border-t border-white/10 pt-4">
              <summary className="cursor-pointer text-sm text-white/75">
                {m.forum_notifications_preferences()}
              </summary>
              <div className="mt-3 grid gap-2 text-sm text-white/70 sm:grid-cols-2">
                {(
                  [
                    ['followsEnabled', m.forum_notification_pref_follows()],
                    ['commentsEnabled', m.forum_notification_pref_comments()],
                    ['reactionsEnabled', m.forum_notification_pref_reactions()],
                    ['repostsEnabled', m.forum_notification_pref_reposts()],
                    ['mentionsEnabled', m.forum_notification_pref_mentions()],
                  ] as const
                ).map(([key, label]) => (
                  <label key={key} className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={notificationPreferences.data?.[key] ?? true}
                      disabled={notificationPreferencesAction.isPending}
                      onChange={(event) => {
                        const current = notificationPreferences.data;
                        if (current)
                          notificationPreferencesAction.mutate({
                            ...current,
                            [key]: event.currentTarget.checked,
                          });
                      }}
                    />
                    {label}
                  </label>
                ))}
              </div>
            </details>
          </section>
        ) : null}

        {currentAccount && csrfToken ? (
          <form
            id="forum-composer"
            className="mt-5 rounded-2xl border border-sky-200/15 bg-sky-200/[.035] p-5 sm:p-6"
            onSubmit={(event) => {
              event.preventDefault();
              const form = event.currentTarget;
              const data = new FormData(form);
              const projectUrl = String(data.get('projectUrl') ?? '').trim();
              publish.mutate(
                {
                  title: String(data.get('title') ?? ''),
                  bodyMarkdown: String(data.get('bodyMarkdown') ?? ''),
                  ...(projectUrl ? { projectUrl } : {}),
                  postType: String(
                    data.get('postType') ?? 'project',
                  ) as ForumPostType,
                  topic: String(data.get('topic') ?? 'games'),
                  csrfToken,
                },
                {
                  onSuccess: () => {
                    form.reset();
                    setPostBodyMarkdown('');
                    postBodyValueRef.current = '';
                    setMediaPickerKey((current) => current + 1);
                  },
                },
              );
            }}
          >
            <h2 className="text-lg font-semibold text-white">
              {m.forum_publish()}
            </h2>
            <label className="mt-4 block text-sm text-white/70">
              {m.forum_post_title_label()}
              <input
                name="title"
                required
                maxLength={120}
                className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-black/25 px-3 text-white outline-none focus:border-sky-200/60"
              />
            </label>
            <div className="mt-4 grid gap-4 sm:grid-cols-2">
              <label className="block text-sm text-white/70">
                {m.forum_post_type_label()}
                <select
                  name="postType"
                  defaultValue="project"
                  className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-zinc-950 px-3 text-white outline-none focus:border-sky-200/60"
                >
                  <option value="project">{m.forum_post_type_project()}</option>
                  <option value="insight">{m.forum_post_type_insight()}</option>
                  <option value="question">
                    {m.forum_post_type_question()}
                  </option>
                  <option value="discussion">
                    {m.forum_post_type_discussion()}
                  </option>
                </select>
              </label>
              <label className="block text-sm text-white/70">
                {m.forum_topic_label()}
                <select
                  name="topic"
                  defaultValue="games"
                  className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-zinc-950 px-3 text-white outline-none focus:border-sky-200/60"
                >
                  <option value="games">{m.forum_topic_games()}</option>
                  <option value="technology">
                    {m.forum_topic_technology()}
                  </option>
                </select>
              </label>
            </div>
            <label className="mt-4 block text-sm text-white/70">
              {m.forum_post_body_label()}
              <textarea
                name="bodyMarkdown"
                required
                maxLength={10000}
                rows={7}
                ref={postBodyRef}
                value={postBodyMarkdown}
                onChange={(event) => {
                  postBodyValueRef.current = event.currentTarget.value;
                  setPostBodyMarkdown(event.currentTarget.value);
                }}
                className="mt-2 w-full rounded-xl border border-white/15 bg-black/25 p-3 text-white outline-none focus:border-sky-200/60"
              />
              <span className="mt-2 block text-xs leading-5 text-white/45">
                {m.forum_post_markdown_hint()}
              </span>
            </label>
            {currentAccount && csrfToken ? (
              <ForumMediaPicker
                key={mediaPickerKey}
                accountId={currentAccount.id}
                csrfToken={csrfToken}
                onInsert={(media) =>
                  insertForumMediaMarkdown(
                    media,
                    postBodyValueRef.current,
                    postBodyRef.current,
                    (value) => {
                      postBodyValueRef.current = value;
                      setPostBodyMarkdown(value);
                    },
                  )
                }
              />
            ) : null}
            <label className="mt-4 block text-sm text-white/70">
              {m.forum_post_project_url_label()}
              <input
                name="projectUrl"
                type="url"
                pattern="https://.*"
                maxLength={2048}
                className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-black/25 px-3 text-white outline-none focus:border-sky-200/60"
              />
            </label>
            {publish.isError ? (
              <p className="mt-3 text-sm text-rose-200" role="alert">
                {m.forum_load_error()}
              </p>
            ) : null}
            <button
              type="submit"
              disabled={publish.isPending}
              className="mt-5 rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950 disabled:opacity-50"
            >
              {m.forum_publish()}
            </button>
          </form>
        ) : null}

        <form
          id="forum-search"
          role="search"
          className="mt-10 flex flex-col gap-3 rounded-2xl border border-white/10 bg-white/[.025] p-4 sm:flex-row"
          onSubmit={(event) => {
            event.preventDefault();
            const query = searchText.trim();
            setActiveSearch(query.length >= 2 ? query : '');
          }}
        >
          <label className="sr-only" htmlFor="forum-search-input">
            {m.forum_search_label()}
          </label>
          <span className="flex min-h-12 flex-1 items-center gap-3 rounded-xl border border-white/15 bg-black/25 px-4 text-white/45">
            <Search size={18} aria-hidden="true" />
            <input
              id="forum-search-input"
              type="search"
              value={searchText}
              onChange={(event) => setSearchText(event.target.value)}
              placeholder={m.forum_search_placeholder()}
              minLength={2}
              maxLength={100}
              className="w-full bg-transparent text-sm text-white outline-none placeholder:text-white/40"
            />
          </span>
          <button
            type="submit"
            className="min-h-12 rounded-xl bg-white px-5 text-sm font-semibold text-zinc-950"
          >
            {m.forum_search_button()}
          </button>
          {activeSearch ? (
            <button
              type="button"
              onClick={() => {
                setSearchText('');
                setActiveSearch('');
              }}
              className="min-h-12 rounded-xl border border-white/15 px-4 text-sm text-white/75"
            >
              {m.forum_search_clear()}
            </button>
          ) : null}
        </form>
        <div
          className="mt-4 flex flex-wrap gap-2"
          role="group"
          aria-label={m.forum_nav_feed()}
        >
          {(['recent', 'following', 'hot'] as const).map((feed) => (
            <button
              key={feed}
              type="button"
              onClick={() => setActiveFeed(feed)}
              disabled={feed === 'following' && !currentAccount}
              aria-pressed={activeFeed === feed}
              className={`rounded-full border px-4 py-2 text-sm disabled:opacity-40 ${activeFeed === feed ? 'border-sky-200/60 bg-sky-200/10 text-sky-100' : 'border-white/15 text-white/65'}`}
            >
              {feed === 'recent'
                ? m.forum_feed_recent()
                : feed === 'following'
                  ? m.forum_feed_following()
                  : m.forum_feed_hot()}
            </button>
          ))}
        </div>
        {activeSearch ? (
          <p className="mt-3 text-sm text-white/55">
            {m.forum_search_results({ query: activeSearch })}
          </p>
        ) : null}
        {activeSearch && peopleSearch.data?.people.length ? (
          <section className="mt-5 rounded-2xl border border-white/10 bg-white/[.025] p-5">
            <h2 className="text-sm font-semibold text-white">
              {m.forum_search_people()}
            </h2>
            <ul className="mt-3 grid gap-3 sm:grid-cols-2">
              {peopleSearch.data.people.map((person) => (
                <li
                  key={person.id}
                  className="flex items-center justify-between gap-3 rounded-xl border border-white/10 p-3"
                >
                  <a
                    href={`/profile/${encodeURIComponent(person.handle)}`}
                    className="min-w-0 text-sm text-sky-100 hover:underline"
                  >
                    {person.displayName}{' '}
                    <span className="text-white/45">@{person.handle}</span>
                  </a>
                  {currentAccount && currentAccount.id !== person.id ? (
                    <button
                      type="button"
                      onClick={() =>
                        followAccount.mutate({
                          id: person.id,
                          following: person.followedByViewer,
                        })
                      }
                      disabled={followAccount.isPending}
                      className="shrink-0 rounded-full border border-white/15 px-3 py-1.5 text-xs text-white/75"
                    >
                      {person.followedByViewer
                        ? m.forum_unfollow()
                        : m.forum_follow()}
                    </button>
                  ) : null}
                </li>
              ))}
            </ul>
          </section>
        ) : activeSearch && peopleSearch.isSuccess ? (
          <p className="mt-4 text-sm text-white/50">
            {m.forum_search_no_people()}
          </p>
        ) : null}

        {posts.isPending ? (
          <p className="mt-12 text-sm text-white/55" role="status">
            {m.forum_loading()}
          </p>
        ) : posts.isError ? (
          <div className="mt-12 rounded-2xl border border-rose-300/20 bg-rose-300/5 p-5">
            <p className="text-sm text-rose-100">{m.forum_load_error()}</p>
            <button
              type="button"
              onClick={() => void posts.refetch()}
              className="mt-3 text-sm text-sky-200 underline underline-offset-4"
            >
              {m.forum_retry()}
            </button>
          </div>
        ) : (
          <>
            <div id="feed" className="mt-12 scroll-mt-6 space-y-5">
              {posts.data.pages.flatMap((page) => page.nodes).length === 0 ? (
                <p className="rounded-2xl border border-white/10 bg-white/[.025] p-6 text-sm text-white/60">
                  {activeSearch ? m.forum_search_empty() : m.forum_empty()}
                </p>
              ) : (
                posts.data.pages
                  .flatMap((page) => page.nodes)
                  .map((post) => (
                    <article
                      key={post.id}
                      className="rounded-2xl border border-white/10 bg-white/[.025] p-6 sm:p-8"
                    >
                      <div className="flex flex-wrap items-start justify-between gap-3">
                        <div className="flex items-start gap-3">
                          {safeForumAvatarUrl(post.authorAvatarUrl) ? (
                            <img
                              src={
                                safeForumAvatarUrl(post.authorAvatarUrl) ??
                                undefined
                              }
                              alt=""
                              loading="lazy"
                              referrerPolicy="no-referrer"
                              className="size-10 rounded-full border border-white/10 object-cover"
                            />
                          ) : (
                            <span
                              aria-hidden="true"
                              className="grid size-10 place-items-center rounded-full bg-sky-300/10 text-sm font-semibold text-sky-100"
                            >
                              {post.authorDisplayName.slice(0, 1).toUpperCase()}
                            </span>
                          )}
                          <div>
                            <h2 className="font-display text-xl font-semibold text-white sm:text-2xl">
                              {post.title}
                            </h2>
                            <p className="mt-2 text-xs text-white/45">
                              {post.authorDisplayName} ·{' '}
                              {new Intl.DateTimeFormat(
                                isEnglish ? 'en' : 'pt-BR',
                                {
                                  dateStyle: 'medium',
                                },
                              ).format(
                                new Date(
                                  `${post.publishedAt.replace(' ', 'T')}Z`,
                                ),
                              )}
                            </p>
                          </div>
                        </div>
                        <div className="flex gap-4">
                          {(currentAccount?.roles.includes('site_admin') ||
                            currentAccount?.roles.includes('moderator') ||
                            currentAccount?.id === post.authorAccountId) &&
                          csrfToken ? (
                            <button
                              type="button"
                              onClick={() =>
                                window.confirm(m.forum_delete_post_confirm()) &&
                                deletePost.mutate({
                                  postId: post.id,
                                  token: csrfToken,
                                })
                              }
                              disabled={deletePost.isPending}
                              className="text-sm text-rose-200 underline underline-offset-4 disabled:opacity-50"
                            >
                              {m.forum_delete_post()}
                            </button>
                          ) : null}
                          {post.projectUrl ? (
                            <a
                              href={post.projectUrl}
                              target="_blank"
                              rel="noopener noreferrer"
                              className="text-sm text-sky-200 underline underline-offset-4"
                            >
                              {m.forum_view_project()}
                            </a>
                          ) : null}
                        </div>
                      </div>
                      <div className="forum-prose mt-6">
                        <ReactMarkdown
                          remarkPlugins={[remarkGfm]}
                          rehypePlugins={[rehypeSanitize]}
                          components={{
                            h1: ({ children }) => (
                              <h3 className="mt-6 text-xl font-semibold text-white">
                                {children}
                              </h3>
                            ),
                            h2: ({ children }) => (
                              <h3 className="mt-5 text-lg font-semibold text-white">
                                {children}
                              </h3>
                            ),
                            p: ({ children }) => (
                              <p className="mt-3 text-sm leading-7 text-white/70">
                                {children}
                              </p>
                            ),
                            ul: ({ children }) => (
                              <ul className="mt-3 list-disc space-y-1 pl-5 text-sm leading-7 text-white/70">
                                {children}
                              </ul>
                            ),
                            ol: ({ children }) => (
                              <ol className="mt-3 list-decimal space-y-1 pl-5 text-sm leading-7 text-white/70">
                                {children}
                              </ol>
                            ),
                            a: ({ href, children }) => (
                              <ForumMarkdownLink href={href}>
                                {children}
                              </ForumMarkdownLink>
                            ),
                            img: ({ src, alt }) => {
                              const imageUrl = safeForumImageUrl(
                                src,
                                apiOrigin,
                              );
                              if (!imageUrl) return null;
                              return (
                                <img
                                  src={imageUrl}
                                  alt={alt ?? ''}
                                  loading="lazy"
                                  decoding="async"
                                  className="my-5 max-h-[32rem] w-auto max-w-full rounded-xl border border-white/10 object-contain"
                                />
                              );
                            },
                            code: ({ children }) => (
                              <code className="rounded bg-black/30 px-1.5 py-0.5 text-sky-100">
                                {children}
                              </code>
                            ),
                            blockquote: ({ children }) => (
                              <blockquote className="mt-4 border-l-2 border-sky-200/40 pl-4 text-white/55">
                                {children}
                              </blockquote>
                            ),
                          }}
                        >
                          {post.bodyMarkdown}
                        </ReactMarkdown>
                      </div>
                      {currentAccount && csrfToken ? (
                        <div className="mt-5 flex flex-wrap gap-2 border-t border-white/10 pt-4">
                          {(['reaction', 'repost', 'bookmark'] as const).map(
                            (kind) => {
                              const key = `${post.id}:${kind}`;
                              const active = postInteractions[key] ?? false;
                              return (
                                <button
                                  key={kind}
                                  type="button"
                                  onClick={() =>
                                    postInteraction.mutate({
                                      postId: post.id,
                                      kind,
                                      enabled: !active,
                                    })
                                  }
                                  disabled={postInteraction.isPending}
                                  aria-pressed={active}
                                  className={`rounded-full border px-3 py-2 text-xs ${active ? 'border-sky-200/50 bg-sky-200/10 text-sky-100' : 'border-white/15 text-white/65'}`}
                                >
                                  {kind === 'reaction'
                                    ? active
                                      ? m.forum_remove_reaction()
                                      : m.forum_react()
                                    : kind === 'repost'
                                      ? active
                                        ? m.forum_unrepost()
                                        : m.forum_repost()
                                      : active
                                        ? m.forum_unsave_post()
                                        : m.forum_save_post()}
                                </button>
                              );
                            },
                          )}
                        </div>
                      ) : null}
                      {deletePost.isError ? (
                        <p className="mt-3 text-sm text-rose-200" role="alert">
                          {m.forum_action_error()}
                        </p>
                      ) : null}
                      <ForumConversation
                        postId={post.id}
                        account={currentAccount}
                        csrfToken={csrfToken}
                      />
                    </article>
                  ))
              )}
            </div>
            {posts.hasNextPage ? (
              <button
                type="button"
                onClick={() => void posts.fetchNextPage()}
                disabled={posts.isFetchingNextPage}
                className="mt-7 rounded-full border border-white/15 px-5 py-3 text-sm text-white transition hover:border-sky-200/50 disabled:opacity-50"
              >
                {posts.isFetchingNextPage
                  ? m.forum_loading()
                  : m.forum_load_more()}
              </button>
            ) : null}
          </>
        )}
      </section>
    </main>
  );
}

function ForumConversation({
  postId,
  account,
  csrfToken,
}: {
  postId: string;
  account: ForumSession['account'];
  csrfToken: string | null;
}) {
  const queryClient = useQueryClient();
  const comments = useQuery({
    queryKey: ['forum-comments', postId],
    queryFn: () => getForumComments(postId),
  });
  const commentMutation = useMutation({
    mutationFn: (bodyMarkdown: string) =>
      createForumComment(postId, bodyMarkdown, csrfToken ?? ''),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: ['forum-comments', postId],
      });
    },
  });
  const reportMutation = useMutation({
    mutationFn: (reason: string) =>
      reportForumPost(postId, reason, csrfToken ?? ''),
  });
  const reportSubject = encodeURIComponent(m.forum_report_email_subject());
  const reportBody = encodeURIComponent(m.forum_report_email_body());

  return (
    <section className="mt-8 border-t border-white/10 pt-5">
      <h3 className="text-sm font-semibold text-white">
        {m.forum_comments_title()}
      </h3>
      {comments.isPending ? (
        <p className="mt-3 text-xs text-white/45" role="status">
          {m.forum_loading()}
        </p>
      ) : comments.isError ? (
        <p className="mt-3 text-xs text-rose-200" role="alert">
          {m.forum_load_error()}
        </p>
      ) : comments.data.length === 0 ? (
        <p className="mt-3 text-xs text-white/45">{m.forum_no_comments()}</p>
      ) : (
        <ul className="mt-4 space-y-4">
          {comments.data.map((comment) => (
            <li key={comment.id} className="border-l border-white/10 pl-4">
              <p className="text-xs text-white/45">
                {comment.authorDisplayName} ·{' '}
                {new Intl.DateTimeFormat(
                  getLocale() === 'en' ? 'en' : 'pt-BR',
                  {
                    dateStyle: 'medium',
                  },
                ).format(new Date(`${comment.createdAt.replace(' ', 'T')}Z`))}
              </p>
              <div className="forum-prose mt-1">
                <ReactMarkdown
                  remarkPlugins={[remarkGfm]}
                  rehypePlugins={[rehypeSanitize]}
                  components={{
                    a: ({ href, children }) => (
                      <ForumMarkdownLink href={href}>
                        {children}
                      </ForumMarkdownLink>
                    ),
                  }}
                >
                  {comment.bodyMarkdown}
                </ReactMarkdown>
              </div>
            </li>
          ))}
        </ul>
      )}

      {account && csrfToken ? (
        <div className="mt-5 grid gap-4 lg:grid-cols-2">
          <form
            onSubmit={(event) => {
              event.preventDefault();
              const form = event.currentTarget;
              const data = new FormData(form);
              commentMutation.mutate(String(data.get('comment') ?? ''), {
                onSuccess: () => form.reset(),
              });
            }}
          >
            <label className="block text-xs text-white/60">
              {m.forum_comment_label()}
              <textarea
                name="comment"
                required
                maxLength={5000}
                rows={3}
                className="mt-2 w-full rounded-xl border border-white/10 bg-black/20 p-3 text-sm text-white outline-none focus:border-sky-200/50"
              />
            </label>
            <button
              type="submit"
              disabled={commentMutation.isPending}
              className="mt-2 rounded-full border border-white/15 px-4 py-2 text-xs text-white disabled:opacity-50"
            >
              {m.forum_comment_submit()}
            </button>
            {commentMutation.isSuccess ? (
              <p className="mt-2 text-xs text-emerald-200" role="status">
                {m.forum_comment_success()}
              </p>
            ) : null}
            {commentMutation.isError ? (
              <p className="mt-2 text-xs text-rose-200" role="alert">
                {m.forum_action_error()}
              </p>
            ) : null}
          </form>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              const form = event.currentTarget;
              const data = new FormData(form);
              reportMutation.mutate(String(data.get('reason') ?? ''), {
                onSuccess: () => form.reset(),
              });
            }}
          >
            <label className="block text-xs text-white/60">
              {m.forum_report_reason_label()}
              <textarea
                name="reason"
                required
                minLength={5}
                maxLength={1000}
                rows={3}
                className="mt-2 w-full rounded-xl border border-white/10 bg-black/20 p-3 text-sm text-white outline-none focus:border-sky-200/50"
              />
            </label>
            <button
              type="submit"
              disabled={reportMutation.isPending}
              className="mt-2 rounded-full border border-rose-200/20 px-4 py-2 text-xs text-rose-100 disabled:opacity-50"
            >
              {m.forum_report_submit()}
            </button>
            {reportMutation.isSuccess ? (
              <p className="mt-2 text-xs text-emerald-200" role="status">
                {m.forum_report_success()}
              </p>
            ) : null}
            {reportMutation.isError ? (
              <p className="mt-2 text-xs text-rose-200" role="alert">
                {m.forum_action_error()}
              </p>
            ) : null}
          </form>
        </div>
      ) : (
        <a
          href={`mailto:bruno.soarxz@gmail.com?subject=${reportSubject}&body=${reportBody}`}
          className="mt-4 inline-block text-xs text-white/45 underline underline-offset-4"
        >
          {m.forum_report_post()}
        </a>
      )}
    </section>
  );
}

function safeForumAvatarUrl(value: string | null): string | null {
  if (!value) return null;
  try {
    const url = new URL(value);
    const approvedHosts = new Set([
      'lh3.googleusercontent.com',
      'avatars.githubusercontent.com',
      'github.com',
    ]);
    return url.protocol === 'https:' && approvedHosts.has(url.hostname)
      ? url.href
      : null;
  } catch {
    return null;
  }
}

function describeEmailError(error: unknown): string {
  if (error instanceof ForumApiError) {
    if (error.code === 'TERMS_REQUIRED') return m.forum_email_terms_error();
    if (error.code === 'AGE_CONFIRMATION_REQUIRED')
      return m.forum_age_required();
    if (error.code === 'INVALID_CREDENTIALS' || error.status === 401)
      return m.forum_email_invalid_credentials();
    if (error.code === 'EMAIL_DELIVERY_UNAVAILABLE')
      return m.forum_email_delivery_error();
    if (error.status === 429) return m.forum_email_rate_limit();
    if (error.status >= 500 || error.code === 'UNAVAILABLE')
      return m.forum_email_service_error();
    if (error.status === 403 || error.status === 404)
      return m.forum_email_configuration_error();
    if (error.status === 400 || error.status === 413)
      return m.forum_email_input_error();
  }
  if (error instanceof TypeError) return m.forum_email_network_error();
  return m.forum_email_unexpected_error();
}

function safeForumImageUrl(
  value: string | undefined,
  apiOrigin: string,
): string | null {
  if (!value) return null;
  if (value.startsWith('/') && !value.startsWith('//')) {
    if (value.includes('\\') || value.includes('?') || value.includes('#')) {
      return null;
    }
    if (
      value.split('/').some((segment) => segment === '.' || segment === '..')
    ) {
      return null;
    }
    return /^\/(?:images\/platform|brand\/banners\/assets)\/[a-z0-9._/-]+\.(?:png|webp|jpe?g|avif)$/i.test(
      value,
    )
      ? new URL(value, 'https://www.baudeberries.com').href
      : null;
  }
  if (value.includes('\\')) {
    return null;
  }
  try {
    const url = new URL(value);
    const trustedOrigins = new Set([
      apiOrigin,
      'https://api.baudeberries.com',
      'http://localhost:8787',
    ]);
    return trustedOrigins.has(url.origin) &&
      /^\/forum\/media\/[0-9a-f-]{36}$/i.test(url.pathname) &&
      !url.search &&
      !url.hash
      ? url.href
      : null;
  } catch {
    return null;
  }
}

function insertForumMediaMarkdown(
  media: ForumMedia,
  currentValue: string,
  textarea: HTMLTextAreaElement | null,
  setValue: (value: string) => void,
) {
  const altText = media.originalName.replaceAll(']', '').replaceAll('\\', '');
  const markdown = `![${altText}](${media.url})`;
  const start = textarea?.selectionStart ?? currentValue.length;
  const end = textarea?.selectionEnd ?? currentValue.length;
  const prefix = currentValue.slice(0, start);
  const suffix = currentValue.slice(end);
  const before = prefix && !prefix.endsWith('\n') ? '\n\n' : '';
  const after = suffix && !suffix.startsWith('\n') ? '\n\n' : '';
  const nextValue = `${prefix}${before}${markdown}${after}${suffix}`;
  const caret = prefix.length + before.length + markdown.length;
  setValue(nextValue);
  requestAnimationFrame(() => {
    textarea?.focus();
    textarea?.setSelectionRange(caret, caret);
  });
}
