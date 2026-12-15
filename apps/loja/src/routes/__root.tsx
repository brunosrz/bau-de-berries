import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createRootRoute, HeadContent, Outlet, Scripts } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { getLocale } from "../paraglide/runtime.js";
import { m } from "../paraglide/messages.js";
import App from "../App";
import { installNativeAuth } from "@baudeberries/native-auth";
import NotFoundPage from "../pages/NotFoundPage";
import "../styles/index.css";

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1" },
      { title: `${m.site_name()} — Loja` },
      { name: "author", content: m.site_name() },
      { name: "description", content: m.store_description() },
      { name: "application-name", content: `${m.site_name()} — Loja` },
      { property: "og:site_name", content: m.site_name() },
      { property: "og:type", content: "website" },
      { property: "og:description", content: m.store_description() },
      { name: "twitter:card", content: "summary_large_image" },
      { name: "theme-color", content: "#09090b" },
      { name: "referrer", content: "strict-origin-when-cross-origin" },
    ],
    links: [
      { rel: "icon", type: "image/x-icon", href: "/favicon.ico" },
      { rel: "manifest", href: `/site-${getLocale()}.webmanifest` },
      { rel: "apple-touch-icon", sizes: "180x180", href: "/apple-touch-icon.png" },
      { rel: "icon", type: "image/png", sizes: "16x16", href: "/favicon-16x16.png" },
      { rel: "icon", type: "image/png", sizes: "32x32", href: "/favicon-32x32.png" },
      { rel: "icon", type: "image/png", sizes: "48x48", href: "/favicon-48x48.png" },
      { rel: "icon", type: "image/png", sizes: "192x192", href: "/favicon-192x192.png" },
      { rel: "icon", type: "image/png", sizes: "512x512", href: "/favicon-512x512.png" },
    ],
  }),
  component: RootDocument,
  notFoundComponent: NotFoundPage,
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
      })
  );

  return (
    <html lang={locale === "pt" ? "pt-BR" : locale}>
      <head>
        <HeadContent />
      </head>
      <body>
        <QueryClientProvider client={queryClient}>
          <App>
            <NativeAuthBootstrap />
            <Outlet />
          </App>
        </QueryClientProvider>
        <Scripts />
      </body>
    </html>
  );
}

function NativeAuthBootstrap() {
  const capacitorApp = import.meta.env.VITE_CAPACITOR_APP === "store";

  useEffect(() => {
    if (!capacitorApp || typeof window === "undefined") return undefined;
    return installNativeAuth({
      app: "store",
      apiUrl: import.meta.env.VITE_API_URL ?? "http://localhost:8787/graphql",
    });
  }, [capacitorApp]);

  return null;
}
