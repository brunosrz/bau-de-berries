import { createFileRoute, redirect } from '@tanstack/react-router';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { getStoreAppOrigin } from '../lib/app-origins.js';

export const Route = createFileRoute('/store')({
  beforeLoad: ({ location }) => {
    const localizedPath = localizeHref('/', { locale: getLocale() });
    throw redirect({
      href: `${getStoreAppOrigin()}${localizedPath}${location.searchStr}${location.hash}`,
    });
  },
});
