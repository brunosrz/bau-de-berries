import { useEffect } from 'react';
import { accountAppHref } from '../lib/account-app.js';
import { m } from '../paraglide/messages.js';

export function AccountRedirectPage({
  destination,
}: {
  destination: '/login' | '/register';
}) {
  useEffect(() => {
    window.location.replace(accountAppHref(destination, window.location.href));
  }, [destination]);

  return (
    <main className="grid min-h-screen place-items-center bg-[#09090b] px-5 text-white">
      <section className="max-w-lg rounded-2xl border border-white/10 bg-white/[.025] p-7">
        <h1 className="text-2xl font-semibold">{m.account_redirect_title()}</h1>
        <p className="mt-3 text-sm leading-6 text-white/65">
          {m.account_redirect_description()}
        </p>
        <a
          href={accountAppHref(destination)}
          className="mt-5 inline-flex rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950"
        >
          {m.account_redirect_open()}
        </a>
      </section>
    </main>
  );
}
