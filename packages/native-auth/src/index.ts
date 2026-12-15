import { App } from '@capacitor/app';
import { Browser } from '@capacitor/browser';
import { Capacitor } from '@capacitor/core';

const RETURN_PATH_KEY = 'baudeberries-native-auth-return-path';

export function installNativeAuth(options: {
  app: 'site' | 'store';
  apiUrl: string;
}): () => void {
  if (!Capacitor.isNativePlatform()) return () => undefined;

  const scheme =
    options.app === 'store' ? 'baudeberries-store' : 'baudeberries';
  const apiBase = new URL(options.apiUrl);
  apiBase.pathname = apiBase.pathname
    .replace(/\/?graphql\/?$/, '')
    .replace(/\/$/, '');

  const openAuthLinks = (event: MouseEvent) => {
    const target = event.target;
    if (!(target instanceof Element)) return;
    const anchor = target.closest('a[href]');
    if (!(anchor instanceof HTMLAnchorElement)) return;

    const url = new URL(anchor.href, window.location.href);
    if (!/(?:^|\/)auth\/(google|github)\/start$/.test(url.pathname)) return;

    event.preventDefault();
    window.localStorage.setItem(
      RETURN_PATH_KEY,
      `${window.location.pathname}${window.location.search}${window.location.hash}`,
    );
    void Browser.open({ url: url.toString() });
  };

  let lastCode = '';
  const handleAppUrl = async (value: string) => {
    let callback: URL;
    try {
      callback = new URL(value);
    } catch {
      return;
    }
    if (callback.protocol !== `${scheme}:` || callback.hostname !== 'auth')
      return;

    const code = callback.searchParams.get('code');
    if (!code || code === lastCode) return;
    lastCode = code;

    try {
      const exchangePath =
        `${apiBase.pathname}/auth/mobile/exchange` || '/auth/mobile/exchange';
      const response = await fetch(new URL(exchangePath, apiBase.origin), {
        method: 'POST',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code }),
      });
      if (!response.ok) throw new Error('Native auth exchange failed');

      await Browser.close().catch(() => undefined);
      const returnPath = window.localStorage.getItem(RETURN_PATH_KEY) ?? '/';
      window.localStorage.removeItem(RETURN_PATH_KEY);
      const destination = new URL(returnPath, window.location.origin);
      destination.searchParams.set('auth', 'success');
      window.location.replace(
        `${destination.pathname}${destination.search}${destination.hash}`,
      );
    } catch {
      const returnPath =
        window.localStorage.getItem(RETURN_PATH_KEY) ?? '/login';
      const destination = new URL(returnPath, window.location.origin);
      window.localStorage.removeItem(RETURN_PATH_KEY);
      destination.searchParams.set('auth', 'failed');
      window.location.replace(`${destination.pathname}${destination.search}`);
    }
  };

  document.addEventListener('click', openAuthLinks, true);
  let listener: { remove: () => Promise<void> } | undefined;
  void App.addListener('appUrlOpen', ({ url }) => void handleAppUrl(url)).then(
    (value) => {
      listener = value;
    },
  );
  void App.getLaunchUrl().then((result) => {
    if (result?.url) return handleAppUrl(result.url);
  });

  return () => {
    document.removeEventListener('click', openAuthLinks, true);
    void listener?.remove();
  };
}
