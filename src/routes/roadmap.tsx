import { createFileRoute } from '@tanstack/react-router';
import ReactMarkdown from 'react-markdown';
import rehypeSanitize from 'rehype-sanitize';
import remarkGfm from 'remark-gfm';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import roadmapPortuguese from '../../ROADMAP.md?raw';
import changelogPortuguese from '../../CHANGELOG.md?raw';
import roadmapEnglish from '../../content/roadmap.en.md?raw';
import changelogEnglish from '../../content/changelog.en.md?raw';
import release from '../../content/version.json';

const siteUrl = 'https://desenvolvedores-jogos.brunosrz.com';
const repositoryUrl = 'https://github.com/brunosrz/desenvolvedores-de-jogos';

export const Route = createFileRoute('/roadmap')({
  head: () => {
    const locale = getLocale();
    const englishUrl = `${siteUrl}/en/roadmap`;
    const canonicalUrl = locale === 'en' ? englishUrl : `${siteUrl}/roadmap`;

    return {
      meta: [
        { title: m.page_roadmap_title() },
        { name: 'description', content: m.page_roadmap_desc() },
        { property: 'og:type', content: 'website' },
        { property: 'og:site_name', content: 'Desenvolvedores de Jogos' },
        { property: 'og:title', content: m.page_roadmap_title() },
        { property: 'og:description', content: m.page_roadmap_desc() },
        { property: 'og:url', content: canonicalUrl },
      ],
      links: [
        { rel: 'canonical', href: canonicalUrl },
        { rel: 'alternate', hrefLang: 'pt-BR', href: `${siteUrl}/roadmap` },
        { rel: 'alternate', hrefLang: 'en', href: englishUrl },
        { rel: 'alternate', hrefLang: 'x-default', href: `${siteUrl}/roadmap` },
      ],
    };
  },
  component: RoadmapPage,
});

function Markdown({ source }: { source: string }) {
  return (
    <div className="roadmap-prose">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[rehypeSanitize]}
        components={{
          h1: ({ children }) => (
            <h2 className="font-display text-2xl font-semibold tracking-tight text-white sm:text-3xl">
              {children}
            </h2>
          ),
          h2: ({ children }) => (
            <h2 className="font-display mt-9 border-t border-white/10 pt-6 text-xl font-semibold tracking-tight text-white first:mt-0 first:border-0 first:pt-0 sm:text-2xl">
              {children}
            </h2>
          ),
          h3: ({ children }) => (
            <h3 className="mt-6 text-sm font-semibold tracking-wide text-sky-200 uppercase">
              {children}
            </h3>
          ),
          p: ({ children }) => (
            <p className="mt-3 max-w-3xl text-sm leading-7 text-white/65 sm:text-base sm:leading-8">
              {children}
            </p>
          ),
          ul: ({ children }) => (
            <ul className="mt-4 space-y-3 text-sm leading-7 text-white/70 sm:text-base sm:leading-8">
              {children}
            </ul>
          ),
          li: ({ children }) => (
            <li className="relative pl-5 before:absolute before:top-[0.78em] before:left-0 before:size-1.5 before:rounded-full before:bg-sky-300">
              {children}
            </li>
          ),
          a: ({ href, children }) => (
            <a
              href={href}
              className="text-sky-300 underline decoration-sky-300/30 underline-offset-4 transition hover:text-sky-200"
            >
              {children}
            </a>
          ),
          strong: ({ children }) => (
            <strong className="font-semibold text-white">{children}</strong>
          ),
        }}
      >
        {source}
      </ReactMarkdown>
    </div>
  );
}

