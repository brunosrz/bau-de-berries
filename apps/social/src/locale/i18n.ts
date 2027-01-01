// Don't remove -force from these because detection is VERY slow on low-end Android.
// https://github.com/formatjs/formatjs/issues/4463#issuecomment-2176070577
import '@formatjs/intl-locale/polyfill-force.js'
import '@formatjs/intl-pluralrules/polyfill-force.js'
import '@formatjs/intl-numberformat/polyfill-force.js'
import '@formatjs/intl-displaynames/polyfill-force.js'
import '@formatjs/intl-pluralrules/locale-data/en.js'
import '@formatjs/intl-numberformat/locale-data/en.js'
import '@formatjs/intl-displaynames/locale-data/en.js'

import {useEffect, useState} from 'react'
import {i18n, type Messages} from '@lingui/core'
import {brandMessages} from '#/locale/brand-messages'
import {enUS as defaultLocale} from 'date-fns/locale/en-US'

import {sanitizeAppLanguageSetting} from '#/locale/helpers'
import {AppLanguage} from '#/locale/languages'
import {messages as messages_ar} from '@baudeberries/i18n/lingui/ar'
import {messages as messages_az} from '@baudeberries/i18n/lingui/az'
import {messages as messages_bn} from '@baudeberries/i18n/lingui/bn'
import {messages as messages_br} from '@baudeberries/i18n/lingui/br'
import {messages as messages_en_CA} from '@baudeberries/i18n/lingui/en-CA'
import {messages as messages_fr_CA} from '@baudeberries/i18n/lingui/fr-CA'
import {messages as messages_haw} from '@baudeberries/i18n/lingui/haw'
import {messages as messages_kab} from '@baudeberries/i18n/lingui/kab'
import {messages as messages_kw} from '@baudeberries/i18n/lingui/kw'
import {messages as messages_lt} from '@baudeberries/i18n/lingui/lt'
import {messages as messages_lv} from '@baudeberries/i18n/lingui/lv'
import {messages as messagesAn} from '@baudeberries/i18n/lingui/an'
import {messages as messagesAst} from '@baudeberries/i18n/lingui/ast'
import {messages as messagesCa} from '@baudeberries/i18n/lingui/ca'
import {messages as messagesCs} from '@baudeberries/i18n/lingui/cs'
import {messages as messagesCy} from '@baudeberries/i18n/lingui/cy'
import {messages as messagesDa} from '@baudeberries/i18n/lingui/da'
import {messages as messagesDe} from '@baudeberries/i18n/lingui/de'
import {messages as messagesEl} from '@baudeberries/i18n/lingui/el'
import {messages as messagesEn} from '@baudeberries/i18n/lingui/en'
import {messages as messagesEn_GB} from '@baudeberries/i18n/lingui/en-GB'
import {messages as messagesEo} from '@baudeberries/i18n/lingui/eo'
import {messages as messagesEs} from '@baudeberries/i18n/lingui/es'
import {messages as messagesEu} from '@baudeberries/i18n/lingui/eu'
import {messages as messagesFi} from '@baudeberries/i18n/lingui/fi'
import {messages as messagesFr} from '@baudeberries/i18n/lingui/fr'
import {messages as messagesFy} from '@baudeberries/i18n/lingui/fy'
import {messages as messagesGa} from '@baudeberries/i18n/lingui/ga'
import {messages as messagesGd} from '@baudeberries/i18n/lingui/gd'
import {messages as messagesGl} from '@baudeberries/i18n/lingui/gl'
import {messages as messagesHi} from '@baudeberries/i18n/lingui/hi'
import {messages as messagesHu} from '@baudeberries/i18n/lingui/hu'
import {messages as messagesIa} from '@baudeberries/i18n/lingui/ia'
import {messages as messagesId} from '@baudeberries/i18n/lingui/id'
import {messages as messagesIt} from '@baudeberries/i18n/lingui/it'
import {messages as messagesJa} from '@baudeberries/i18n/lingui/ja'
import {messages as messagesKm} from '@baudeberries/i18n/lingui/km'
import {messages as messagesKo} from '@baudeberries/i18n/lingui/ko'
import {messages as messagesNe} from '@baudeberries/i18n/lingui/ne'
import {messages as messagesNl} from '@baudeberries/i18n/lingui/nl'
import {messages as messagesPl} from '@baudeberries/i18n/lingui/pl'
import {messages as messagesPt_BR} from '@baudeberries/i18n/lingui/pt-BR'
import {messages as messagesPt_PT} from '@baudeberries/i18n/lingui/pt-PT'
import {messages as messagesRo} from '@baudeberries/i18n/lingui/ro'
import {messages as messagesRu} from '@baudeberries/i18n/lingui/ru'
import {messages as messagesSv} from '@baudeberries/i18n/lingui/sv'
import {messages as messagesTh} from '@baudeberries/i18n/lingui/th'
import {messages as messagesTr} from '@baudeberries/i18n/lingui/tr'
import {messages as messagesUk} from '@baudeberries/i18n/lingui/uk'
import {messages as messagesVi} from '@baudeberries/i18n/lingui/vi'
import {messages as messagesZh_CN} from '@baudeberries/i18n/lingui/zh-CN'
import {messages as messagesZh_HK} from '@baudeberries/i18n/lingui/zh-HK'
import {messages as messagesZh_TW} from '@baudeberries/i18n/lingui/zh-TW'
import {useLanguagePrefs} from '#/state/preferences'

