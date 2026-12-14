import { createFileRoute } from '@tanstack/react-router';
import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { Search } from 'lucide-react';
import ReactMarkdown from 'react-markdown';
import rehypeSanitize from 'rehype-sanitize';
import remarkGfm from 'remark-gfm';
import { SocialMediaPicker } from '../components/SocialMediaPicker.js';
import { SocialMarkdownLink } from '../components/SocialMarkdownLink.js';
import { SocialSidebar } from '../components/SocialSidebar.js';
import {
  createSocialComment,
  createSocialPost,
  deleteSocialPost,
  getSocialComments,
  getSocialPosts,
  getAccountSession,
  reportSocialPost,
  searchSocial,
  getSocialNotifications,
  getSocialNotificationPreferences,
  setSocialRelationship,
  markSocialNotification,
  markAllSocialNotificationsRead,
  updateSocialNotificationPreferences,
  setSocialPostInteraction,
  type SocialMedia,
  type SocialNotificationPreferences,
  type AccountSession,
} from '@baudeberries/api-client/graphql';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { accountAppHref, currentAccountAppOrigin } from '../lib/account-app.js';

type SocialPostType = 'project' | 'insight' | 'question' | 'discussion';

export const Route = createFileRoute('/')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    const languagePath = isEnglish ? '/en' : '';
    return {
      meta: [
        { title: `${m.page_social_title()} | Baú de Berries` },
        { name: 'description', content: m.page_social_desc() },
        { name: 'robots', content: 'index, follow' },
        { property: 'og:title', content: m.page_social_title() },
        { property: 'og:description', content: m.page_social_desc() },
        { property: 'og:type', content: 'website' },
        { name: 'twitter:card', content: 'summary_large_image' },
        { name: 'twitter:title', content: m.page_social_title() },
        { name: 'twitter:description', content: m.page_social_desc() },
        {
          name: 'twitter:image',
          content: `https://www.baudeberries.com/social-card-social-${locale}.png`,
        },
        {
          property: 'og:image',
          content: `https://www.baudeberries.com/social-card-social-${locale}.png`,
        },
      ],
      links: [
        {
          rel: 'canonical',
          href: `https://social.baudeberries.com${languagePath}/`,
        },
        {
          rel: 'alternate',
          hrefLang: 'pt-BR',
          href: 'https://social.baudeberries.com/',
        },
        {
          rel: 'alternate',
          hrefLang: 'en',
          href: 'https://social.baudeberries.com/en/',
        },
        {
          rel: 'alternate',
          hrefLang: 'x-default',
          href: 'https://social.baudeberries.com/',
        },
      ],
    };
  },
  component: SocialPage,
});

