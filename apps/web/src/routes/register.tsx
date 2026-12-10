import { createFileRoute } from '@tanstack/react-router';
import { AccountAuthPage } from '../components/AccountAuthPage.js';
import { m } from '../paraglide/messages.js';

export const Route = createFileRoute('/register')({
  head: () => ({
    meta: [
      { title: m.account_register_title() },
      { name: 'robots', content: 'noindex, nofollow' },
    ],
  }),
  component: () => <AccountAuthPage mode="register" />,
});
