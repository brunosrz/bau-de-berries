import { useEffect, useState } from 'react';
import {
  Compass,
  ExternalLink,
  FilePlus2,
  Globe2,
  House,
  Search,
  Bell,
  UserRound,
  Moon,
  Sun,
} from 'lucide-react';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { accountAppHref } from '../lib/account-app.js';

type SocialSidebarProps = {
  signedIn: boolean;
  profileHref: string | null;
};

export function SocialSidebar({ signedIn, profileHref }: SocialSidebarProps) {
  const locale = getLocale();
  const nextLocale = locale === 'pt' ? 'en' : 'pt';
  const [theme, setTheme] = useState<'dark' | 'light'>('dark');
  const returnTo =
    typeof window === 'undefined' ? undefined : window.location.href;

  useEffect(() => {
    const saved = window.localStorage.getItem('baudeberries-social-theme');
    if (saved === 'light' || saved === 'dark') setTheme(saved);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    window.localStorage.setItem('baudeberries-social-theme', theme);
  }, [theme]);

  return (
    <aside className="border-b border-white/10 bg-[#0d0d10] px-4 py-4 lg:sticky lg:top-0 lg:h-screen lg:border-r lg:border-b-0 lg:px-5 lg:py-7">
      <div className="flex items-center justify-between gap-4 lg:block">
        <a
          href="https://www.baudeberries.com/"
          className="flex min-w-0 items-center gap-3 text-sm font-semibold text-white"
        >
          <img
            src="https://www.baudeberries.com/brand/favicon-options/favicon-option-3-128.png"
            alt=""
            aria-hidden="true"
            className="size-9 shrink-0 rounded-lg"
          />
          <span className="truncate">{m.site_name()}</span>
        </a>
        <a
          href={localizeHref('/', { locale: nextLocale })}
          aria-label={m.language_toggle_aria({
            current:
              locale === 'pt'
                ? m.gallery_language_pt()
                : m.gallery_language_en(),
            target:
              locale === 'pt'
                ? m.gallery_language_en()
                : m.gallery_language_pt(),
          })}
          className="inline-flex shrink-0 items-center gap-2 rounded-full border border-white/15 px-3 py-2 text-xs text-white/75 hover:border-sky-200/50"
        >
          <Globe2 size={15} aria-hidden="true" />
          {nextLocale.toUpperCase()}
        </a>
      </div>

      <p className="mt-9 hidden px-3 font-mono text-[10px] tracking-[.25em] text-sky-300 uppercase lg:block">
        {m.page_social_kicker()}
      </p>
      <nav
        aria-label={m.social_navigation()}
        className="mt-3 flex gap-2 overflow-x-auto lg:grid"
      >
        <a
          href="#feed"
          className="flex shrink-0 items-center gap-3 rounded-xl bg-sky-300/10 px-3 py-3 text-sm text-sky-100"
        >
          <House size={17} aria-hidden="true" />
          {m.social_nav_feed()}
        </a>
        <a
          href="#social-search"
          className="flex shrink-0 items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
        >
          <Search size={17} aria-hidden="true" />
          {m.social_nav_search()}
        </a>
        <a
          href="#social-notifications"
          className="flex shrink-0 items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
        >
          <Bell size={17} aria-hidden="true" />
          {m.social_nav_notifications()}
        </a>
        <a
          href={
            signedIn ? '#social-composer' : accountAppHref('/login', returnTo)
          }
          className="flex shrink-0 items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
        >
          <FilePlus2 size={17} aria-hidden="true" />
          {m.social_nav_publish()}
        </a>
        {signedIn && profileHref ? (
          <a
            href={profileHref}
            className="flex shrink-0 items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
          >
            <UserRound size={17} aria-hidden="true" />
            {m.social_nav_profile()}
          </a>
        ) : signedIn ? (
          <a
            href={profileHref ?? '#feed'}
            className="flex shrink-0 items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
          >
            <UserRound size={17} aria-hidden="true" />
            {m.social_nav_account()}
          </a>
        ) : (
          <a
            href={accountAppHref('/login', returnTo)}
            className="flex shrink-0 items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
          >
            <UserRound size={17} aria-hidden="true" />
            {m.social_nav_sign_in()}
          </a>
        )}
        {!signedIn ? (
          <a
            href={accountAppHref('/register', returnTo)}
            className="flex shrink-0 items-center gap-3 rounded-xl px-3 py-3 text-left text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
          >
            <Compass size={17} aria-hidden="true" />
            {m.social_nav_join()}
          </a>
        ) : null}
      </nav>

      <button
        type="button"
        onClick={() =>
          setTheme((value) => (value === 'dark' ? 'light' : 'dark'))
        }
        aria-label={
          theme === 'dark' ? m.social_theme_light() : m.social_theme_dark()
        }
        className="mt-5 inline-flex items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/65 hover:bg-white/[.06] hover:text-white"
      >
        {theme === 'dark' ? (
          <Sun size={17} aria-hidden="true" />
        ) : (
          <Moon size={17} aria-hidden="true" />
        )}
        {theme === 'dark' ? m.social_theme_light() : m.social_theme_dark()}
      </button>

      <a
        href="https://www.baudeberries.com/"
        className="mt-8 hidden items-center gap-3 rounded-xl px-3 py-3 text-sm text-white/45 hover:bg-white/[.06] hover:text-white lg:flex"
      >
        <ExternalLink size={16} aria-hidden="true" />
        {m.social_nav_main_site()}
      </a>
    </aside>
  );
}
