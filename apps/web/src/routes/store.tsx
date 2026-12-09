import { createFileRoute, redirect } from '@tanstack/react-router';
import { getLocale, localizeHref } from '../paraglide/runtime.js';

export const Route = createFileRoute('/store')({
  beforeLoad: ({ location }) => {
    const localizedPath = localizeHref('/', { locale: getLocale() });
    throw redirect({
      href: `https://loja.baudeberries.com${localizedPath}${location.search}`,
    });
  },
});
