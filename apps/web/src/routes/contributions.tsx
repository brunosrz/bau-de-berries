import { createFileRoute } from '@tanstack/react-router';
import { useState } from 'react';
import { ArrowUpRight, Check, Copy, ExternalLink } from 'lucide-react';
import { HeroBackdrop } from '../components/HeroBackdrop.js';
import { SiteHeader } from '../components/SiteHeader.js';
import { createSeoHead } from '../lib/seo.js';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';

const donors = [
  { name: 'Natanael', amountInCents: 11 },
  { name: 'Tomaz', amountInCents: 500 },
  { name: 'Bruno', amountInCents: 522 },
  { name: 'Device Black', amountInCents: 3900 },
  { name: 'Wanderson', amountInCents: 67 },
  { name: 'Edmilson', amountInCents: 100 },
] satisfies { name: string; amountInCents: number }[];

const totalInCents = donors.reduce(
  (total, donor) => total + donor.amountInCents,
  0,
);
const pixKey = 'bruno.soarxz@gmail.com';
const pixPayload =
  '00020126580014BR.GOV.BCB.PIX01363da10398-8ddb-46a0-ac98-4b868b8250305204000053039865802BR5921Bruno Soares da Silva6009SAO PAULO62140510Xq07gaXx4863047568';
const paymentUrl =
  'https://nubank.com.br/cobrar/18s86c/6b15b744-1c3c-4474-b3f2-6a1abb2ebc17';

export const Route = createFileRoute('/contributions')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.contributions_page_title(),
      description: m.contributions_page_description(),
      canonicalPath: isEnglish ? '/en/contributions' : '/contributions',
      portuguesePath: '/contributions',
      englishPath: '/en/contributions',
      imageAlt: m.contributions_page_image_alt(),
      imagePath: `/social-card-contributions-${locale}.png`,
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        {
          name: m.contributions_page_name(),
          path: isEnglish ? '/en/contributions' : '/contributions',
        },
      ],
    });
  },
  component: SupportPage,
});

function formatCurrency(amountInCents: number, locale: 'pt' | 'en' | 'es') {
  return new Intl.NumberFormat(
    locale === 'pt' ? 'pt-BR' : locale === 'es' ? 'es-ES' : 'en-US',
    {
      style: 'currency',
      currency: 'BRL',
    },
  ).format(amountInCents / 100);
}

