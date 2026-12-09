import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useState } from 'react';
import {
  createRootRoute,
  HeadContent,
  Outlet,
  Scripts,
} from '@tanstack/react-router';
import { getLocale } from '../paraglide/runtime.js';
import { m } from '../paraglide/messages.js';
import { PrivacyConsent } from '../components/PrivacyConsent.js';
import '../styles.css';

export const Route = createRootRoute({
  head: () => {
    const locale = getLocale();
    return {
      meta: [
        { charSet: 'utf-8' },
        { name: 'viewport', content: 'width=device-width, initial-scale=1' },
        { name: 'author', content: m.site_name() },
        { name: 'theme-color', content: '#09090b' },
        { name: 'referrer', content: 'strict-origin-when-cross-origin' },
      ],
      links: [
        {
          rel: 'icon',
          type: 'image/png',
          href: 'https://www.baudeberries.com/brand/favicon-options/favicon-option-3-128.png',
        },
        {
          rel: 'canonical',
          href: `https://social.baudeberries.com${locale === 'en' ? '/en' : ''}/`,
        },
      ],
    };
  },
  component: () => <RootDocument />,
});

function RootDocument() {
  const locale = getLocale();
  const [queryClient] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          queries: { staleTime: 30_000, refetchOnWindowFocus: false },
          mutations: { retry: false },
        },
      }),
  );

  return (
    <html lang={locale === 'pt' ? 'pt-BR' : locale}>
      <head>
        <HeadContent />
      </head>
      <body>
        <QueryClientProvider client={queryClient}>
          <Outlet />
          <PrivacyConsent />
        </QueryClientProvider>
        <Scripts />
      </body>
    </html>
  );
}
