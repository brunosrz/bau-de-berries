import {
  createThemes,
  DEFAULT_PALETTE,
  DEFAULT_SUBDUED_PALETTE,
} from '@bsky.app/alf'

// Stone neutrals and muted slate blues keep the interface readable in both modes.
const brandPalette = {
  contrast_0: '#FFFFFF',
  contrast_25: '#FAFAF9',
  contrast_50: '#F5F5F4',
  contrast_100: '#E7E5E4',
  contrast_200: '#D6D3D1',
  contrast_300: '#B9B6B3',
  contrast_400: '#A09B98',
  contrast_500: '#78716C',
  contrast_600: '#65605D',
  contrast_700: '#57534E',
  contrast_800: '#44403C',
  contrast_900: '#292524',
  contrast_950: '#211F1E',
  contrast_975: '#171717',
  contrast_1000: '#0C0A09',
  primary_25: '#F5F8FC',
  primary_50: '#E8EFF7',
  primary_100: '#D4E2F0',
  primary_200: '#B6CEE5',
  primary_300: '#95B7D7',
  primary_400: '#739FC6',
  primary_500: '#507FA8',
  primary_600: '#426E96',
  primary_700: '#355A7D',
  primary_800: '#294760',
  primary_900: '#20364A',
  primary_950: '#192B3B',
  primary_975: '#12202D',
}

const DEFAULT_THEMES = createThemes({
  defaultPalette: {...DEFAULT_PALETTE, ...brandPalette},
  subduedPalette: {
    ...DEFAULT_SUBDUED_PALETTE,
    ...brandPalette,
    contrast_1000: '#181716',
    contrast_975: '#211F1E',
    contrast_950: '#2B2826',
    contrast_900: '#383430',
  },
})

export const themes = {
  lightPalette: DEFAULT_THEMES.light.palette,
  darkPalette: DEFAULT_THEMES.dark.palette,
  dimPalette: DEFAULT_THEMES.dim.palette,
  light: DEFAULT_THEMES.light,
  dark: DEFAULT_THEMES.dark,
  dim: DEFAULT_THEMES.dim,
}

export const lightPalette = DEFAULT_THEMES.light.palette
export const darkPalette = DEFAULT_THEMES.dark.palette
export const dimPalette = DEFAULT_THEMES.dim.palette
export const light = DEFAULT_THEMES.light
export const dark = DEFAULT_THEMES.dark
export const dim = DEFAULT_THEMES.dim