const brandedCatalogs = new WeakMap<Messages, Messages>()

// Keep Lingui message IDs stable while adapting translated text to the Social brand.
function activateSocialCatalog({locale, messages}: {locale: AppLanguage; messages: Messages}) {
  let catalog = brandedCatalogs.get(messages)
  if (!catalog) {
    catalog = brandMessages({...messagesEn, ...messages})
    brandedCatalogs.set(messages, catalog)
  }
  i18n.loadAndActivate({locale, messages: catalog})
}

/**
 * We do a dynamic import of just the catalog that we need
 */
export async function dynamicActivate(locale: AppLanguage) {
  switch (locale) {
    case AppLanguage.an: {
      activateSocialCatalog({locale, messages: messagesAn})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/es').then(m => m.es),
        import('@formatjs/intl-pluralrules/locale-data/an.js'),
        import('@formatjs/intl-numberformat/locale-data/an.js'),
        // Aragonese locale data is missing
        // see: https://github.com/bluesky-social/social-app/pull/11327
        import('@formatjs/intl-displaynames/locale-data/es.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ast: {
      activateSocialCatalog({locale, messages: messagesAst})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/es').then(m => m.es),
        import('@formatjs/intl-pluralrules/locale-data/ast.js'),
        import('@formatjs/intl-numberformat/locale-data/ast.js'),
        import('@formatjs/intl-displaynames/locale-data/ast.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ca: {
      activateSocialCatalog({locale, messages: messagesCa})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/ca').then(m => m.ca),
        import('@formatjs/intl-pluralrules/locale-data/ca.js'),
        import('@formatjs/intl-numberformat/locale-data/ca.js'),
        import('@formatjs/intl-displaynames/locale-data/ca.js'),
      ])
      return dateLocale
    }
    case AppLanguage.cs: {
      activateSocialCatalog({locale, messages: messagesCs})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/cs').then(m => m.cs),
        import('@formatjs/intl-pluralrules/locale-data/cs.js'),
        import('@formatjs/intl-numberformat/locale-data/cs.js'),
        import('@formatjs/intl-displaynames/locale-data/cs.js'),
      ])
      return dateLocale
    }
    case AppLanguage.cy: {
      activateSocialCatalog({locale, messages: messagesCy})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/cy').then(m => m.cy),
        import('@formatjs/intl-pluralrules/locale-data/cy.js'),
        import('@formatjs/intl-numberformat/locale-data/cy.js'),
        import('@formatjs/intl-displaynames/locale-data/cy.js'),
      ])
      return dateLocale
    }
    case AppLanguage.da: {
      activateSocialCatalog({locale, messages: messagesDa})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/da').then(m => m.da),
        import('@formatjs/intl-pluralrules/locale-data/da.js'),
        import('@formatjs/intl-numberformat/locale-data/da.js'),
        import('@formatjs/intl-displaynames/locale-data/da.js'),
      ])
      return dateLocale
    }
    case AppLanguage.de: {
      activateSocialCatalog({locale, messages: messagesDe})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/de').then(m => m.de),
        import('@formatjs/intl-pluralrules/locale-data/de.js'),
        import('@formatjs/intl-numberformat/locale-data/de.js'),
        import('@formatjs/intl-displaynames/locale-data/de.js'),
      ])
      return dateLocale
    }
    case AppLanguage.el: {
      activateSocialCatalog({locale, messages: messagesEl})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/el').then(m => m.el),
        import('@formatjs/intl-pluralrules/locale-data/el.js'),
        import('@formatjs/intl-numberformat/locale-data/el.js'),
        import('@formatjs/intl-displaynames/locale-data/el.js'),
      ])
      return dateLocale
    }
    case AppLanguage.en_GB: {
      activateSocialCatalog({locale, messages: messagesEn_GB})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/en-GB').then(m => m.enGB),
        import('@formatjs/intl-pluralrules/locale-data/en.js'),
        import('@formatjs/intl-numberformat/locale-data/en-GB.js'),
        import('@formatjs/intl-displaynames/locale-data/en-GB.js'),
      ])
      return dateLocale
    }
    case AppLanguage.eo: {
      activateSocialCatalog({locale, messages: messagesEo})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/eo').then(m => m.eo),
        import('@formatjs/intl-pluralrules/locale-data/eo.js'),
        import('@formatjs/intl-numberformat/locale-data/eo.js'),
        import('@formatjs/intl-displaynames/locale-data/eo.js'),
      ])
      return dateLocale
    }
    case AppLanguage.es: {
      activateSocialCatalog({locale, messages: messagesEs})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/es').then(m => m.es),
        import('@formatjs/intl-pluralrules/locale-data/es.js'),
        import('@formatjs/intl-numberformat/locale-data/es.js'),
        import('@formatjs/intl-displaynames/locale-data/es.js'),
      ])
      return dateLocale
    }
    case AppLanguage.eu: {
      activateSocialCatalog({locale, messages: messagesEu})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/eu').then(m => m.eu),
        import('@formatjs/intl-pluralrules/locale-data/eu.js'),
        import('@formatjs/intl-numberformat/locale-data/eu.js'),
        import('@formatjs/intl-displaynames/locale-data/eu.js'),
      ])
      return dateLocale
    }
    case AppLanguage.fi: {
      activateSocialCatalog({locale, messages: messagesFi})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/fi').then(m => m.fi),
        import('@formatjs/intl-pluralrules/locale-data/fi.js'),
        import('@formatjs/intl-numberformat/locale-data/fi.js'),
        import('@formatjs/intl-displaynames/locale-data/fi.js'),
      ])
      return dateLocale
    }
    case AppLanguage.fr: {
      activateSocialCatalog({locale, messages: messagesFr})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/fr').then(m => m.fr),
        import('@formatjs/intl-pluralrules/locale-data/fr.js'),
        import('@formatjs/intl-numberformat/locale-data/fr.js'),
        import('@formatjs/intl-displaynames/locale-data/fr.js'),
      ])
      return dateLocale
    }
    case AppLanguage.fy: {
      activateSocialCatalog({locale, messages: messagesFy})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/fy').then(m => m.fy),
        import('@formatjs/intl-pluralrules/locale-data/fy.js'),
        import('@formatjs/intl-numberformat/locale-data/fy.js'),
        import('@formatjs/intl-displaynames/locale-data/fy.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ga: {
      activateSocialCatalog({locale, messages: messagesGa})
      await Promise.all([
        import('@formatjs/intl-pluralrules/locale-data/ga.js'),
        import('@formatjs/intl-numberformat/locale-data/ga.js'),
        import('@formatjs/intl-displaynames/locale-data/ga.js'),
      ])
      return undefined
    }
    case AppLanguage.gd: {
      activateSocialCatalog({locale, messages: messagesGd})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/gd').then(m => m.gd),
        import('@formatjs/intl-pluralrules/locale-data/gd.js'),
        import('@formatjs/intl-numberformat/locale-data/gd.js'),
        import('@formatjs/intl-displaynames/locale-data/gd.js'),
      ])
      return dateLocale
    }
    case AppLanguage.gl: {
      activateSocialCatalog({locale, messages: messagesGl})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/gl').then(m => m.gl),
        import('@formatjs/intl-pluralrules/locale-data/gl.js'),
        import('@formatjs/intl-numberformat/locale-data/gl.js'),
        import('@formatjs/intl-displaynames/locale-data/gl.js'),
      ])
      return dateLocale
    }
    case AppLanguage.hi: {
      activateSocialCatalog({locale, messages: messagesHi})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/hi').then(m => m.hi),
        import('@formatjs/intl-pluralrules/locale-data/hi.js'),
        import('@formatjs/intl-numberformat/locale-data/hi.js'),
        import('@formatjs/intl-displaynames/locale-data/hi.js'),
      ])
      return dateLocale
    }
    case AppLanguage.hu: {
      activateSocialCatalog({locale, messages: messagesHu})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/hu').then(m => m.hu),
        import('@formatjs/intl-pluralrules/locale-data/hu.js'),
        import('@formatjs/intl-numberformat/locale-data/hu.js'),
        import('@formatjs/intl-displaynames/locale-data/hu.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ia: {
      activateSocialCatalog({locale, messages: messagesIa})
      await Promise.all([
        import('@formatjs/intl-pluralrules/locale-data/ia.js'),
        import('@formatjs/intl-numberformat/locale-data/ia.js'),
        import('@formatjs/intl-displaynames/locale-data/ia.js'),
      ])
      return undefined
    }
    case AppLanguage.id: {
      activateSocialCatalog({locale, messages: messagesId})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/id').then(m => m.id),
        import('@formatjs/intl-pluralrules/locale-data/id.js'),
        import('@formatjs/intl-numberformat/locale-data/id.js'),
        import('@formatjs/intl-displaynames/locale-data/id.js'),
      ])
      return dateLocale
    }
    case AppLanguage.it: {
      activateSocialCatalog({locale, messages: messagesIt})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/it').then(m => m.it),
        import('@formatjs/intl-pluralrules/locale-data/it.js'),
        import('@formatjs/intl-numberformat/locale-data/it.js'),
        import('@formatjs/intl-displaynames/locale-data/it.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ja: {
      activateSocialCatalog({locale, messages: messagesJa})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/ja').then(m => m.ja),
        import('@formatjs/intl-pluralrules/locale-data/ja.js'),
        import('@formatjs/intl-numberformat/locale-data/ja.js'),
        import('@formatjs/intl-displaynames/locale-data/ja.js'),
      ])
      return dateLocale
    }
    case AppLanguage.km: {
      activateSocialCatalog({locale, messages: messagesKm})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/km').then(m => m.km),
        import('@formatjs/intl-pluralrules/locale-data/km.js'),
        import('@formatjs/intl-numberformat/locale-data/km.js'),
        import('@formatjs/intl-displaynames/locale-data/km.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ko: {
      activateSocialCatalog({locale, messages: messagesKo})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/ko').then(m => m.ko),
        import('@formatjs/intl-pluralrules/locale-data/ko.js'),
        import('@formatjs/intl-numberformat/locale-data/ko.js'),
        import('@formatjs/intl-displaynames/locale-data/ko.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ne: {
      activateSocialCatalog({locale, messages: messagesNe})
      await Promise.all([
        import('@formatjs/intl-pluralrules/locale-data/ne.js'),
        import('@formatjs/intl-numberformat/locale-data/ne.js'),
        import('@formatjs/intl-displaynames/locale-data/ne.js'),
      ])
      return undefined
    }
    case AppLanguage.nl: {
      activateSocialCatalog({locale, messages: messagesNl})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/nl').then(m => m.nl),
        import('@formatjs/intl-pluralrules/locale-data/nl.js'),
        import('@formatjs/intl-numberformat/locale-data/nl.js'),
        import('@formatjs/intl-displaynames/locale-data/nl.js'),
      ])
      return dateLocale
    }
    case AppLanguage.pl: {
      activateSocialCatalog({locale, messages: messagesPl})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/pl').then(m => m.pl),
        import('@formatjs/intl-pluralrules/locale-data/pl.js'),
        import('@formatjs/intl-numberformat/locale-data/pl.js'),
        import('@formatjs/intl-displaynames/locale-data/pl.js'),
      ])
      return dateLocale
    }
    case AppLanguage.pt_BR: {
      activateSocialCatalog({locale, messages: messagesPt_BR})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/pt-BR').then(m => m.ptBR),
        import('@formatjs/intl-pluralrules/locale-data/pt.js'),
        import('@formatjs/intl-numberformat/locale-data/pt.js'),
        import('@formatjs/intl-displaynames/locale-data/pt.js'),
      ])
      return dateLocale
    }
    case AppLanguage.pt_PT: {
      activateSocialCatalog({locale, messages: messagesPt_PT})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/pt').then(m => m.pt),
        import('@formatjs/intl-pluralrules/locale-data/pt-PT.js'),
        import('@formatjs/intl-numberformat/locale-data/pt-PT.js'),
        import('@formatjs/intl-displaynames/locale-data/pt-PT.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ro: {
      activateSocialCatalog({locale, messages: messagesRo})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/ro').then(m => m.ro),
        import('@formatjs/intl-pluralrules/locale-data/ro.js'),
        import('@formatjs/intl-numberformat/locale-data/ro.js'),
        import('@formatjs/intl-displaynames/locale-data/ro.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ru: {
      activateSocialCatalog({locale, messages: messagesRu})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/ru').then(m => m.ru),
        import('@formatjs/intl-pluralrules/locale-data/ru.js'),
        import('@formatjs/intl-numberformat/locale-data/ru.js'),
        import('@formatjs/intl-displaynames/locale-data/ru.js'),
      ])
      return dateLocale
    }
    case AppLanguage.sv: {
      activateSocialCatalog({locale, messages: messagesSv})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/sv').then(m => m.sv),
        import('@formatjs/intl-pluralrules/locale-data/sv.js'),
        import('@formatjs/intl-numberformat/locale-data/sv.js'),
        import('@formatjs/intl-displaynames/locale-data/sv.js'),
      ])
      return dateLocale
    }
    case AppLanguage.th: {
      activateSocialCatalog({locale, messages: messagesTh})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/th').then(m => m.th),
        import('@formatjs/intl-pluralrules/locale-data/th.js'),
        import('@formatjs/intl-numberformat/locale-data/th.js'),
        import('@formatjs/intl-displaynames/locale-data/th.js'),
      ])
      return dateLocale
    }
    case AppLanguage.tr: {
      activateSocialCatalog({locale, messages: messagesTr})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/tr').then(m => m.tr),
        import('@formatjs/intl-pluralrules/locale-data/tr.js'),
        import('@formatjs/intl-numberformat/locale-data/tr.js'),
        import('@formatjs/intl-displaynames/locale-data/tr.js'),
      ])
      return dateLocale
    }
    case AppLanguage.uk: {
      activateSocialCatalog({locale, messages: messagesUk})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/uk').then(m => m.uk),
        import('@formatjs/intl-pluralrules/locale-data/uk.js'),
        import('@formatjs/intl-numberformat/locale-data/uk.js'),
        import('@formatjs/intl-displaynames/locale-data/uk.js'),
      ])
      return dateLocale
    }
    case AppLanguage.vi: {
      activateSocialCatalog({locale, messages: messagesVi})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/vi').then(m => m.vi),
        import('@formatjs/intl-pluralrules/locale-data/vi.js'),
        import('@formatjs/intl-numberformat/locale-data/vi.js'),
        import('@formatjs/intl-displaynames/locale-data/vi.js'),
      ])
      return dateLocale
    }
    case AppLanguage.zh_CN: {
      activateSocialCatalog({locale, messages: messagesZh_CN})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/zh-CN').then(m => m.zhCN),
        import('@formatjs/intl-pluralrules/locale-data/zh.js'),
        import('@formatjs/intl-numberformat/locale-data/zh.js'),
        import('@formatjs/intl-displaynames/locale-data/zh.js'),
      ])
      return dateLocale
    }
    case AppLanguage.zh_HK: {
      activateSocialCatalog({locale, messages: messagesZh_HK})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/zh-HK').then(m => m.zhHK),
        import('@formatjs/intl-pluralrules/locale-data/zh.js'),
        import('@formatjs/intl-numberformat/locale-data/yue-Hant.js'),
        import('@formatjs/intl-displaynames/locale-data/yue-Hant.js'),
      ])
      return dateLocale
    }
    case AppLanguage.zh_TW: {
      activateSocialCatalog({locale, messages: messagesZh_TW})
      const [dateLocale] = await Promise.all([
        import('date-fns/locale/zh-TW').then(m => m.zhTW),
        import('@formatjs/intl-pluralrules/locale-data/zh.js'),
        import('@formatjs/intl-numberformat/locale-data/zh-Hant.js'),
        import('@formatjs/intl-displaynames/locale-data/zh-Hant.js'),
      ])
      return dateLocale
    }
    case AppLanguage.ar: {
      activateSocialCatalog({locale, messages: messages_ar})
      return defaultLocale
    }
    case AppLanguage.az: {
      activateSocialCatalog({locale, messages: messages_az})
      return defaultLocale
    }
    case AppLanguage.bn: {
      activateSocialCatalog({locale, messages: messages_bn})
      return defaultLocale
    }
    case AppLanguage.br: {
      activateSocialCatalog({locale, messages: messages_br})
      return defaultLocale
    }
    case AppLanguage.en_CA: {
      activateSocialCatalog({locale, messages: messages_en_CA})
      return defaultLocale
    }
    case AppLanguage.fr_CA: {
      activateSocialCatalog({locale, messages: messages_fr_CA})
      return defaultLocale
    }
    case AppLanguage.haw: {
      activateSocialCatalog({locale, messages: messages_haw})
      return defaultLocale
    }
    case AppLanguage.kab: {
      activateSocialCatalog({locale, messages: messages_kab})
      return defaultLocale
    }
    case AppLanguage.kw: {
      activateSocialCatalog({locale, messages: messages_kw})
      return defaultLocale
    }
    case AppLanguage.lt: {
      activateSocialCatalog({locale, messages: messages_lt})
      return defaultLocale
    }
    case AppLanguage.lv: {
      activateSocialCatalog({locale, messages: messages_lv})
      return defaultLocale
    }
    default: {
      activateSocialCatalog({locale, messages: messagesEn})
      return defaultLocale
    }
  }
}

export function useLocaleLanguage() {
  const {appLanguage} = useLanguagePrefs()
  const [dateLocale, setDateLocale] = useState(defaultLocale)

  useEffect(() => {
    void dynamicActivate(sanitizeAppLanguageSetting(appLanguage)).then(
      locale => {
        setDateLocale(locale ?? defaultLocale)
      },
    )
  }, [appLanguage])

  return dateLocale
}
