import { createFileRoute, redirect } from '@tanstack/react-router';
import { getPublicAppUrl } from '../lib/app-origins.js';

export const Route = createFileRoute('/store')({
  beforeLoad: ({ location }) => {
    throw redirect({
      href: getPublicAppUrl(
        'store',
        location.pathname,
        location.searchStr,
        location.hash,
      ),
    });
  },
});
