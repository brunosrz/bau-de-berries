import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import {
  QueryClient,
  QueryClientProvider,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { App as CapacitorApp } from '@capacitor/app';
import { Browser } from '@capacitor/browser';
import { Camera, CameraResultType, CameraSource } from '@capacitor/camera';
import { Button } from '@baudeberries/ui/button';
import ReactMarkdown from 'react-markdown';
import {
  Bell,
  Eye,
  EyeOff,
  Globe,
  ImagePlus,
  LogIn,
  LogOut,
  Search,
  Send,
  UserRound,
} from 'lucide-react';
import {
  createSocialPost,
  exchangeMobileAccountOAuthCode,
  getSocialNotifications,
  getSocialNotificationPreferences,
  getSocialProfileConnections,
  getSocialProfile,
  getSocialPosts,
  getAccountSession,
  loginEmailAccount,
  logoutAccountSession,
  markSocialNotification,
  markAllSocialNotificationsRead,
  registerEmailAccount,
  searchSocial,
  setSocialRelationship,
  setSocialPostInteraction,
  updateSocialNotificationPreferences,
  uploadSocialMedia,
  type SocialNotificationPreferences,
  type AccountSession,
} from '@baudeberries/api-client/graphql';
import { getLocale, setLocale } from './paraglide/runtime.js';
import { m } from './paraglide/messages.js';
import { getMobileAuthCode, getMobileYouTubeEmbed } from './social-links.js';
import './style.css';

const queryClient = new QueryClient();

function MobileApp() {
  const client = useQueryClient();
  const [query, setQuery] = useState('');
  const [searchTerm, setSearchTerm] = useState('');
  const [showLogin, setShowLogin] = useState(false);
  const [emailMode, setEmailMode] = useState<'login' | 'register'>('login');
  const [ageConfirmed, setAgeConfirmed] = useState(false);
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [showPassword, setShowPassword] = useState(false);
  const [showConfirmPassword, setShowConfirmPassword] = useState(false);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [notificationFilter, setNotificationFilter] = useState<
    'all' | 'unread' | 'history'
  >('all');
  const [selectedProfileHandle, setSelectedProfileHandle] = useState<
    string | null
  >(null);
  const [profileConnections, setProfileConnections] = useState<
    'followers' | 'following'
  >('followers');
  const session = useQuery({
    queryKey: ['account-session'],
    queryFn: getAccountSession,
  });
  const feed = useQuery({
    queryKey: ['mobile-feed'],
    queryFn: () => getSocialPosts({ first: 20, feed: 'recent' }),
  });
  const search = useQuery({
    queryKey: ['mobile-search', searchTerm],
    queryFn: () => searchSocial(searchTerm),
    enabled: searchTerm.length >= 2,
  });
  const profile = useQuery({
    queryKey: ['mobile-profile', selectedProfileHandle],
    queryFn: () => getSocialProfile(selectedProfileHandle ?? ''),
    enabled: Boolean(selectedProfileHandle),
  });
  const connections = useInfiniteQuery({
    queryKey: [
      'mobile-profile-connections',
      selectedProfileHandle,
      profileConnections,
    ],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      getSocialProfileConnections(
        selectedProfileHandle ?? '',
        profileConnections,
        20,
        pageParam,
      ),
    getNextPageParam: (lastPage) =>
      lastPage.pageInfo.hasNextPage
        ? (lastPage.pageInfo.endCursor ?? undefined)
        : undefined,
    enabled: Boolean(selectedProfileHandle),
  });
  const notices = useInfiniteQuery({
    queryKey: ['mobile-notifications', notificationFilter],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      getSocialNotifications(20, pageParam, notificationFilter),
    getNextPageParam: (lastPage) =>
      lastPage.pageInfo.hasNextPage
        ? (lastPage.pageInfo.endCursor ?? undefined)
        : undefined,
    enabled: Boolean(session.data?.account),
  });
  const noticePreferences = useQuery({
    queryKey: ['mobile-notification-preferences'],
    queryFn: getSocialNotificationPreferences,
    enabled: Boolean(session.data?.account),
  });
  const login = useMutation({
    mutationFn: (data: FormData) =>
      loginEmailAccount({
        email: String(data.get('email') ?? ''),
        password: String(data.get('password') ?? ''),
      }),
    onSuccess: (value) => {
      client.setQueryData<AccountSession>(['account-session'], value);
      setShowLogin(false);
      setError(null);
    },
    onError: () => setError(m.social_email_invalid_credentials()),
  });
  const register = useMutation({
    mutationFn: (data: FormData) =>
      registerEmailAccount({
        email: String(data.get('email') ?? ''),
        password: String(data.get('password') ?? ''),
        displayName: String(data.get('displayName') ?? ''),
        ageConfirmed,
        termsAccepted,
        termsVersion: '2026-12-08',
        confirmationSubject: m.social_email_confirmation_subject(),
        confirmationBody: m.social_email_confirmation_body({
          verificationUrl: '{verificationUrl}',
        }),
        mobile: true,
      }),
    onSuccess: () => {
      setError(null);
      setStatus(m.social_email_sent());
      setEmailMode('login');
    },
    onError: () => setError(m.social_email_unexpected_error()),
  });
  const publish = useMutation({
    mutationFn: async (data: FormData) => {
      const csrf = session.data?.csrfToken;
      if (!csrf) throw new Error('UNAUTHENTICATED');
      let body = String(data.get('body') ?? '');
      if (selectedFile) {
        const media = await uploadSocialMedia(selectedFile, csrf);
        body = `${body}${body ? '\n\n' : ''}![${selectedFile.name.replaceAll(']', '')}](${media.url})`;
      }
      return createSocialPost(
        {
          title: String(data.get('title') ?? ''),
          bodyMarkdown: body,
          postType: 'discussion',
          topic: 'games',
        },
        csrf,
      );
    },
    onSuccess: async () => {
      setSelectedFile(null);
      await client.invalidateQueries({ queryKey: ['mobile-feed'] });
    },
    onError: () => setError(m.social_load_error()),
  });
  const logout = useMutation({
    mutationFn: () => logoutAccountSession(session.data?.csrfToken ?? ''),
    onSuccess: () =>
      client.setQueryData<AccountSession>(['account-session'], {
        account: null,
        csrfToken: null,
      }),
  });

  useEffect(() => {
    const acceptCallback = (url: string) => {
      const code = getMobileAuthCode(url);
      if (code) {
        void exchangeMobileAccountOAuthCode(code)
          .then((value) => {
            client.setQueryData<AccountSession>(['account-session'], value);
            setShowLogin(false);
          })
          .catch(() => setError(m.social_email_unexpected_error()));
      }
    };
    void CapacitorApp.getLaunchUrl().then((result) => {
      if (result?.url) acceptCallback(result.url);
    });
    const listener = CapacitorApp.addListener('appUrlOpen', ({ url }) => {
      acceptCallback(url);
    });
    return () => {
      void listener.then((handle) => handle.remove());
    };
  }, [client]);

  const account = session.data?.account;
  const csrf = session.data?.csrfToken;
  const updateNoticePreferences = useMutation({
    mutationFn: (preferences: SocialNotificationPreferences) =>
      updateSocialNotificationPreferences(preferences, csrf ?? ''),
    onSuccess: (preferences) =>
      client.setQueryData(['mobile-notification-preferences'], preferences),
  });
  const markAllNoticesRead = useMutation({
    mutationFn: () => markAllSocialNotificationsRead(csrf ?? ''),
    onSuccess: () =>
      client.invalidateQueries({ queryKey: ['mobile-notifications'] }),
  });
  const onSearch = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setSearchTerm(query.trim());
  };
  const onPublish = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    publish.mutate(new FormData(event.currentTarget), {
      onSuccess: () => event.currentTarget.reset(),
    });
  };
  const pickImage = async () => {
    try {
      const image = await Camera.getPhoto({
        quality: 85,
        resultType: CameraResultType.Uri,
        source: CameraSource.Prompt,
        allowEditing: false,
      });
      if (!image.webPath) return;
      const response = await fetch(image.webPath);
      const blob = await response.blob();
      setSelectedFile(
        new File([blob], `mobile-image.${image.format || 'jpg'}`, {
          type: blob.type || `image/${image.format || 'jpeg'}`,
        }),
      );
    } catch {
      setError(m.social_load_error());
    }
  };
  const openProvider = async (provider: 'google' | 'github') => {
    if (!ageConfirmed || !termsAccepted) {
      setError(
        !ageConfirmed
          ? m.social_age_required()
          : m.social_email_terms_required(),
      );
      return;
    }
    const api = new URL(
      import.meta.env.VITE_API_URL ?? 'https://api.baudeberries.com/graphql',
    );
    api.pathname = `${api.pathname.replace(/\/graphql$/, '')}/auth/${provider}/start`;
    api.searchParams.set('ageConfirmed', '1');
    api.searchParams.set('termsVersion', '2026-12-08');
    api.searchParams.set('returnTo', 'https://social.baudeberries.com');
    api.searchParams.set('mobile', '1');
    await Browser.open({ url: api.href, presentationStyle: 'popover' });
  };
  const displayedPosts = searchTerm
    ? (search.data?.posts.nodes ?? [])
    : (feed.data?.nodes ?? []);

  return (
    <main className="mobile-shell">
      <header className="mobile-topbar">
        <div className="brand">
          <img src="https://www.baudeberries.com/favicon-48x48.png" alt="" />
          <strong>{m.site_name()}</strong>
        </div>
        <div className="top-actions">
          {account ? (
            <button
              aria-label={m.social_profile_posts()}
              onClick={() =>
                setSelectedProfileHandle(
                  `member-${account.id.replaceAll('-', '').slice(-12)}`,
                )
              }
            >
              <UserRound size={18} />
            </button>
          ) : null}
          <button
            aria-label={m.language_toggle_aria({
              current: getLocale(),
              target: getLocale() === 'pt' ? 'en' : 'pt',
            })}
            onClick={() => {
              const next = getLocale() === 'pt' ? 'en' : 'pt';
              setLocale(next);
            }}
          >
            <Globe size={18} />
          </button>
          <a aria-label={m.social_nav_notifications()} href="#notifications">
            <Bell size={19} />
            {notices.data?.pages[0]?.unreadCount ? <i /> : null}
          </a>
          {account && csrf ? (
            <button
              aria-label={m.social_logout()}
              onClick={() => logout.mutate()}
            >
              <LogOut size={19} />
            </button>
          ) : (
            <button
              aria-label={m.social_email_login()}
              onClick={() => setShowLogin((value) => !value)}
            >
              <LogIn size={19} />
            </button>
          )}
        </div>
      </header>
      <form className="searchbar" role="search" onSubmit={onSearch}>
        <Search size={18} />
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          minLength={2}
          placeholder={m.social_search_placeholder()}
        />
        <button type="submit">{m.social_search_button()}</button>
      </form>
      {showLogin && !account ? (
        <section className="mobile-card">
          <h1>{m.social_signin_title()}</h1>
          <label className="check-row">
            <input
              type="checkbox"
              checked={ageConfirmed}
              onChange={(event) => setAgeConfirmed(event.target.checked)}
            />
            {m.social_age_confirmation()}
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={termsAccepted}
              onChange={(event) => setTermsAccepted(event.target.checked)}
            />
            {m.social_terms_acceptance_prefix()}{' '}
            <a
              href="https://www.baudeberries.com/terms"
              target="_blank"
              rel="noopener noreferrer"
            >
              {m.social_terms_link()}
            </a>
            {m.social_terms_acceptance_middle()}{' '}
            <a
              href="https://www.baudeberries.com/privacy"
              target="_blank"
              rel="noopener noreferrer"
            >
              {m.social_privacy_link()}
            </a>
            .
          </label>
          <div className="provider-row">
            <button
              disabled={!ageConfirmed || !termsAccepted}
              onClick={() => void openProvider('google')}
            >
              {m.social_login_with_google()}
            </button>
            <button
              disabled={!ageConfirmed || !termsAccepted}
              onClick={() => void openProvider('github')}
            >
              {m.social_login_with_github()}
            </button>
          </div>
          <form
            className="stack"
            onSubmit={(event) => {
              event.preventDefault();
              const data = new FormData(event.currentTarget);
              if (
                emailMode === 'register' &&
                data.get('password') !== data.get('confirmPassword')
              ) {
                setError(m.social_password_confirmation_error());
                return;
              }
              setError(null);
              if (emailMode === 'register') register.mutate(data);
              else login.mutate(data);
            }}
          >
            {emailMode === 'register' ? (
              <label>
                {m.social_display_name_label()}
                <input
                  name="displayName"
                  autoComplete="name"
                  maxLength={80}
                  required
                />
              </label>
            ) : null}
            <label>
              {m.social_email_label()}
              <input name="email" type="email" autoComplete="email" required />
            </label>
            <label>
              {m.social_password_label()}
              <span className="password-field">
                <input
                  name="password"
                  type={showPassword ? 'text' : 'password'}
                  autoComplete={
                    emailMode === 'register'
                      ? 'new-password'
                      : 'current-password'
                  }
                  minLength={12}
                  required
                />
                <button
                  type="button"
                  aria-label={
                    showPassword
                      ? m.social_password_hide()
                      : m.social_password_show()
                  }
                  onClick={() => setShowPassword((value) => !value)}
                >
                  {showPassword ? <EyeOff size={18} /> : <Eye size={18} />}
                </button>
              </span>
            </label>
            {emailMode === 'register' ? (
              <label>
                {m.social_password_confirmation_label()}
                <span className="password-field">
                  <input
                    name="confirmPassword"
                    type={showConfirmPassword ? 'text' : 'password'}
                    autoComplete="new-password"
                    minLength={12}
                    required
                  />
                  <button
                    type="button"
                    aria-label={
                      showConfirmPassword
                        ? m.social_password_confirmation_hide()
                        : m.social_password_confirmation_show()
                    }
                    onClick={() => setShowConfirmPassword((value) => !value)}
                  >
                    {showConfirmPassword ? (
                      <EyeOff size={18} />
                    ) : (
                      <Eye size={18} />
                    )}
                  </button>
                </span>
              </label>
            ) : null}
            <button
              className="primary"
              disabled={
                login.isPending ||
                register.isPending ||
                !ageConfirmed ||
                !termsAccepted
              }
            >
              {emailMode === 'register'
                ? m.social_email_register()
                : m.social_email_login()}
            </button>
          </form>
          <button
            className="text-button"
            onClick={() => {
              setEmailMode((mode) => (mode === 'login' ? 'register' : 'login'));
              setError(null);
            }}
          >
            {emailMode === 'register'
              ? m.social_email_login()
              : m.social_email_create_account()}
          </button>
        </section>
      ) : null}
      {status ? (
        <p className="status" role="status">
          {status}
        </p>
      ) : null}
      {account && csrf ? (
        <form className="mobile-card stack" onSubmit={onPublish}>
          <h2>{m.social_publish()}</h2>
          <input
            name="title"
            required
            maxLength={120}
            placeholder={m.social_post_title_label()}
          />
          <textarea
            name="body"
            rows={4}
            maxLength={10000}
            placeholder={m.social_post_body_label()}
          />
          <div className="composer-actions">
            <button type="button" onClick={() => void pickImage()}>
              <ImagePlus size={18} />
              {m.social_media_select()}
            </button>
            <button className="primary" disabled={publish.isPending}>
              <Send size={17} />
              {m.social_publish()}
            </button>
          </div>
          {selectedFile ? (
            <p>
              {selectedFile.name}{' '}
              <button type="button" onClick={() => setSelectedFile(null)}>
                {m.social_media_remove()}
              </button>
            </p>
          ) : null}
        </form>
      ) : null}
      {error ? (
        <p className="error" role="alert">
          {error}
        </p>
      ) : null}
      {searchTerm && search.data?.people.length ? (
        <section className="mobile-card">
          <h2>{m.social_search_people()}</h2>
          {search.data.people.map((person) => (
            <div className="person-row" key={person.id}>
              <button
                type="button"
                onClick={() => setSelectedProfileHandle(person.handle)}
              >
                <UserRound size={18} />
                <span>
                  {person.displayName} <small>@{person.handle}</small>
                </span>
              </button>
              {account && csrf ? (
                <button
                  onClick={() =>
                    void setSocialRelationship(
                      person.id,
                      'follow',
                      !person.followedByViewer,
                      csrf,
                    ).then(() =>
                      client.invalidateQueries({
                        queryKey: ['mobile-search', searchTerm],
                      }),
                    )
                  }
                >
                  {person.followedByViewer
                    ? m.social_unfollow()
                    : m.social_follow()}
                </button>
              ) : null}
            </div>
          ))}
        </section>
      ) : null}
      {selectedProfileHandle ? (
        <section className="mobile-card" aria-label={m.social_profile_posts()}>
          <Button
            className="mobile-native-button"
            type="button"
            onClick={() => setSelectedProfileHandle(null)}
          >
            {m.social_nav_feed()}
          </Button>
          {profile.isPending ? <p role="status">{m.social_loading()}</p> : null}
          {profile.isError ? (
            <p className="error" role="alert">
              {m.social_load_error()}
            </p>
          ) : null}
          {profile.data ? (
            <>
              <h2>{profile.data.profile.displayName}</h2>
              <p>@{profile.data.profile.handle}</p>
              {profile.data.profile.avatarUrl ? (
                <img
                  className="profile-avatar"
                  src={profile.data.profile.avatarUrl}
                  alt=""
                />
              ) : null}
              <p>{profile.data.profile.bio || m.social_profile_bio()}</p>
              {profile.data.profile.location ? (
                <p>{profile.data.profile.location}</p>
              ) : null}
              {profile.data.profile.websiteUrl ? (
                <a
                  className="external"
                  href={profile.data.profile.websiteUrl}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {profile.data.profile.websiteUrl}
                </a>
              ) : null}
              <p>
                {profile.data.profile.postCount} {m.social_profile_posts()}
              </p>
              {account && csrf && account.id !== profile.data.profile.id ? (
                <div className="mobile-row">
                  <button
                    type="button"
                    onClick={() =>
                      void setSocialRelationship(
                        profile.data.profile.id,
                        'follow',
                        !profile.data.profile.followedByViewer,
                        csrf,
                      ).then(() =>
                        client.invalidateQueries({
                          queryKey: ['mobile-profile', selectedProfileHandle],
                        }),
                      )
                    }
                  >
                    {profile.data.profile.followedByViewer
                      ? m.social_unfollow()
                      : m.social_follow()}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void setSocialRelationship(
                        profile.data.profile.id,
                        'block',
                        true,
                        csrf,
                      )
                    }
                  >
                    {m.social_block()}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void setSocialRelationship(
                        profile.data.profile.id,
                        'mute',
                        true,
                        csrf,
                      )
                    }
                  >
                    {m.social_mute()}
                  </button>
                </div>
              ) : null}
              <div className="mobile-row">
                {(['followers', 'following'] as const).map((section) => (
                  <button
                    key={section}
                    type="button"
                    aria-pressed={profileConnections === section}
                    onClick={() => setProfileConnections(section)}
                  >
                    {section === 'followers'
                      ? `${profile.data.profile.followerCount} ${m.social_profile_followers()}`
                      : `${profile.data.profile.followingCount} ${m.social_profile_following()}`}
                  </button>
                ))}
              </div>
              <div className="connections-list">
                {connections.data?.pages
                  .flatMap((page) => page.nodes)
                  .map((person) => (
                    <button
                      type="button"
                      key={person.id}
                      onClick={() => setSelectedProfileHandle(person.handle)}
                    >
                      {person.displayName} <small>@{person.handle}</small>
                    </button>
                  ))}
              </div>
              {connections.hasNextPage ? (
                <button
                  type="button"
                  onClick={() => void connections.fetchNextPage()}
                  disabled={connections.isFetchingNextPage}
                >
                  {m.social_notifications_load_more()}
                </button>
              ) : null}
              <h3>{m.social_profile_posts()}</h3>
              {profile.data.posts.nodes.map((post) => (
                <article className="mobile-card post" key={post.id}>
                  <h4>{post.title}</h4>
                  <ReactMarkdown
                    components={{
                      a: ({ href, children }) => {
                        const embed = getMobileYouTubeEmbed(href);
                        return embed ? (
                          <iframe
                            className="video-embed"
                            src={embed}
                            title={m.social_youtube_embed_title()}
                            loading="lazy"
                            allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
                            allowFullScreen
                          />
                        ) : (
                          <a
                            href={href}
                            target="_blank"
                            rel="noopener noreferrer"
                          >
                            {children}
                          </a>
                        );
                      },
                      img: ({ src, alt }) => (
                        <img
                          className="post-image"
                          src={src}
                          alt={alt ?? ''}
                          loading="lazy"
                        />
                      ),
                    }}
                  >
                    {post.bodyMarkdown}
                  </ReactMarkdown>
                </article>
              ))}
            </>
          ) : null}
        </section>
      ) : null}
      {session.isLoading || feed.isLoading ? (
        <p role="status">{m.social_loading()}</p>
      ) : null}
      <section className="feed-list" aria-label={m.social_nav_feed()}>
        {displayedPosts.map((post) => (
          <article className="mobile-card post" key={post.id}>
            <button
              className="post-author"
              type="button"
              onClick={() => {
                if (post.authorAccountId)
                  setSelectedProfileHandle(
                    `member-${post.authorAccountId.replaceAll('-', '').slice(-12)}`,
                  );
              }}
            >
              {post.authorDisplayName}
            </button>
            <h2>{post.title}</h2>
            <div className="post-body">
              <ReactMarkdown
                components={{
                  a: ({ href, children }) => {
                    const embed = getMobileYouTubeEmbed(href);
                    return embed ? (
                      <iframe
                        className="video-embed"
                        src={embed}
                        title={m.social_youtube_embed_title()}
                        loading="lazy"
                        allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
                        allowFullScreen
                      />
                    ) : (
                      <a href={href} target="_blank" rel="noopener noreferrer">
                        {children}
                      </a>
                    );
                  },
                  img: ({ src, alt }) => (
                    <img
                      className="post-image"
                      src={src}
                      alt={alt ?? ''}
                      loading="lazy"
                    />
                  ),
                }}
              >
                {post.bodyMarkdown}
              </ReactMarkdown>
            </div>
            {post.projectUrl ? (
              <a
                className="external"
                href={post.projectUrl}
                target="_blank"
                rel="noopener noreferrer"
              >
                {m.social_view_project()}
              </a>
            ) : null}
            {account && csrf ? (
              <div className="post-actions">
                <button
                  onClick={() =>
                    void setSocialPostInteraction(
                      post.id,
                      'reaction',
                      true,
                      csrf,
                    )
                  }
                >
                  {m.social_react()}
                </button>
                <button
                  onClick={() =>
                    void setSocialPostInteraction(
                      post.id,
                      'bookmark',
                      true,
                      csrf,
                    )
                  }
                >
                  {m.social_save_post()}
                </button>
                <button
                  onClick={() =>
                    void setSocialPostInteraction(post.id, 'repost', true, csrf)
                  }
                >
                  {m.social_repost()}
                </button>
              </div>
            ) : null}
          </article>
        ))}
      </section>
      {account ? (
        <section id="notifications" className="mobile-card">
          <h2>
            {m.social_nav_notifications()}{' '}
            {notices.data?.pages[0]?.unreadCount
              ? `(${notices.data.pages[0].unreadCount})`
              : ''}
          </h2>
          <div
            className="mobile-row"
            role="group"
            aria-label={m.social_notifications_filters()}
          >
            {(['all', 'unread', 'history'] as const).map((filter) => (
              <button
                key={filter}
                type="button"
                aria-pressed={notificationFilter === filter}
                onClick={() => setNotificationFilter(filter)}
              >
                {filter === 'all'
                  ? m.social_notifications_all()
                  : filter === 'unread'
                    ? m.social_notifications_new()
                    : m.social_notifications_history()}
              </button>
            ))}
            {notices.data?.pages[0]?.unreadCount ? (
              <button type="button" onClick={() => markAllNoticesRead.mutate()}>
                {m.social_notifications_mark_all()}
              </button>
            ) : null}
          </div>
          {notices.data?.pages.some((page) => page.nodes.length) ? (
            notices.data.pages
              .flatMap((page) => page.nodes)
              .map((item) => (
                <p key={item.id}>
                  {item.actor?.displayName ?? m.page_social_title()} ·{' '}
                  {notificationLabel(item.kind)}
                  {!item.readAt ? (
                    <button
                      onClick={() =>
                        void markSocialNotification(
                          item.id,
                          true,
                          csrf ?? '',
                        ).then(() =>
                          client.invalidateQueries({
                            queryKey: ['mobile-notifications'],
                          }),
                        )
                      }
                    >
                      {m.social_notifications_mark_read()}
                    </button>
                  ) : null}
                </p>
              ))
          ) : (
            <p>{m.social_notifications_empty()}</p>
          )}
          {notices.hasNextPage ? (
            <button
              type="button"
              disabled={notices.isFetchingNextPage}
              onClick={() => void notices.fetchNextPage()}
            >
              {notices.isFetchingNextPage
                ? m.social_loading()
                : m.social_notifications_load_more()}
            </button>
          ) : null}
          <details>
            <summary>{m.social_notifications_preferences()}</summary>
            {(
              [
                ['followsEnabled', m.social_notification_pref_follows()],
                ['commentsEnabled', m.social_notification_pref_comments()],
                ['reactionsEnabled', m.social_notification_pref_reactions()],
                ['repostsEnabled', m.social_notification_pref_reposts()],
                ['mentionsEnabled', m.social_notification_pref_mentions()],
              ] as const
            ).map(([key, label]) => (
              <label className="mobile-row" key={key}>
                <input
                  type="checkbox"
                  checked={noticePreferences.data?.[key] ?? true}
                  disabled={updateNoticePreferences.isPending}
                  onChange={(event) => {
                    const current = noticePreferences.data;
                    if (current)
                      updateNoticePreferences.mutate({
                        ...current,
                        [key]: event.currentTarget.checked,
                      });
                  }}
                />
                {label}
              </label>
            ))}
          </details>
        </section>
      ) : null}
    </main>
  );
}

function notificationLabel(kind: string): string {
  switch (kind) {
    case 'follow':
      return m.social_notification_follow();
    case 'comment':
      return m.social_notification_comment();
    case 'mention':
      return m.social_notification_mention();
    case 'reaction':
      return m.social_notification_reaction();
    case 'repost':
      return m.social_notification_repost();
    default:
      return m.social_notifications_empty();
  }
}

createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <MobileApp />
    </QueryClientProvider>
  </React.StrictMode>,
);
