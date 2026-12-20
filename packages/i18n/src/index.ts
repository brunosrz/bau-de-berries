export const supportedLocales = ['pt', 'en', 'es'] as const;

export type SupportedLocale = (typeof supportedLocales)[number];

/** Resolve variantes regionais para o catálogo de mensagens compartilhadas. */
export function resolveMessageLocale(
  locale: string | null | undefined,
): SupportedLocale {
  const language = locale
    ?.trim()
    .replaceAll('_', '-')
    .split('-')[0]
    ?.toLowerCase();
  return supportedLocales.find((supported) => supported === language) ?? 'en';
}
