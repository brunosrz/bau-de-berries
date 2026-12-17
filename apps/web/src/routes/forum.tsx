import { createFileRoute, redirect } from '@tanstack/react-router';
import { getPublicAppUrl } from '../lib/app-origins.js';

export const Route = createFileRoute('/forum')({
  beforeLoad: ({ location }) => {
    throw redirect({
      href: getPublicAppUrl(
        'social',
        location.pathname,
        location.searchStr,
        location.hash,
      ),
    });
  },
});
