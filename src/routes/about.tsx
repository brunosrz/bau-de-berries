import { createFileRoute } from '@tanstack/react-router';
import { motion } from 'motion/react';
import { ArrowDown, ArrowUpRight, ExternalLink } from 'lucide-react';
import { MemberPage, MemberSection } from '../components/MemberSection';
import { CommunityHeroVisual } from '../components/CommunityHeroVisual';
import { WhatsAppGroupLink } from '../components/WhatsAppGroupLink';
import type { Member } from '../components/MemberSection';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { createSeoHead } from '../lib/seo.js';
import { SiteHeader } from '../components/SiteHeader.js';
import { HeroBackdrop } from '../components/HeroBackdrop.js';

export const Route = createFileRoute('/about')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.page_about_title(),
      description: m.page_about_desc(),
      canonicalPath: isEnglish ? '/en/about' : '/about',
      portuguesePath: '/about',
      englishPath: '/en/about',
      imageAlt: m.page_about_image_alt(),
      imagePath: `/social-card-about-${locale}.png`,
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        {
          name: m.nav_about(),
          path: isEnglish ? '/en/about' : '/about',
        },
      ],
    });
  },
  component: AboutPage,
});

function getMembers(): Member[] {
  return [
    {
      number: '01',
      name: 'Bruno',
      role: m.bruno_role(),
      color: 'rose',
      mark: 'B.',
      intro: m.bruno_intro(),
      footer: m.member_footer(),
      paragraphs: [m.bruno_body(), m.bruno_detail()],
    },
    {
      number: '02',
      name: 'D',
      role: m.d_role(),
      color: 'blue',
      mark: 'D',
      intro: m.d_intro(),
      footer: m.member_footer(),
      paragraphs: [m.d_body(), m.d_detail()],
      reverse: true,
    },
    {
      number: '03',
      name: 'Luna',
      role: m.luna_role(),
      color: 'violet',
      mark: '☾',
      intro: m.luna_intro(),
      footer: m.member_footer(),
      paragraphs: [m.luna_body(), m.luna_detail()],
    },
    {
      number: '04',
      name: 'Pato',
      role: m.pato_role(),
      color: 'amber',
      mark: '🦆',
      intro: m.pato_intro(),
      footer: m.member_footer(),
      paragraphs: [m.pato_body(), m.pato_detail()],
      reverse: true,
    },
    {
      number: '05',
      name: 'Kilzer',
      role: m.kilzer_role(),
      color: 'mint',
      mark: 'K',
      intro: m.kilzer_intro(),
      footer: m.member_footer(),
      paragraphs: [m.kilzer_body(), m.kilzer_detail()],
    },
  ];
}

function AboutPage() {
  const members = getMembers();

  return (
    <main className="overflow-hidden">
      <SiteHeader activePath="/about" />

      <section
        id="top"
        className="relative isolate mx-auto grid min-h-[calc(100svh-5rem)] max-w-7xl items-center gap-5 px-5 py-12 sm:px-8 lg:grid-cols-[minmax(0,1.05fr)_minmax(25rem,0.95fr)] lg:gap-2 lg:py-8"
      >
        <HeroBackdrop />
        <motion.div
          initial={{ opacity: 0, y: 18 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.65 }}
          className="relative z-10 max-w-2xl py-7 lg:py-0"
        >
          <div className="mb-6 flex items-center gap-3 font-mono text-[10px] tracking-[.18em] text-white/55 uppercase sm:text-xs">
            <span className="relative grid size-2 place-items-center">
              <span className="absolute size-2 animate-ping rounded-full bg-emerald-300/50" />
              <span className="relative size-1.5 rounded-full bg-emerald-300" />
            </span>
            {m.hero_kicker()}
          </div>
          <h1 className="font-display max-w-[12ch] text-[clamp(3rem,5vw,3.75rem)] leading-[.96] font-semibold tracking-[-.075em] text-white">
            <span className="block">{m.hero_line_one()}</span>
            <span className="mt-1 block bg-gradient-to-r from-amber-200 via-rose-300 to-violet-300 bg-clip-text text-transparent">
              {m.hero_line_two()}
            </span>
          </h1>
          <p className="mt-6 max-w-xl text-base leading-7 text-white/60 sm:text-lg sm:leading-8">
            {m.hero_copy()}
          </p>
          <div className="mt-8 flex flex-wrap items-center gap-3">
            <a
              href="#equipe"
              className="inline-flex min-h-12 items-center gap-3 rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950 transition hover:-translate-y-0.5 hover:bg-amber-200"
            >
              {m.hero_cta()} <ArrowDown size={16} />
            </a>
            <WhatsAppGroupLink />
          </div>
        </motion.div>

        <CommunityHeroVisual />
      </section>

      <section id="equipe" className="pt-8 pb-10">
        <div className="mx-auto max-w-6xl px-5 pb-4 sm:px-8">
          <p className="font-mono text-[10px] tracking-[.28em] text-amber-200/70 uppercase">
            {m.team_kicker()}
          </p>
          <h2 className="font-display mt-3 text-3xl font-semibold tracking-[-.06em] text-white sm:text-5xl">
            {m.team_title()}
          </h2>
        </div>
        <MemberPage>
          {members.map((member) => (
            <MemberSection key={member.number} member={member} />
          ))}
        </MemberPage>
      </section>

      <section id="final" className="mx-auto max-w-6xl px-5 py-24 sm:px-8">
        <div className="rounded-[2rem] border border-white/10 bg-gradient-to-br from-white/[.07] to-white/[.02] px-7 py-12 text-center sm:px-12 sm:py-16">
          <p className="font-mono text-[10px] tracking-[.28em] text-amber-200/70 uppercase">
            {m.outro_kicker()}
          </p>
          <h2 className="font-display mx-auto mt-5 max-w-3xl text-4xl leading-tight font-semibold tracking-[-.07em] text-white sm:text-6xl">
            {m.outro_title()}
          </h2>
          <p className="mx-auto mt-5 max-w-xl text-sm leading-7 text-white/55 sm:text-base">
            {m.outro_copy()}
          </p>
          <a
            href="https://www.youtube.com/@yatsuragames"
            target="_blank"
            rel="noreferrer"
            className="mt-8 inline-flex items-center gap-2 rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950 transition hover:bg-amber-200"
          >
            {m.allen_cta()} <ExternalLink size={15} />
          </a>
          <a
            href="#top"
            className="mt-7 flex items-center justify-center gap-2 text-sm font-semibold text-white/60 transition hover:text-amber-200"
          >
            {m.back_top()} <ArrowUpRight size={15} />
          </a>
        </div>
      </section>

      <footer className="mx-auto flex max-w-7xl flex-col items-center justify-between gap-3 border-t border-white/10 px-5 py-7 text-center font-mono text-[9px] tracking-[.16em] text-white/35 uppercase sm:flex-row sm:px-8 sm:text-left">
        <span>
          {m.site_name()} — {m.footer_line()}
        </span>
        <div className="flex flex-wrap items-center justify-center gap-5 sm:justify-end">
          <a
            href={localizeHref('/roadmap')}
            className="transition hover:text-sky-300"
          >
            {m.nav_roadmap()}
          </a>
          <a
            href={localizeHref('/privacy')}
            className="transition hover:text-sky-300"
          >
            {m.privacy_page_title()}
          </a>
          <a
            href={localizeHref('/terms')}
            className="transition hover:text-sky-300"
          >
            {m.terms_page_title()}
          </a>
          <span>{m.footer_signoff()}</span>
        </div>
      </footer>
    </main>
  );
}