function SocialPage() {
  const isEnglish = getLocale() === 'en';
  const apiOrigin = new URL(
    import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql',
  ).origin;
  const queryClient = useQueryClient();
  const [mediaPickerKey, setMediaPickerKey] = useState(0);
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
  const [postBodyMarkdown, setPostBodyMarkdown] = useState('');
  const postBodyRef = useRef<HTMLTextAreaElement>(null);
  const postBodyValueRef = useRef('');
  const posts = useInfiniteQuery({
    queryKey: ['social-posts', activeSearch, activeFeed],
    queryFn: ({ pageParam }) =>
      getSocialPosts({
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
    queryKey: ['account-session'],
    queryFn: getAccountSession,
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
      postType: SocialPostType;
      topic: string;
      csrfToken: string;
    }) =>
      createSocialPost(
        { title, bodyMarkdown, projectUrl, postType, topic },
        csrfToken,
      ),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ['social-posts'] });
    },
  });
  const deletePost = useMutation({
    mutationFn: ({ postId, token }: { postId: string; token: string }) =>
      deleteSocialPost(postId, token),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ['social-posts'] });
    },
  });
  const currentAccount = session.data?.account ?? null;
  const csrfToken = session.data?.csrfToken ?? null;
  const currentHandle = currentAccount
    ? `member-${currentAccount.id.replaceAll('-', '').slice(-12)}`
    : null;
  const peopleSearch = useQuery({
    queryKey: ['social-people-search', activeSearch],
    queryFn: () => searchSocial(activeSearch),
    enabled: activeSearch.length >= 2,
  });
  const notifications = useInfiniteQuery({
    queryKey: ['social-notifications', notificationFilter],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      getSocialNotifications(20, pageParam, notificationFilter),
    getNextPageParam: (lastPage) =>
      lastPage.pageInfo.hasNextPage
        ? (lastPage.pageInfo.endCursor ?? undefined)
        : undefined,
    enabled: Boolean(currentAccount && csrfToken),
  });
  const notificationPreferences = useQuery({
    queryKey: ['social-notification-preferences'],
    queryFn: getSocialNotificationPreferences,
    enabled: Boolean(currentAccount && csrfToken),
  });
  const followAccount = useMutation({
    mutationFn: ({ id, following }: { id: string; following: boolean }) =>
      setSocialRelationship(id, 'follow', !following, csrfToken ?? ''),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: ['social-people-search'],
      });
    },
  });
  const notificationAction = useMutation({
    mutationFn: (notificationId: string) =>
      markSocialNotification(notificationId, true, csrfToken ?? ''),
    onSuccess: async () =>
      queryClient.invalidateQueries({ queryKey: ['social-notifications'] }),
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
    }) => setSocialPostInteraction(postId, kind, enabled, csrfToken ?? ''),
    onSuccess: (_result, variables) =>
      setPostInteractions((current) => ({
        ...current,
        [`${variables.postId}:${variables.kind}`]: variables.enabled,
      })),
  });
  const allNotificationsAction = useMutation({
    mutationFn: () => markAllSocialNotificationsRead(csrfToken ?? ''),
    onSuccess: async () =>
      queryClient.invalidateQueries({ queryKey: ['social-notifications'] }),
  });
  const notificationPreferencesAction = useMutation({
    mutationFn: (preferences: SocialNotificationPreferences) =>
      updateSocialNotificationPreferences(preferences, csrfToken ?? ''),
    onSuccess: (preferences) =>
      queryClient.setQueryData(
        ['social-notification-preferences'],
        preferences,
      ),
  });
  return (
    <main className="min-h-screen bg-[#09090b] text-white lg:grid lg:grid-cols-[15rem_minmax(0,1fr)]">
      <SocialSidebar
        signedIn={Boolean(currentAccount && csrfToken)}
        profileHref={currentHandle ? `/profile/${currentHandle}` : null}
      />
      <section className="mx-auto w-full max-w-5xl px-5 py-8 sm:px-8 sm:py-12">
        <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
          {m.page_social_kicker()}
        </p>
        <h1 className="font-display mt-4 text-4xl font-semibold tracking-tight sm:text-5xl">
          {m.page_social_hero_title()}
        </h1>
        <p className="mt-4 max-w-3xl text-base leading-7 text-white/65">
          {m.page_social_hero_copy()}
        </p>

        <p className="mt-8 max-w-3xl text-sm text-white/50">
          {m.social_hero_supporting_copy()}
        </p>
        {!currentAccount ? (
          <div className="mt-5 flex flex-wrap gap-3">
            <a
              href={accountAppHref(
                '/login',
                typeof window === 'undefined'
                  ? undefined
                  : window.location.href,
              )}
              className="rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950"
            >
              {m.social_header_login()}
            </a>
            <a
              href={accountAppHref(
                '/register',
                typeof window === 'undefined'
                  ? undefined
                  : window.location.href,
              )}
              className="rounded-full border border-white/20 px-5 py-3 text-sm text-white"
            >
              {m.social_header_register()}
            </a>
          </div>
        ) : null}

        {currentAccount && csrfToken ? (
          <section
            id="social-notifications"
            className="mt-5 scroll-mt-6 rounded-2xl border border-white/10 bg-white/[.025] p-5"
          >
            <div className="flex flex-wrap items-center justify-between gap-3">
              <h2 className="text-lg font-semibold text-white">
                {m.social_nav_notifications()}{' '}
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
                  {m.social_notifications_mark_all()}
                </button>
              ) : null}
            </div>
            <div
              className="mt-4 flex flex-wrap gap-2"
              role="group"
              aria-label={m.social_notifications_filters()}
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
                    ? m.social_notifications_all()
                    : filter === 'unread'
                      ? m.social_notifications_new()
                      : m.social_notifications_history()}
                </button>
              ))}
            </div>
            {notifications.isError ? (
              <p role="alert" className="mt-3 text-sm text-rose-200">
                {m.social_load_error()}
              </p>
            ) : null}
            {!notifications.data?.pages.some((page) => page.nodes.length) ? (
              <p className="mt-3 text-sm text-white/55">
                {m.social_notifications_empty()}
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
                        {item.actor?.displayName ?? m.page_social_title()}{' '}
                        {item.kind === 'follow'
                          ? m.social_notification_follow()
                          : item.kind === 'comment'
                            ? m.social_notification_comment()
                            : item.kind === 'mention'
                              ? m.social_notification_mention()
                              : item.kind === 'reaction'
                                ? m.social_notification_reaction()
                                : item.kind === 'repost'
                                  ? m.social_notification_repost()
                                  : ''}
                      </span>
                      {!item.readAt ? (
                        <button
                          type="button"
                          onClick={() => notificationAction.mutate(item.id)}
                          className="shrink-0 text-xs text-sky-200 underline underline-offset-4"
                        >
                          {m.social_notifications_mark_read()}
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
                  ? m.social_loading()
                  : m.social_notifications_load_more()}
              </button>
            ) : null}
            <details className="mt-5 border-t border-white/10 pt-4">
              <summary className="cursor-pointer text-sm text-white/75">
                {m.social_notifications_preferences()}
              </summary>
              <div className="mt-3 grid gap-2 text-sm text-white/70 sm:grid-cols-2">
                {(
                  [
                    ['followsEnabled', m.social_notification_pref_follows()],
                    ['commentsEnabled', m.social_notification_pref_comments()],
                    [
                      'reactionsEnabled',
                      m.social_notification_pref_reactions(),
                    ],
                    ['repostsEnabled', m.social_notification_pref_reposts()],
                    ['mentionsEnabled', m.social_notification_pref_mentions()],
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
            id="social-composer"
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
                  ) as SocialPostType,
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
              {m.social_publish()}
            </h2>
            <label className="mt-4 block text-sm text-white/70">
              {m.social_post_title_label()}
              <input
                name="title"
                required
                maxLength={120}
                className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-black/25 px-3 text-white outline-none focus:border-sky-200/60"
              />
            </label>
            <div className="mt-4 grid gap-4 sm:grid-cols-2">
              <label className="block text-sm text-white/70">
                {m.social_post_type_label()}
                <select
                  name="postType"
                  defaultValue="project"
                  className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-zinc-950 px-3 text-white outline-none focus:border-sky-200/60"
                >
                  <option value="project">
                    {m.social_post_type_project()}
                  </option>
                  <option value="insight">
                    {m.social_post_type_insight()}
                  </option>
                  <option value="question">
                    {m.social_post_type_question()}
                  </option>
                  <option value="discussion">
                    {m.social_post_type_discussion()}
                  </option>
                </select>
              </label>
              <label className="block text-sm text-white/70">
                {m.social_topic_label()}
                <select
                  name="topic"
                  defaultValue="games"
                  className="mt-2 min-h-11 w-full rounded-xl border border-white/15 bg-zinc-950 px-3 text-white outline-none focus:border-sky-200/60"
                >
                  <option value="games">{m.social_topic_games()}</option>
                  <option value="technology">
                    {m.social_topic_technology()}
                  </option>
                </select>
              </label>
            </div>
            <label className="mt-4 block text-sm text-white/70">
              {m.social_post_body_label()}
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
                {m.social_post_markdown_hint()}
              </span>
            </label>
            {currentAccount && csrfToken ? (
              <SocialMediaPicker
                key={mediaPickerKey}
                csrfToken={csrfToken}
                onInsert={(media) =>
                  insertSocialMediaMarkdown(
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
              {m.social_post_project_url_label()}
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
                {m.social_load_error()}
              </p>
            ) : null}
            <button
              type="submit"
              disabled={publish.isPending}
              className="mt-5 rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950 disabled:opacity-50"
            >
              {m.social_publish()}
            </button>
          </form>
        ) : null}

        <form
          id="social-search"
          role="search"
          className="mt-10 flex flex-col gap-3 rounded-2xl border border-white/10 bg-white/[.025] p-4 sm:flex-row"
          onSubmit={(event) => {
            event.preventDefault();
            const query = searchText.trim();
            setActiveSearch(query.length >= 2 ? query : '');
          }}
        >
          <label className="sr-only" htmlFor="social-search-input">
            {m.social_search_label()}
          </label>
          <span className="flex min-h-12 flex-1 items-center gap-3 rounded-xl border border-white/15 bg-black/25 px-4 text-white/45">
            <Search size={18} aria-hidden="true" />
            <input
              id="social-search-input"
              type="search"
              value={searchText}
              onChange={(event) => setSearchText(event.target.value)}
              placeholder={m.social_search_placeholder()}
              minLength={2}
              maxLength={100}
              className="w-full bg-transparent text-sm text-white outline-none placeholder:text-white/40"
            />
          </span>
          <button
            type="submit"
            className="min-h-12 rounded-xl bg-white px-5 text-sm font-semibold text-zinc-950"
          >
            {m.social_search_button()}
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
              {m.social_search_clear()}
            </button>
          ) : null}
        </form>
        <div
          className="mt-4 flex flex-wrap gap-2"
          role="group"
          aria-label={m.social_nav_feed()}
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
                ? m.social_feed_recent()
                : feed === 'following'
                  ? m.social_feed_following()
                  : m.social_feed_hot()}
            </button>
          ))}
        </div>
        {activeSearch ? (
          <p className="mt-3 text-sm text-white/55">
            {m.social_search_results({ query: activeSearch })}
          </p>
        ) : null}
        {activeSearch && peopleSearch.data?.people.length ? (
          <section className="mt-5 rounded-2xl border border-white/10 bg-white/[.025] p-5">
            <h2 className="text-sm font-semibold text-white">
              {m.social_search_people()}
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
                        ? m.social_unfollow()
                        : m.social_follow()}
                    </button>
                  ) : null}
                </li>
              ))}
            </ul>
          </section>
        ) : activeSearch && peopleSearch.isSuccess ? (
          <p className="mt-4 text-sm text-white/50">
            {m.social_search_no_people()}
          </p>
        ) : null}

        {posts.isPending ? (
          <p className="mt-12 text-sm text-white/55" role="status">
            {m.social_loading()}
          </p>
        ) : posts.isError ? (
          <div className="mt-12 rounded-2xl border border-rose-300/20 bg-rose-300/5 p-5">
            <p className="text-sm text-rose-100">{m.social_load_error()}</p>
            <button
              type="button"
              onClick={() => void posts.refetch()}
              className="mt-3 text-sm text-sky-200 underline underline-offset-4"
            >
              {m.social_retry()}
            </button>
          </div>
        ) : (
          <>
            <div id="feed" className="mt-12 scroll-mt-6 space-y-5">
              {posts.data.pages.flatMap((page) => page.nodes).length === 0 ? (
                <p className="rounded-2xl border border-white/10 bg-white/[.025] p-6 text-sm text-white/60">
                  {activeSearch ? m.social_search_empty() : m.social_empty()}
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
                          {safeSocialAvatarUrl(post.authorAvatarUrl) ? (
                            <img
                              src={
                                safeSocialAvatarUrl(post.authorAvatarUrl) ??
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
                                window.confirm(
                                  m.social_delete_post_confirm(),
                                ) &&
                                deletePost.mutate({
                                  postId: post.id,
                                  token: csrfToken,
                                })
                              }
                              disabled={deletePost.isPending}
                              className="text-sm text-rose-200 underline underline-offset-4 disabled:opacity-50"
                            >
                              {m.social_delete_post()}
                            </button>
                          ) : null}
                          {post.projectUrl ? (
                            <a
                              href={post.projectUrl}
                              target="_blank"
                              rel="noopener noreferrer"
                              className="text-sm text-sky-200 underline underline-offset-4"
                            >
                              {m.social_view_project()}
                            </a>
                          ) : null}
                        </div>
                      </div>
                      <div className="social-prose mt-6">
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
                              <SocialMarkdownLink href={href}>
                                {children}
                              </SocialMarkdownLink>
                            ),
                            img: ({ src, alt }) => {
                              const imageUrl = safeSocialImageUrl(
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
                                      ? m.social_remove_reaction()
                                      : m.social_react()
                                    : kind === 'repost'
                                      ? active
                                        ? m.social_unrepost()
                                        : m.social_repost()
                                      : active
                                        ? m.social_unsave_post()
                                        : m.social_save_post()}
                                </button>
                              );
                            },
                          )}
                        </div>
                      ) : null}
                      {deletePost.isError ? (
                        <p className="mt-3 text-sm text-rose-200" role="alert">
                          {m.social_action_error()}
                        </p>
                      ) : null}
                      <SocialConversation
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
                  ? m.social_loading()
                  : m.social_load_more()}
              </button>
            ) : null}
          </>
        )}
      </section>
      <footer className="border-t border-white/10 px-5 py-6 text-center text-xs text-white/45">
        <a
          href={`${currentAccountAppOrigin()}${isEnglish ? '/en' : ''}/privacy`}
          className="underline underline-offset-4 hover:text-white"
        >
          {m.privacy_page_title()}
        </a>
        <span aria-hidden="true" className="px-3">
          ·
        </span>
        <a
          href={`${currentAccountAppOrigin()}${isEnglish ? '/en' : ''}/terms`}
          className="underline underline-offset-4 hover:text-white"
        >
          {m.terms_page_title()}
        </a>
      </footer>
    </main>
  );
}

