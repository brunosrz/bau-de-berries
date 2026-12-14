import { useState } from 'react';
import { Menu, X } from 'lucide-react';
import { useQuery } from '@tanstack/react-query';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { getAccountSession } from '@baudeberries/api-client/graphql';
import { getSocialAppOrigin, getStoreAppOrigin } from '../lib/app-origins.js';

type SitePath =
  | '/'
  | '/about'
  | '/social'
  | '/store'
  | '/compilado'
  | '/podcast'
  | '/roadmap'
  | '/gallery'
  | '/contributions'
  | '/privacy'
  | '/terms'
  | '/dashboard'
  | '/login'
  | '/register';

type SiteHeaderProps = {
  activePath: SitePath;
};

export function SiteHeader({ activePath }: SiteHeaderProps) {
  const [menuOpen, setMenuOpen] = useState(false);
  const locale = getLocale();
  const nextLocale = locale === 'pt' ? 'en' : 'pt';
  const socialHomeUrl = `${getSocialAppOrigin()}${locale === 'en' ? '/en/' : '/'}`;
  const storeHomeUrl = `${getStoreAppOrigin()}${locale === 'en' ? '/en' : '/'}`;
  const loginHref = `${localizeHref('/login')}?returnTo=${encodeURIComponent(socialHomeUrl)}`;
  const registerHref = `${localizeHref('/register')}?returnTo=${encodeURIComponent(socialHomeUrl)}`;
  const session = useQuery({
    queryKey: ['account-session'],
    queryFn: getAccountSession,
    staleTime: 0,
    refetchOnMount: 'always',
    refetchOnWindowFocus: true,
    retry: false,
  });
  const isSignedIn =
    session.isSuccess &&
    !session.isFetching &&
    !session.isPending &&
    session.data.account?.active === true;
  const sessionResolved =
    !session.isPending &&
    !session.isFetching &&
    (!session.isSuccess || session.data.account?.active !== true);
  const links = [
    { path: '/', label: m.nav_home() },
    { path: '/about', label: m.nav_about() },
    { path: '/social', label: m.nav_social() },
    { path: '/store', label: m.nav_store() },
    { path: '/compilado', label: m.nav_compilation() },
    { path: '/podcast', label: m.nav_podcast() },
    { path: '/roadmap', label: m.nav_roadmap() },
    { path: '/gallery', label: m.nav_gallery() },
  ] satisfies { path: SitePath; label: string }[];

  return (
    <header className="relative z-30 mx-auto flex w-full max-w-7xl items-center justify-between gap-4 px-5 py-5 sm:px-8">
      <a
        href={localizeHref('/')}
        className="font-display flex min-w-0 items-center gap-3 text-sm font-semibold tracking-tight text-white"
      >
        <img
          src="/brand/favicon-options/favicon-option-3-128.png"
          alt=""
          aria-hidden="true"
          className="size-9 shrink-0"
        />
        <span className="truncate">{m.site_name()}</span>
      </a>

      <nav
        aria-label={m.nav_main()}
        className="hidden items-center gap-5 lg:flex xl:gap-7"
      >
        {links.map((link) => (
          <a
            key={link.path}
            href={
              link.path === '/social'
                ? socialHomeUrl
                : link.path === '/store'
                  ? storeHomeUrl
                  : localizeHref(link.path)
            }
            aria-current={activePath === link.path ? 'page' : undefined}
            className={`text-sm whitespace-nowrap transition ${
              activePath === link.path
                ? 'text-sky-300'
                : 'text-white/60 hover:text-white'
            }`}
          >
            {link.label}
          </a>
        ))}
        <LanguageLink
          activePath={activePath}
          locale={locale}
          nextLocale={nextLocale}
        />
        {isSignedIn ? (
          <a
            href={localizeHref('/dashboard')}
            aria-current={activePath === '/dashboard' ? 'page' : undefined}
            className="rounded-full bg-white px-4 py-2 text-sm font-semibold text-zinc-950"
          >
            {m.dashboard_nav()}
          </a>
        ) : sessionResolved ? (
          <div className="flex items-center gap-2">
            <a
              href={loginHref}
              className="rounded-full border border-white/20 px-3 py-2 text-sm text-white/80 hover:border-sky-300 hover:text-white"
            >
              {m.social_header_login()}
            </a>
            <a
              href={registerHref}
              className="rounded-full bg-white px-3 py-2 text-sm font-semibold text-zinc-950"
            >
              {m.social_header_register()}
            </a>
          </div>
        ) : null}
      </nav>

      <div className="flex shrink-0 items-center gap-2 lg:hidden">
        <LanguageLink
          activePath={activePath}
          locale={locale}
          nextLocale={nextLocale}
        />
        <button
          type="button"
          aria-label={menuOpen ? m.nav_close_menu() : m.nav_open_menu()}
          aria-expanded={menuOpen}
          aria-controls="site-navigation-mobile"
          onClick={() => setMenuOpen((open) => !open)}
          className="grid size-10 place-items-center rounded-full border border-white/15 text-white/80 transition hover:border-sky-300 hover:text-sky-200"
        >
          {menuOpen ? <X size={18} /> : <Menu size={18} />}
        </button>
      </div>

      <nav
        id="site-navigation-mobile"
        aria-label={m.nav_main()}
        aria-hidden={!menuOpen}
        className={`absolute top-full right-4 left-4 gap-1 rounded-2xl border border-white/10 bg-zinc-950/95 p-3 shadow-2xl backdrop-blur sm:right-8 sm:left-8 ${menuOpen ? 'grid' : 'hidden'}`}
      >
        {links.map((link) => (
          <a
            key={link.path}
            href={
              link.path === '/social'
                ? socialHomeUrl
                : link.path === '/store'
                  ? storeHomeUrl
                  : localizeHref(link.path)
            }
            aria-current={activePath === link.path ? 'page' : undefined}
            onClick={() => setMenuOpen(false)}
            className={`rounded-xl px-4 py-3 text-sm transition ${
              activePath === link.path
                ? 'bg-sky-300/10 text-sky-200'
                : 'text-white/70 hover:bg-white/[.06] hover:text-white'
            }`}
          >
            {link.label}
          </a>
        ))}
        {isSignedIn ? (
          <a
            href={localizeHref('/dashboard')}
            aria-current={activePath === '/dashboard' ? 'page' : undefined}
            onClick={() => setMenuOpen(false)}
            className="rounded-xl bg-white px-4 py-3 text-center text-sm font-semibold text-zinc-950"
          >
            {m.dashboard_nav()}
          </a>
        ) : sessionResolved ? (
          <div className="grid grid-cols-2 gap-2 border-t border-white/10 pt-2">
            <a
              href={loginHref}
              onClick={() => setMenuOpen(false)}
              className="rounded-xl border border-white/15 px-4 py-3 text-center text-sm text-white"
            >
              {m.social_header_login()}
            </a>
            <a
              href={registerHref}
              onClick={() => setMenuOpen(false)}
              className="rounded-xl bg-white px-4 py-3 text-center text-sm font-semibold text-zinc-950"
            >
              {m.social_header_register()}
            </a>
          </div>
        ) : null}
      </nav>
    </header>
  );
}

function LanguageLink({
  activePath,
  locale,
  nextLocale,
}: {
  activePath: SitePath;
  locale: 'en' | 'pt';
  nextLocale: 'en' | 'pt';
}) {
  return (
    <a
      href={localizeHref(activePath, { locale: nextLocale })}
      lang={nextLocale === 'en' ? 'en' : 'pt-BR'}
      aria-label={m.language_toggle_aria({
        current: locale === 'en' ? 'English' : 'Português',
        target: nextLocale === 'en' ? 'English' : 'Português',
      })}
      className="inline-flex h-[38px] items-center gap-1.5 rounded-[.6rem] border border-white/15 bg-zinc-900 px-2.5 font-mono text-[10px] font-medium tracking-wider uppercase transition hover:border-sky-300/50"
    >
      <span className={locale === 'pt' ? 'text-sky-300' : 'text-white'}>
        PT
      </span>
      <span aria-hidden="true" className="text-white/35">
        /
      </span>
      <span className={locale === 'en' ? 'text-sky-300' : 'text-white'}>
        EN
      </span>
    </a>
  );
}