function RoadmapPage() {
  const isEnglish = getLocale() === 'en';
  const roadmap = isEnglish ? roadmapEnglish : roadmapPortuguese;
  const changelog = isEnglish ? changelogEnglish : changelogPortuguese;
  const formattedDate = new Intl.DateTimeFormat(isEnglish ? 'en-US' : 'pt-BR', {
    dateStyle: 'long',
    timeZone: 'UTC',
  }).format(new Date(`${release.date}T12:00:00Z`));

  return (
    <main className="min-h-screen overflow-hidden">
      <header className="mx-auto flex w-full max-w-7xl items-center justify-between px-5 py-5 sm:px-8">
        <a
          href={isEnglish ? '/en' : '/'}
          className="font-display flex items-center gap-3 text-sm font-semibold tracking-tight text-white"
        >
          <img
            src="/favicon.svg"
            alt=""
            aria-hidden="true"
            className="size-9"
          />
          <span>Desenvolvedores de Jogos</span>
        </a>
        <nav
          className="flex items-center gap-4 sm:gap-7"
          aria-label={m.nav_main()}
        >
          <a
            href={isEnglish ? '/en#equipe' : '/#equipe'}
            className="text-sm text-white/60 transition hover:text-white"
          >
            {m.nav_team()}
          </a>
          <a
            href={isEnglish ? '/en#final' : '/#final'}
            className="hidden text-sm text-white/60 transition hover:text-white sm:block"
          >
            {m.nav_about()}
          </a>
          <a
            href={isEnglish ? '/en/roadmap' : '/roadmap'}
            aria-current="page"
            className="hidden text-sm text-sky-300 transition sm:block"
          >
            {m.nav_roadmap()}
          </a>
          <a
            href={isEnglish ? '/roadmap' : '/en/roadmap'}
            className="rounded-full border border-white/15 px-3 py-1.5 font-mono text-[10px] tracking-widest text-white/75 uppercase transition hover:border-sky-300 hover:text-sky-200"
          >
            {isEnglish ? 'PT' : 'EN'}
          </a>
        </nav>
      </header>

      <section className="relative isolate border-y border-white/10 bg-[radial-gradient(ellipse_at_80%_0%,rgba(54,123,190,0.16),transparent_45%),#101012]">
        <div className="mx-auto max-w-5xl px-5 py-16 sm:px-8 sm:py-20">
          <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
            {m.page_roadmap_kicker()}
          </p>
          <h1 className="font-display mt-4 max-w-3xl text-4xl leading-[1.02] font-semibold tracking-[-.06em] text-white sm:text-6xl">
            {m.page_roadmap_title()}
          </h1>
          <p className="mt-5 max-w-2xl text-base leading-7 text-white/60 sm:text-lg sm:leading-8">
            {m.page_roadmap_desc()}
          </p>
          <div className="mt-8 flex flex-wrap gap-3 text-xs font-medium">
            <a
              href="#roadmap"
              className="rounded-full border border-white/15 px-4 py-2.5 text-white/75 transition hover:border-sky-300/50 hover:text-sky-200"
            >
              {m.page_roadmap_nav_roadmap()}
            </a>
            <a
              href="#changelog"
              className="rounded-full border border-white/15 px-4 py-2.5 text-white/75 transition hover:border-sky-300/50 hover:text-sky-200"
            >
              {m.page_roadmap_nav_changelog()}
            </a>
          </div>
        </div>
      </section>

      <div className="mx-auto max-w-5xl px-5 py-10 sm:px-8 sm:py-14">
        <section
          id="roadmap"
          className="scroll-mt-8 rounded-3xl border border-white/10 bg-white/[.025] p-6 sm:p-9"
        >
          <div className="mb-7 flex flex-wrap items-center justify-between gap-3 border-b border-white/10 pb-5">
            <h2 className="font-display text-lg font-semibold text-white sm:text-xl">
              {m.page_roadmap_title()}
            </h2>
            <a
              href={`${repositoryUrl}/blob/main/ROADMAP.md`}
              target="_blank"
              rel="noreferrer"
              className="text-xs font-medium text-sky-300 transition hover:text-sky-200"
            >
              {m.page_roadmap_source()}
            </a>
          </div>
          <Markdown source={roadmap} />
          <p className="mt-8 border-t border-white/10 pt-5 font-mono text-[10px] leading-5 tracking-[.12em] text-white/40 uppercase">
            {m.page_roadmap_note()}
          </p>
        </section>

        <section
          id="changelog"
          className="mt-8 scroll-mt-8 rounded-3xl border border-white/10 bg-white/[.025] p-6 sm:p-9"
        >
          <div className="mb-7 flex flex-wrap items-center justify-between gap-3 border-b border-white/10 pb-5">
            <div>
              <h2 className="font-display text-lg font-semibold text-white sm:text-xl">
                {m.page_roadmap_changelog()}
              </h2>
              <p className="mt-1 text-xs text-white/45">
                {m.page_roadmap_latest_release()} · {formattedDate}
              </p>
            </div>
            <a
              href={`${repositoryUrl}/blob/main/CHANGELOG.md`}
              target="_blank"
              rel="noreferrer"
              className="text-xs font-medium text-sky-300 transition hover:text-sky-200"
            >
              {m.page_roadmap_full_changelog()}
            </a>
          </div>
          <Markdown source={changelog} />
        </section>
      </div>

      <footer className="mx-auto flex max-w-7xl flex-col items-center justify-between gap-3 border-t border-white/10 px-5 py-7 text-center font-mono text-[9px] tracking-[.16em] text-white/35 uppercase sm:flex-row sm:px-8 sm:text-left">
        <span>Desenvolvedores de Jogos — {m.footer_line()}</span>
        <a
          href={isEnglish ? '/en' : '/'}
          className="transition hover:text-sky-300"
        >
          {m.page_roadmap_back_home()}
        </a>
      </footer>
    </main>
  );
}
