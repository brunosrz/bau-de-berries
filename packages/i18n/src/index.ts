export const supportedLocales = ['pt', 'en', 'es'] as const;

export type SupportedLocale = (typeof supportedLocales)[number];