function SupportPage() {
  const locale = getLocale();
  const total = formatCurrency(totalInCents, locale);
  const goalInCents = 10200;
  const goalAmount = formatCurrency(goalInCents, locale);
  const goalProgress = Math.min(
    Math.round((totalInCents / goalInCents) * 100),
    100,
  );

  return (
    <main className="min-h-screen overflow-hidden bg-[#09090b] text-white">
      <SiteHeader activePath="/contributions" />
      <section className="relative isolate border-y border-white/10 bg-[#101012]">
        <HeroBackdrop
          primaryColor="rgba(52, 211, 153, 0.2)"
          secondaryColor="rgba(251, 191, 36, 0.14)"
        />
        <div className="relative mx-auto max-w-7xl px-5 py-16 sm:px-8 sm:py-20">
          <p className="font-mono text-[10px] tracking-[.28em] text-emerald-300 uppercase">
            {m.contributions_kicker()}
          </p>
          <h1 className="font-display mt-5 max-w-4xl text-4xl leading-[1.04] font-semibold tracking-[-.065em] text-white sm:text-5xl lg:text-6xl">
            {m.contributions_page_name()}
          </h1>
          <p className="mt-6 max-w-2xl text-base leading-7 text-white/60 sm:text-lg sm:leading-8">
            {m.contributions_intro()}
          </p>
        </div>
      </section>

      <div className="mx-auto max-w-7xl space-y-16 px-5 py-12 sm:px-8 sm:py-16">
        <section
          aria-label={m.contributions_summary_aria()}
          className="grid gap-5 lg:grid-cols-[.8fr_1.2fr]"
        >
          <div className="rounded-3xl border border-emerald-300/20 bg-emerald-300/[.055] p-6 sm:p-8">
            <p className="font-mono text-[10px] tracking-[.22em] text-emerald-200/80 uppercase">
              {m.contributions_total_label()}
            </p>
            <p className="font-display mt-4 text-5xl font-semibold tracking-[-.07em] text-white sm:text-6xl">
              {total}
            </p>
            <p className="mt-3 max-w-sm text-sm leading-6 text-white/55">
              {m.contributions_total_description()}
            </p>
          </div>

          <div className="rounded-3xl border border-white/10 bg-white/[.025] p-6 sm:p-8">
            <div className="flex flex-wrap items-start justify-between gap-4">
              <div>
                <p className="font-mono text-[10px] tracking-[.22em] text-amber-200/80 uppercase">
                  {m.contributions_second_goal_label()}
                </p>
                <h2 className="font-display mt-3 text-2xl font-semibold tracking-[-.05em] text-white sm:text-3xl">
                  {m.contributions_domain_goal_title()}
                </h2>
                <p className="mt-2 text-sm leading-6 text-white/55">
                  {m.contributions_domain_goal_description()}
                </p>
              </div>
              <span className="rounded-full border border-emerald-300/25 bg-emerald-300/10 px-3 py-1.5 font-mono text-[9px] tracking-[.12em] text-emerald-200 uppercase">
                {m.contributions_first_goal_reached()}
              </span>
            </div>
            <div
              className="mt-7"
              role="progressbar"
              aria-valuenow={goalProgress}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-label={m.contributions_goal_progress_aria({
                current: total,
                goal: goalAmount,
              })}
            >
              <div className="flex justify-between gap-4 font-mono text-[10px] tracking-[.12em] text-white/55">
                <span>{total}</span>
                <span>{goalAmount}</span>
              </div>
              <div className="mt-2 h-2 overflow-hidden rounded-full bg-white/10">
                <div
                  className="h-full rounded-full bg-gradient-to-r from-emerald-300 to-amber-200"
                  style={{ width: `${goalProgress}%` }}
                />
              </div>
            </div>
            <p className="mt-5 text-xs leading-5 text-white/45">
              {m.contributions_second_goal_note()}
            </p>
          </div>
        </section>

        <section>
          <div className="max-w-3xl">
            <p className="font-mono text-[10px] tracking-[.24em] text-amber-200 uppercase">
              {m.contributions_people_kicker()}
            </p>
            <h2 className="font-display mt-3 text-3xl font-semibold tracking-[-.06em] text-white sm:text-4xl">
              {m.contributions_people_title()}
            </h2>
            <p className="mt-3 text-sm leading-6 text-white/55 sm:text-base sm:leading-7">
              {m.contributions_people_copy()}
            </p>
          </div>
          <ul className="mt-7 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {donors.map((donor, index) => (
              <li
                key={donor.name}
                className="flex items-center justify-between gap-4 rounded-2xl border border-white/10 bg-white/[.025] px-5 py-4"
              >
                <div className="flex min-w-0 items-center gap-3">
                  <span className="grid size-9 shrink-0 place-items-center rounded-full bg-gradient-to-br from-amber-200/20 to-emerald-300/15 font-mono text-[10px] text-amber-100">
                    {String(index + 1).padStart(2, '0')}
                  </span>
                  <span className="truncate text-sm font-medium text-white/85">
                    {donor.name}
                  </span>
                </div>
                <strong className="shrink-0 text-sm font-semibold text-emerald-200">
                  {formatCurrency(donor.amountInCents, locale)}
                </strong>
              </li>
            ))}
          </ul>
        </section>

        <section className="grid gap-6 rounded-[2rem] border border-amber-200/15 bg-gradient-to-br from-amber-200/[.055] via-white/[.02] to-emerald-300/[.045] p-6 sm:p-9 lg:grid-cols-[.85fr_1.15fr] lg:gap-12">
          <div>
            <p className="font-mono text-[10px] tracking-[.24em] text-amber-200 uppercase">
              {m.contributions_pix_kicker()}
            </p>
            <h2 className="font-display mt-3 text-3xl font-semibold tracking-[-.06em] text-white sm:text-4xl">
              {m.contributions_pix_title()}
            </h2>
            <p className="mt-4 text-sm leading-7 text-white/60 sm:text-base">
              {m.contributions_pix_description()}
            </p>
            <a
              href={paymentUrl}
              target="_blank"
              rel="noreferrer"
              className="mt-6 inline-flex min-h-11 items-center gap-2 rounded-full bg-amber-200 px-5 py-3 text-sm font-semibold text-zinc-950 transition hover:-translate-y-0.5 hover:bg-amber-100"
            >
              {m.contributions_open_payment()} <ArrowUpRight size={15} />
            </a>
          </div>

          <div className="space-y-5">
            <div className="rounded-2xl border border-white/10 bg-zinc-950/55 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <p className="text-xs font-semibold text-white">
                    {m.contributions_pix_email_label()}
                  </p>
                  <code className="mt-2 block text-sm break-all text-emerald-200">
                    {pixKey}
                  </code>
                </div>
                <CopyButton value={pixKey} />
              </div>
            </div>

            <div className="rounded-2xl border border-white/10 bg-zinc-950/55 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <p className="text-xs font-semibold text-white">
                  {m.contributions_pix_payload_label()}
                </p>
                <CopyButton value={pixPayload} />
              </div>
              <code className="mt-3 block max-h-28 overflow-auto rounded-xl bg-black/35 p-3 font-mono text-[10px] leading-5 break-all text-white/65">
                {pixPayload}
              </code>
            </div>

            <dl className="grid gap-x-5 gap-y-3 px-1 text-xs sm:grid-cols-2">
              <div>
                <dt className="text-white/40">
                  {m.contributions_pix_recipient()}
                </dt>
                <dd className="mt-1 font-medium text-white/75">
                  Bruno Soares da Silva
                </dd>
              </div>
              <div>
                <dt className="text-white/40">{m.contributions_pix_bank()}</dt>
                <dd className="mt-1 font-medium text-white/75">
                  {m.contributions_pix_bank_name()}
                </dd>
              </div>
              <div>
                <dt className="text-white/40">
                  {m.contributions_pix_tax_id()}
                </dt>
                <dd className="mt-1 font-medium text-white/75">
                  •••.278.228-••
                </dd>
              </div>
            </dl>
            <p className="flex items-start gap-2 px-1 text-[11px] leading-5 text-white/40">
              <ExternalLink size={13} className="mt-0.5 shrink-0" />
              {m.contributions_external_payment_note()}
            </p>
          </div>
        </section>
      </div>

      <footer className="border-t border-white/10 px-5 py-7 text-center font-mono text-[9px] tracking-[.16em] text-white/35 uppercase">
        <div className="flex flex-wrap items-center justify-center gap-4">
          <a
            href={localizeHref('/')}
            className="transition hover:text-emerald-200"
          >
            {m.site_name()}
          </a>
          <a
            href={localizeHref('/privacy')}
            className="transition hover:text-emerald-200"
          >
            {m.privacy_page_title()}
          </a>
          <a
            href={localizeHref('/terms')}
            className="transition hover:text-emerald-200"
          >
            {m.terms_page_title()}
          </a>
          <span>{m.contributions_footer()}</span>
        </div>
      </footer>
    </main>
  );
}

function CopyButton({ value }: { value: string }) {
  const [status, setStatus] = useState<'idle' | 'copied' | 'failed'>('idle');

  async function copyValue() {
    try {
      await navigator.clipboard.writeText(value);
      setStatus('copied');
    } catch {
      setStatus('failed');
    }
  }

  return (
    <button
      type="button"
      onClick={copyValue}
      className="inline-flex min-h-9 shrink-0 items-center gap-2 rounded-full border border-white/15 px-3 text-xs text-white/70 transition hover:border-emerald-300/50 hover:text-emerald-100"
    >
      {status === 'copied' ? <Check size={14} /> : <Copy size={14} />}
      {status === 'copied'
        ? m.contributions_pix_copied()
        : status === 'failed'
          ? m.contributions_pix_copy_failed()
          : m.contributions_pix_copy()}
    </button>
  );
}
