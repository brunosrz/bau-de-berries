import {
  useCallback,
  useEffect,
  useState,
  type FormEvent,
  type ReactNode,
} from 'react';
import { createRoot } from 'react-dom/client';
import { SocialMarkdown } from './SocialMarkdown';
import { m } from '../src/paraglide/messages';
import { getLocale, setLocale } from '../src/paraglide/runtime';
import {
  House,
  Search,
  Bell,
  UserRound,
  Bookmark,
  Heart,
  MessageCircle,
  Repeat2,
  Settings,
  Globe,
} from 'lucide-react';
import {
  graphql,
  feedQuery,
  sessionQuery,
  profileQuery,
  searchQuery,
  notificationsQuery,
  commentsQuery,
  createPostMutation,
  commentMutation,
  interactionMutation,
  relationshipMutation,
  postQuery,
  deletePostMutation,
  readNotificationsMutation,
  uploadImage,
  updateProfileMutation,
  reportPostMutation,
  type Page,
  type Post,
  type Session,
  type Profile,
  type Person,
  type Comment,
  type Notification,
} from './api';
import './style.css';
import {
  languageNames,
  localizedPath,
  withoutLocale,
  type SocialLocale,
} from './locale';

const icons = {
  Home: House,
  MagnifyingGlass: Search,
  Bell,
  Person: UserRound,
  Bookmark,
  Heart2: Heart,
  Bubble: MessageCircle,
  Repost: Repeat2,
  Settings,
};
type IconName = keyof typeof icons;
function Icon({ name }: { name: IconName }) {
  const Component = icons[name];
  return <Component aria-hidden="true" className="icon" strokeWidth={1.8} />;
}
function Avatar({ name, url }: { name: string; url?: string | null }) {
  return (
    <span className="avatar">
      {url ? (
        <img src={url} alt="" />
      ) : (
        name.trim().slice(0, 1).toUpperCase() || '?'
      )}
    </span>
  );
}
function LanguageSelect({
  locale,
  onChange,
}: {
  locale: SocialLocale;
  onChange: (locale: SocialLocale) => void;
}) {
  return (
    <label className="language-select">
      <Globe className="icon" aria-hidden="true" />
      <span>{m.social_language()}</span>
      <select
        value={locale}
        onChange={(event) => {
          const value = event.currentTarget.value;
          if (value === 'pt' || value === 'en' || value === 'es')
            onChange(value);
        }}
      >
        {Object.entries(languageNames).map(([value, name]) => (
          <option key={value} value={value} lang={value}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}
function navigate(path: string) {
  const localized = localizedPath(path, getLocale());
  window.history.pushState(null, '', localized);
  window.dispatchEvent(new PopStateEvent('popstate'));
  window.scrollTo(0, 0);
}
function Link({
  to,
  children,
  className,
}: {
  to: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <a
      href={localizedPath(to, getLocale())}
      className={className}
      onClick={(event) => {
        if (
          !event.ctrlKey &&
          !event.metaKey &&
          !event.shiftKey &&
          event.button === 0
        ) {
          event.preventDefault();
          navigate(to);
        }
      }}
    >
      {children}
    </a>
  );
}
function accountUrl(register = false) {
  return (
    'https://www.baudeberries.com/' +
    (register ? 'register' : 'login') +
    '?returnTo=' +
    encodeURIComponent(window.location.href)
  );
}
function Banner({ page }: { page: string }) {
  const title =
    page === 'search'
      ? m.social_search_banner()
      : page === 'profile'
        ? m.social_profile_banner()
        : page === 'notifications'
          ? m.social_notifications_banner()
          : m.social_home_banner();
  return (
    <section className={'banner banner-' + page}>
      <svg
        viewBox="0 0 500 130"
        preserveAspectRatio="xMaxYMid slice"
        aria-hidden="true"
      >
        <defs>
          <linearGradient id="bannerGradient">
            <stop stopColor="#e9a05d" />
            <stop offset=".5" stopColor="#e896ad" />
            <stop offset="1" stopColor="#a798e3" />
          </linearGradient>
        </defs>
        <g
          fill="none"
          stroke="url(#bannerGradient)"
          strokeWidth="1.5"
          opacity=".7"
        >
          <circle cx="418" cy="30" r="55" />
          <circle cx="418" cy="30" r="73" />
          <circle cx="458" cy="102" r="45" />
          <circle cx="365" cy="107" r="31" />
          <path d="M300 130 391 0M333 130 424 0M370 130 461 0M406 130 497 0" />
        </g>
      </svg>
      <div>
        <small>BAÚ DE BERRIES · SOCIAL</small>
        <h1>{title}</h1>
      </div>
    </section>
  );
}
function PostCard({
  post,
  session,
  refresh,
}: {
  post: Post;
  session: Session;
  refresh: () => void;
}) {
  const [error, setError] = useState(false);
  const [reporting, setReporting] = useState(false);
  const [reported, setReported] = useState(false);
  const interact = async (kind: string, enabled: boolean) => {
    if (!session.csrfToken) {
      window.location.href = accountUrl();
      return;
    }
    try {
      await graphql(
        interactionMutation,
        { id: post.id, kind, enabled },
        session.csrfToken,
      );
      setError(false);
      refresh();
    } catch {
      setError(true);
    }
  };
  const profile = post.authorAccountId
    ? '/profile/' + encodeURIComponent(post.authorAccountId)
    : null;
  return (
    <article className="post">
      <div className="post-row">
        <Avatar name={post.authorDisplayName} url={post.authorAvatarUrl} />
        <div className="post-content">
          <div className="author">
            {profile ? (
              <Link to={profile}>{post.authorDisplayName}</Link>
            ) : (
              post.authorDisplayName
            )}
            <time dateTime={post.publishedAt}>
              {new Intl.DateTimeFormat(
                getLocale() === 'pt' ? 'pt-BR' : getLocale(),
                {
                  dateStyle: 'medium',
                },
              ).format(new Date(post.publishedAt))}
            </time>
          </div>
          <Link className="post-title" to={'/post/' + post.id}>
            {post.title}
          </Link>
          <div className="markdown">
            <SocialMarkdown>{post.bodyMarkdown}</SocialMarkdown>
          </div>
          {post.projectUrl && /^https?:\/\//i.test(post.projectUrl) && (
            <a
              className="external"
              href={post.projectUrl}
              target="_blank"
              rel="noopener noreferrer"
            >
              {post.projectUrl}
            </a>
          )}
          <div className="actions">
            <Link to={'/post/' + post.id} className="action">
              <Icon name="Bubble" />
              {post.replyCount} <span>{m.social_reply()}</span>
            </Link>
            <button
              className="action"
              aria-pressed={post.viewerHasReposted}
              onClick={() => void interact('repost', !post.viewerHasReposted)}
            >
              <Icon name="Repost" />
              {post.repostCount} <span>{m.social_repost()}</span>
            </button>
            <button
              className="action"
              aria-pressed={!!post.viewerReaction}
              onClick={() => void interact('reaction', !post.viewerReaction)}
            >
              <Icon name="Heart2" />
              {post.reactionCount} <span>{m.social_like()}</span>
            </button>
            <button
              className="action"
              aria-pressed={post.viewerHasBookmarked}
              onClick={() =>
                void interact('bookmark', !post.viewerHasBookmarked)
              }
            >
              <Icon name="Bookmark" />
              <span>{m.social_bookmark()}</span>
            </button>
          </div>
          {session.account?.id === post.authorAccountId && (
            <button
              className="delete"
              onClick={async () => {
                if (
                  !session.csrfToken ||
                  !window.confirm(m.social_delete_confirm())
                )
                  return;
                try {
                  await graphql(
                    deletePostMutation,
                    { id: post.id },
                    session.csrfToken,
                  );
                  if (window.location.pathname.includes('/post/'))
                    navigate('/');
                  refresh();
                } catch {
                  setError(true);
                }
              }}
            >
              {m.social_delete()}
            </button>
          )}
          {session.account && session.account.id !== post.authorAccountId && (
            <>
              <button onClick={() => setReporting(!reporting)}>
                {m.social_report_post()}
              </button>
              {reporting && (
                <form
                  onSubmit={async (event) => {
                    event.preventDefault();
                    if (!session.csrfToken) return;
                    const reason = String(
                      new FormData(event.currentTarget).get('reason') || '',
                    );
                    try {
                      await graphql(
                        reportPostMutation,
                        { id: post.id, reason },
                        session.csrfToken,
                      );
                      setReporting(false);
                      setReported(true);
                      setError(false);
                    } catch {
                      setError(true);
                    }
                  }}
                >
                  <label>
                    {m.social_report_reason_label()}
                    <textarea
                      name="reason"
                      minLength={5}
                      maxLength={1000}
                      required
                    />
                  </label>
                  <button className="primary">
                    {m.social_report_submit()}
                  </button>
                </form>
              )}
              {reported && <p role="status">{m.social_report_success()}</p>}
            </>
          )}
          {error && <p role="alert">{m.social_error()}</p>}
        </div>
      </div>
    </article>
  );
}
function Composer({
  session,
  onPublished,
}: {
  session: Session;
  onPublished: () => void;
}) {
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(false);
  const [uploading, setUploading] = useState(false);
  if (!session.account || !session.csrfToken) return null;
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!session.csrfToken || busy) return;
    setBusy(true);
    try {
      await graphql(
        createPostMutation,
        { input: { title, bodyMarkdown: body } },
        session.csrfToken,
      );
      setTitle('');
      setBody('');
      setError(false);
      onPublished();
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  }
  return (
    <form className="composer" onSubmit={submit}>
      <Avatar
        name={session.account.displayName}
        url={session.account.avatarUrl}
      />
      <div className="compose-fields">
        <input
          aria-label={m.social_title_field()}
          placeholder={m.social_title_field()}
          required
          maxLength={120}
          value={title}
          onChange={(e) => setTitle(e.target.value)}
        />
        <textarea
          aria-label={m.social_compose()}
          placeholder={m.social_compose()}
          required
          value={body}
          onChange={(e) => setBody(e.target.value)}
        />
        <div className="compose-end">
          <label className="upload">
            {m.social_image()}
            <input
              type="file"
              accept="image/png,image/jpeg,image/webp,image/avif"
              disabled={uploading || busy}
              onChange={async (event) => {
                const file = event.target.files?.[0];
                event.target.value = '';
                if (!file || !session.csrfToken) return;
                setUploading(true);
                try {
                  const url = await uploadImage(file, session.csrfToken);
                  const alt = file.name
                    .replaceAll('[', ' ')
                    .replaceAll(']', ' ')
                    .replaceAll('\n', ' ');
                  setBody(
                    (current) => current + '\n\n![' + alt + '](' + url + ')',
                  );
                  setError(false);
                } catch {
                  setError(true);
                } finally {
                  setUploading(false);
                }
              }}
            />
          </label>
          <button className="primary" disabled={busy || uploading}>
            {m.social_publish()}
          </button>
        </div>
        {error && <p role="alert">{m.social_error()}</p>}
      </div>
    </form>
  );
}
function ProfileEditor({
  profile,
  csrf,
  onSaved,
}: {
  profile: Profile;
  csrf: string;
  onSaved: () => void;
}) {
  const [editing, setEditing] = useState(false);
  const [status, setStatus] = useState<'saved' | 'error' | null>(null);
  if (!editing)
    return (
      <>
        <button
          className="primary"
          onClick={() => {
            setEditing(true);
            setStatus(null);
          }}
        >
          {m.social_edit_profile()}
        </button>
        {status === 'saved' && <p role="status">{m.social_profile_saved()}</p>}
      </>
    );
  return (
    <form
      className="profile-editor"
      onSubmit={async (event) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        try {
          await graphql(
            updateProfileMutation,
            {
              input: {
                displayName: String(form.get('displayName') || ''),
                bio: String(form.get('bio') || ''),
                location: String(form.get('location') || ''),
                websiteUrl: String(form.get('websiteUrl') || ''),
              },
            },
            csrf,
          );
          setStatus('saved');
          setEditing(false);
          onSaved();
        } catch {
          setStatus('error');
        }
      }}
    >
      <label>
        {m.social_display_name_label()}
        <input
          name="displayName"
          defaultValue={profile.displayName}
          maxLength={80}
          required
        />
      </label>
      <label>
        {m.social_profile_bio()}
        <textarea name="bio" defaultValue={profile.bio} maxLength={500} />
      </label>
      <label>
        {m.social_location()}
        <input
          name="location"
          defaultValue={profile.location}
          maxLength={120}
        />
      </label>
      <label>
        {m.social_website()}
        <input
          name="websiteUrl"
          type="url"
          defaultValue={profile.websiteUrl || ''}
        />
      </label>
      <button className="primary">{m.social_save_changes()}</button>
      <button type="button" onClick={() => setEditing(false)}>
        {m.social_cancel()}
      </button>
      {status === 'error' && <p role="alert">{m.social_error()}</p>}
    </form>
  );
}
function ProfileSafety({
  profile,
  csrf,
  onChanged,
}: {
  profile: Profile;
  csrf: string;
  onChanged: () => void;
}) {
  const [error, setError] = useState(false);
  const [changed, setChanged] = useState(false);
  async function update(kind: 'block' | 'mute') {
    try {
      await graphql(
        relationshipMutation,
        { id: profile.id, kind, enabled: true },
        csrf,
      );
      setError(false);
      setChanged(true);
      onChanged();
    } catch {
      setError(true);
    }
  }
  return (
    <details className="profile-safety">
      <summary>{m.social_settings()}</summary>
      <button onClick={() => void update('mute')}>{m.social_mute()}</button>
      <button onClick={() => void update('block')}>{m.social_block()}</button>
      {changed && <p role="status">{m.social_relationship_updated()}</p>}
      {error && <p role="alert">{m.social_error()}</p>}
    </details>
  );
}

function App() {
  const [path, setPath] = useState(window.location.pathname);
  const [session, setSession] = useState<Session>({
    account: null,
    csrfToken: null,
  });
  const [page, setPage] = useState<Page | null>(null);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [people, setPeople] = useState<Person[]>([]);
  const [notifications, setNotifications] = useState<Notification[]>([]);
  const [selectedPost, setSelectedPost] = useState<Post | null>(null);
  const [comments, setComments] = useState<Comment[]>([]);
  const [error, setError] = useState(false);
  const [revision, setRevision] = useState(0);
  const [feed, setFeed] = useState('all');
  const [search, setSearch] = useState(
    () => new URLSearchParams(window.location.search).get('q') || '',
  );
  const [term, setTerm] = useState(
    () => new URLSearchParams(window.location.search).get('q') || '',
  );
  const [privacy, setPrivacy] = useState(() => {
    try {
      return (
        Boolean(import.meta.env.VITE_GA_MEASUREMENT_ID) &&
        localStorage.getItem('baudeberries-social-analytics') === null
      );
    } catch {
      return false;
    }
  });
  const [locale, setCurrentLocale] = useState(getLocale());
  const changeLocale = (next: SocialLocale) => {
    void setLocale(next, { reload: false });
    setCurrentLocale(next);
    const url = new URL(window.location.href);
    url.pathname = localizedPath(url.pathname, next);
    window.history.replaceState(null, '', url);
    setPath(url.pathname);
  };
  const refresh = useCallback(() => setRevision((n) => n + 1), []);
  const section = withoutLocale(path).split('/')[1] || 'home';
  useEffect(() => {
    const pop = () => {
      const routeLocale =
        window.location.pathname.match(/^\/(en|es)(?=\/|$)/)?.[1];
      const next =
        routeLocale === 'en' || routeLocale === 'es' ? routeLocale : 'pt';
      if (getLocale() !== next) void setLocale(next, { reload: false });
      setCurrentLocale(next);
      setPath(window.location.pathname);
      const query = new URLSearchParams(window.location.search).get('q') || '';
      setSearch(query);
      setTerm(query);
    };
    window.addEventListener('popstate', pop);
    return () => window.removeEventListener('popstate', pop);
  }, []);
  useEffect(() => {
    let live = true;
    graphql<{ accountSession: Session }>(sessionQuery)
      .then((data) => {
        if (live) setSession(data.accountSession);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [revision]);
  useEffect(() => {
    let live = true;
    setError(false);
    setPage(null);
    setProfile(null);
    setPeople([]);
    setComments([]);
    setNotifications([]);
    setSelectedPost(null);
    const load = async () => {
      if (section === 'profile') {
        const handle = decodeURIComponent(
          withoutLocale(path).split('/')[2] || '',
        );
        const data = await graphql<{
          socialProfile: { profile: Profile; posts: Page };
        }>(profileQuery, { handle });
        if (live) {
          setProfile(data.socialProfile.profile);
          setPage(data.socialProfile.posts);
        }
      } else if (section === 'search' && term.length >= 2) {
        const data = await graphql<{
          socialSearch: { posts: Page; people: Person[] };
        }>(searchQuery, { query: term });
        if (live) {
          setPage(data.socialSearch.posts);
          setPeople(data.socialSearch.people);
        }
      } else if (section === 'notifications') {
        if (!session.account) return;
        const data = await graphql<{
          socialNotifications: { nodes: Notification[] };
        }>(notificationsQuery);
        if (live) setNotifications(data.socialNotifications.nodes);
      } else if (section === 'post') {
        const id = withoutLocale(path).split('/')[2];
        const [post, data] = await Promise.all([
          graphql<{ socialPost: Post }>(postQuery, { id }),
          graphql<{ socialComments: Comment[] }>(commentsQuery, { id }),
        ]);
        if (live) {
          setSelectedPost(post.socialPost);
          setComments(data.socialComments);
        }
      } else if (section === 'home' || section === 'saved') {
        const selected = section === 'saved' ? 'bookmarks' : feed;
        if (
          (selected === 'bookmarks' || selected === 'following') &&
          !session.account
        )
          return;
        const data = await graphql<{ socialPosts: Page }>(feedQuery, {
          first: 10,
          feed: selected === 'all' ? null : selected,
        });
        if (live) setPage(data.socialPosts);
      }
    };
    void load().catch(() => {
      if (live) setError(true);
    });
    return () => {
      live = false;
    };
  }, [path, section, feed, term, revision, session.account?.id]);
  useEffect(() => {
    document.documentElement.lang = locale === 'pt' ? 'pt-BR' : locale;
    document.title = m.social_title();
  }, [locale]);
  async function more() {
    if (!page?.pageInfo.endCursor) return;
    try {
      const data = await graphql<{ socialPosts: Page }>(feedQuery, {
        first: 10,
        after: page.pageInfo.endCursor,
        feed: section === 'saved' ? 'bookmarks' : feed === 'all' ? null : feed,
      });
      setPage({
        nodes: [...page.nodes, ...data.socialPosts.nodes],
        pageInfo: data.socialPosts.pageInfo,
      });
    } catch {
      setError(true);
    }
  }
  async function follow(person: Person) {
    if (!session.csrfToken) {
      window.location.href = accountUrl();
      return;
    }
    try {
      await graphql(
        relationshipMutation,
        { id: person.id, kind: 'follow', enabled: !person.followedByViewer },
        session.csrfToken,
      );
      refresh();
    } catch {
      setError(true);
    }
  }
  async function reply(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!session.csrfToken) {
      window.location.href = accountUrl();
      return;
    }
    const form = event.currentTarget;
    const body = String(new FormData(form).get('body') || '');
    try {
      await graphql(
        commentMutation,
        { id: withoutLocale(path).split('/')[2], body },
        session.csrfToken,
      );
      form.reset();
      refresh();
    } catch {
      setError(true);
    }
  }
  const nav: [string, IconName, string][] = [
    ['/', 'Home', m.social_home()],
    ['/search', 'MagnifyingGlass', m.social_search()],
    ['/notifications', 'Bell', m.social_notifications()],
    ['/saved', 'Bookmark', m.social_saved()],
  ];
  nav.push(['/settings', 'Settings', m.social_settings_navigation()]);
  if (session.account)
    nav.push(['/profile/' + session.account.id, 'Person', m.social_profile()]);
  return (
    <div className="layout">
      <aside className="sidebar">
        <Link to="/" className="brand">
          <img src="/brand-logo.png" alt="" />
          <strong>Baú de Berries</strong>
        </Link>
        <nav>
          {nav.map(([url, icon, label]) => (
            <Link
              key={url}
              to={url}
              className={
                'nav-item' + (withoutLocale(path) === url ? ' selected' : '')
              }
            >
              <Icon name={icon} />
              <span>{label}</span>
            </Link>
          ))}
        </nav>
      </aside>
      <main>
        <header className="topbar">
          <form
            className="search"
            onSubmit={(e) => {
              e.preventDefault();
              const query = search.trim();
              setTerm(query);
              navigate(
                '/search?' + new URLSearchParams({ q: query }).toString(),
              );
            }}
          >
            <Icon name="MagnifyingGlass" />
            <input
              aria-label={m.social_search()}
              placeholder={m.social_search_placeholder()}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </form>
          {session.account ? (
            <Link to={'/profile/' + session.account.id}>
              <Avatar
                name={session.account.displayName}
                url={session.account.avatarUrl}
              />
            </Link>
          ) : (
            <a className="primary" href={accountUrl()}>
              {m.social_login()}
            </a>
          )}
        </header>
        {section === 'settings' ? (
          <section className="social-settings-page">
            <h1>{m.social_settings_navigation()}</h1>
            <h2>{m.social_language()}</h2>
            <LanguageSelect locale={locale} onChange={changeLocale} />
            <h2>{m.social_about()}</h2>
            <p>
              <a href="https://www.baudeberries.com/privacy">
                {m.social_privacy()}
              </a>
            </p>
            <p>
              <a href="https://www.baudeberries.com/terms">
                {m.social_terms()}
              </a>
            </p>
            <button onClick={() => setPrivacy(true)}>
              {m.social_privacy_preferences()}
            </button>
          </section>
        ) : (
          <Banner page={section} />
        )}
        {section === 'home' && (
          <>
            <div className="tabs">
              {['all', 'following'].map((value) => (
                <button
                  key={value}
                  aria-pressed={feed === value}
                  onClick={() => setFeed(value)}
                >
                  {value === 'all' ? m.social_all() : m.social_following()}
                </button>
              ))}
            </div>
            <Composer session={session} onPublished={refresh} />
          </>
        )}
        {profile && (
          <section className="profile">
            <Avatar name={profile.displayName} url={profile.avatarUrl} />
            <h2>{profile.displayName}</h2>
            <p>@{profile.handle}</p>
            <p>{profile.bio}</p>
            <p>
              {profile.followerCount} {m.social_followers()} ·{' '}
              {profile.followingCount} {m.social_following()}
            </p>
            {profile.id === session.account?.id && session.csrfToken && (
              <ProfileEditor
                profile={profile}
                csrf={session.csrfToken}
                onSaved={refresh}
              />
            )}
            {profile.id !== session.account?.id && session.csrfToken && (
              <ProfileSafety
                profile={profile}
                csrf={session.csrfToken}
                onChanged={refresh}
              />
            )}
            {profile.id !== session.account?.id && (
              <button className="primary" onClick={() => void follow(profile)}>
                {profile.followedByViewer
                  ? m.social_following()
                  : m.social_follow()}
              </button>
            )}
          </section>
        )}
        {people.map((person) => (
          <div className="person" key={person.id}>
            <Avatar name={person.displayName} url={person.avatarUrl} />
            <Link to={'/profile/' + person.handle}>{person.displayName}</Link>
            <button onClick={() => void follow(person)}>
              {person.followedByViewer
                ? m.social_following()
                : m.social_follow()}
            </button>
          </div>
        ))}
        {section === 'notifications' &&
          session.csrfToken &&
          notifications.some((n) => !n.readAt) && (
            <button
              className="primary"
              onClick={async () => {
                try {
                  await graphql(
                    readNotificationsMutation,
                    {},
                    session.csrfToken,
                  );
                  refresh();
                } catch {
                  setError(true);
                }
              }}
            >
              {m.social_mark_read()}
            </button>
          )}
        {section === 'notifications' &&
          notifications.map((n) => (
            <article className="post" key={n.id}>
              {n.actor?.displayName} · {n.kind}
            </article>
          ))}
        {selectedPost && (
          <PostCard post={selectedPost} session={session} refresh={refresh} />
        )}
        {section === 'post' && (
          <form className="reply-form" onSubmit={(e) => void reply(e)}>
            <textarea
              name="body"
              required
              placeholder={m.social_reply_placeholder()}
            />
            <button className="primary">{m.social_reply()}</button>
          </form>
        )}
        {comments.map((c) => (
          <article className="post" key={c.id}>
            <strong>{c.authorDisplayName}</strong>
            <SocialMarkdown>{c.bodyMarkdown}</SocialMarkdown>
          </article>
        ))}
        {error && (
          <div role="alert" className="notice">
            {m.social_error()}{' '}
            <button onClick={refresh}>{m.social_retry()}</button>
          </div>
        )}
        {page?.nodes.map((post) => (
          <PostCard
            key={post.id}
            post={post}
            session={session}
            refresh={refresh}
          />
        ))}
        {page && page.nodes.length === 0 && (
          <p className="notice">{m.social_empty()}</p>
        )}
        {page?.pageInfo.hasNextPage &&
          (section === 'home' || section === 'saved') && (
            <button className="more" onClick={() => void more()}>
              {m.social_load_more()}
            </button>
          )}
        {!session.account &&
          (section === 'saved' ||
            section === 'notifications' ||
            feed === 'following') && (
            <p className="notice">
              <a href={accountUrl()}>{m.social_login()}</a>
            </p>
          )}
      </main>
      <aside className="right">
        <section>
          <strong>{m.social_title()}</strong>
          <p>{m.social_description()}</p>
          {!session.account && (
            <a className="primary" href={accountUrl()}>
              {m.social_register()}
            </a>
          )}
        </section>
        <footer className="right-footer">
          <div>
            <a href="https://www.baudeberries.com/privacy">
              {m.social_privacy()}
            </a>
            <span aria-hidden="true"> · </span>
            <a href="https://www.baudeberries.com/terms">{m.social_terms()}</a>
          </div>
          {!session.account && (
            <LanguageSelect locale={locale} onChange={changeLocale} />
          )}
        </footer>
      </aside>
      {privacy && <Privacy onClose={() => setPrivacy(false)} />}
      <Analytics locale={locale} />
    </div>
  );
}
function Privacy({ onClose }: { onClose: () => void }) {
  const save = (value: boolean) => {
    localStorage.setItem('baudeberries-social-analytics', String(value));
    window.dispatchEvent(new Event('social-privacy-change'));
    onClose();
  };
  return (
    <div className="overlay">
      <section role="dialog" aria-modal="true" aria-label={m.social_privacy()}>
        <h2>{m.social_privacy()}</h2>
        <p>{m.social_analytics()}</p>
        <button onClick={() => save(false)}>{m.social_reject()}</button>{' '}
        <button onClick={() => save(true)}>{m.social_accept()}</button>
        <button onClick={onClose}>{m.social_close()}</button>
      </section>
    </div>
  );
}
function Analytics({ locale }: { locale: string }) {
  useEffect(() => {
    const id = import.meta.env.VITE_GA_MEASUREMENT_ID;
    if (!/^G-[A-Z0-9]+$/.test(id ?? '')) return;
    const update = () => {
      const accepted =
        localStorage.getItem('baudeberries-social-analytics') === 'true';
      const target = window as unknown as Window & { [key: string]: unknown };
      target['ga-disable-' + id] = !accepted;
      const layer = (target.dataLayer ??= []) as unknown[];
      function gtag(..._args: unknown[]) {
        layer.push(arguments);
      }
      if (document.getElementById('social-ga')) {
        gtag('consent', 'update', {
          analytics_storage: accepted ? 'granted' : 'denied',
        });
        if (accepted)
          gtag('event', 'page_view', { page_path: window.location.pathname });
        return;
      }
      if (!accepted) return;
      gtag('consent', 'default', {
        analytics_storage: 'granted',
        ad_storage: 'denied',
        ad_user_data: 'denied',
        ad_personalization: 'denied',
      });
      gtag('js', new Date());
      gtag('config', id, { send_page_view: false });
      gtag('event', 'page_view', { page_path: window.location.pathname });
      const script = document.createElement('script');
      script.id = 'social-ga';
      script.async = true;
      script.src = 'https://www.googletagmanager.com/gtag/js?id=' + id;
      document.head.appendChild(script);
    };
    update();
    window.addEventListener('social-privacy-change', update);
    return () => window.removeEventListener('social-privacy-change', update);
  }, [locale]);
  useEffect(() => {
    const track = () => {
      const target = window as unknown as { dataLayer?: unknown[] };
      if (
        localStorage.getItem('baudeberries-social-analytics') === 'true' &&
        document.getElementById('social-ga')
      ) {
        (function (..._args: unknown[]) {
          (target.dataLayer ??= []).push(arguments);
        })('event', 'page_view', { page_path: window.location.pathname });
      }
    };
    window.addEventListener('popstate', track);
    return () => window.removeEventListener('popstate', track);
  }, []);
  return null;
}
const routeLocale = window.location.pathname.match(/^\/(en|es)(?=\/|$)/)?.[1];
if (routeLocale === 'en' || routeLocale === 'es') {
  if (getLocale() !== routeLocale)
    void setLocale(routeLocale, { reload: false });
}
createRoot(document.getElementById('root')!).render(<App />);
