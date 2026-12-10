import { createFileRoute } from '@tanstack/react-router';
import { AccountRedirectPage } from '../components/AccountRedirectPage.js';
import { m } from '../paraglide/messages.js';

export const Route = createFileRoute('/login')({
  head: () => ({
    meta: [
      { title: m.account_login_title() },
      { name: 'robots', content: 'noindex, nofollow' },
    ],
  }),
  component: () => <AccountRedirectPage destination="/login" />,
});
