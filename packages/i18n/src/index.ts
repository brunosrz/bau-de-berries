export const supportedLocales = ['en', 'pt'] as const;

export type SupportedLocale = (typeof supportedLocales)[number];
