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
    const verificationToken = import.meta.env.VITE_GOOGLE_SITE_VERIFICATION;

    return {
      meta: [
        { charSet: 'utf-8' },
        { name: 'viewport', content: 'width=device-width, initial-scale=1' },
        { name: 'author', content: m.site_name() },
        { name: 'robots', content: 'index, follow, max-image-preview:large' },
        { name: 'theme-color', content: '#09090b' },
        { name: 'referrer', content: 'strict-origin-when-cross-origin' },
        ...(verificationToken
          ? [
              {
                name: 'google-site-verification',
                content: verificationToken,
              },
            ]
          : []),
      ],
      links: [
        { rel: 'icon', type: 'image/x-icon', href: '/favicon.ico' },
        {
          rel: 'icon',
          type: 'image/png',
          sizes: '128x128',
          href: '/brand/favicon-options/favicon-option-3-128.png',
        },
        {
          rel: 'icon',
          type: 'image/png',
          sizes: '16x16',
          href: '/favicon-16x16.png',
        },
        {
          rel: 'icon',
          type: 'image/png',
          sizes: '32x32',
          href: '/favicon-32x32.png',
        },
        {
          rel: 'icon',
          type: 'image/png',
          sizes: '48x48',
          href: '/favicon-48x48.png',
        },
        {
          rel: 'apple-touch-icon',
          sizes: '180x180',
          href: '/apple-touch-icon.png',
        },
        { rel: 'manifest', href: `/site-${locale}.webmanifest` },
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