function SocialConversation({
  postId,
  account,
  csrfToken,
}: {
  postId: string;
  account: AccountSession['account'];
  csrfToken: string | null;
}) {
  const queryClient = useQueryClient();
  const comments = useQuery({
    queryKey: ['social-comments', postId],
    queryFn: () => getSocialComments(postId),
  });
  const commentMutation = useMutation({
    mutationFn: (bodyMarkdown: string) =>
      createSocialComment(postId, bodyMarkdown, csrfToken ?? ''),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: ['social-comments', postId],
      });
    },
  });
  const reportMutation = useMutation({
    mutationFn: (reason: string) =>
      reportSocialPost(postId, reason, csrfToken ?? ''),
  });
  const reportSubject = encodeURIComponent(m.social_report_email_subject());
  const reportBody = encodeURIComponent(m.social_report_email_body());

  return (
    <section className="mt-8 border-t border-white/10 pt-5">
      <h3 className="text-sm font-semibold text-white">
        {m.social_comments_title()}
      </h3>
      {comments.isPending ? (
        <p className="mt-3 text-xs text-white/45" role="status">
          {m.social_loading()}
        </p>
      ) : comments.isError ? (
        <p className="mt-3 text-xs text-rose-200" role="alert">
          {m.social_load_error()}
        </p>
      ) : comments.data.length === 0 ? (
        <p className="mt-3 text-xs text-white/45">{m.social_no_comments()}</p>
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
              <div className="social-prose mt-1">
                <ReactMarkdown
                  remarkPlugins={[remarkGfm]}
                  rehypePlugins={[rehypeSanitize]}
                  components={{
                    a: ({ href, children }) => (
                      <SocialMarkdownLink href={href}>
                        {children}
                      </SocialMarkdownLink>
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
              {m.social_comment_label()}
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
              {m.social_comment_submit()}
            </button>
            {commentMutation.isSuccess ? (
              <p className="mt-2 text-xs text-emerald-200" role="status">
                {m.social_comment_success()}
              </p>
            ) : null}
            {commentMutation.isError ? (
              <p className="mt-2 text-xs text-rose-200" role="alert">
                {m.social_action_error()}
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
              {m.social_report_reason_label()}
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
              {m.social_report_submit()}
            </button>
            {reportMutation.isSuccess ? (
              <p className="mt-2 text-xs text-emerald-200" role="status">
                {m.social_report_success()}
              </p>
            ) : null}
            {reportMutation.isError ? (
              <p className="mt-2 text-xs text-rose-200" role="alert">
                {m.social_action_error()}
              </p>
            ) : null}
          </form>
        </div>
      ) : (
        <a
          href={`mailto:bruno.soarxz@gmail.com?subject=${reportSubject}&body=${reportBody}`}
          className="mt-4 inline-block text-xs text-white/45 underline underline-offset-4"
        >
          {m.social_report_post()}
        </a>
      )}
    </section>
  );
}

function safeSocialAvatarUrl(value: string | null): string | null {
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

function safeSocialImageUrl(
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
      /^\/(?:social|forum)\/media\/[0-9a-f-]{36}$/i.test(url.pathname) &&
      !url.search &&
      !url.hash
      ? url.href
      : null;
  } catch {
    return null;
  }
}

function insertSocialMediaMarkdown(
  media: SocialMedia,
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
