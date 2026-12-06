import { useColorMode } from '@vueuse/core'

export type ThemeMode = 'system' | 'light' | 'dark'

export interface ColorOption {
  id: string
  label: string
  swatch: string
}

export interface ThemePreferences {
  mode: ThemeMode
  primary: string
  neutral: string
}

export const THEME_MODES: Array<{
  id: ThemeMode
  label: string
  icon: string
  description: string
}> = [
  { id: 'system', label: 'System', icon: 'i-heroicons-computer-desktop', description: 'Follow OS setting' },
  { id: 'light', label: 'Light', icon: 'i-heroicons-sun', description: 'Bright surfaces' },
  { id: 'dark', label: 'Dark', icon: 'i-heroicons-moon', description: 'Low-light surfaces' }
]

export const PRIMARY_COLORS: ColorOption[] = [
  { id: 'red', label: 'Red', swatch: '#ef4444' },
  { id: 'orange', label: 'Orange', swatch: '#f97316' },
  { id: 'amber', label: 'Amber', swatch: '#f59e0b' },
  { id: 'yellow', label: 'Yellow', swatch: '#eab308' },
  { id: 'lime', label: 'Lime', swatch: '#84cc16' },
  { id: 'green', label: 'Green', swatch: '#22c55e' },
  { id: 'emerald', label: 'Emerald', swatch: '#10b981' },
  { id: 'teal', label: 'Teal', swatch: '#14b8a6' },
  { id: 'cyan', label: 'Cyan', swatch: '#06b6d4' },
  { id: 'sky', label: 'Sky', swatch: '#0ea5e9' },
  { id: 'blue', label: 'Blue', swatch: '#3b82f6' },
  { id: 'indigo', label: 'Indigo', swatch: '#6366f1' },
  { id: 'violet', label: 'Violet', swatch: '#8b5cf6' },
  { id: 'purple', label: 'Purple', swatch: '#a855f7' },
  { id: 'fuchsia', label: 'Fuchsia', swatch: '#d946ef' },
  { id: 'pink', label: 'Pink', swatch: '#ec4899' },
  { id: 'rose', label: 'Rose', swatch: '#f43f5e' }
]

export const NEUTRAL_COLORS: ColorOption[] = [
  { id: 'slate', label: 'Slate', swatch: '#64748b' },
  { id: 'gray', label: 'Gray', swatch: '#6b7280' },
  { id: 'zinc', label: 'Zinc', swatch: '#71717a' },
  { id: 'neutral', label: 'Neutral', swatch: '#737373' },
  { id: 'stone', label: 'Stone', swatch: '#78716c' }
]

export const DEFAULT_THEME: ThemePreferences = {
  mode: 'system',
  primary: 'indigo',
  neutral: 'stone'
}

const STORAGE_KEY = 'vnsync-theme'
const VALID_MODES = new Set<string>(['system', 'light', 'dark'])
const VALID_PRIMARY = new Set(PRIMARY_COLORS.map(c => c.id))
const VALID_NEUTRAL = new Set(NEUTRAL_COLORS.map(c => c.id))

export function normalizeTheme(partial?: Partial<ThemePreferences>): ThemePreferences {
  const mode = partial?.mode && VALID_MODES.has(partial.mode)
    ? (partial.mode as ThemeMode)
    : DEFAULT_THEME.mode
  const primary = partial?.primary && VALID_PRIMARY.has(partial.primary)
    ? partial.primary
    : DEFAULT_THEME.primary
  const neutral = partial?.neutral && VALID_NEUTRAL.has(partial.neutral)
    ? partial.neutral
    : DEFAULT_THEME.neutral
  return { mode, primary, neutral }
}

export function storeValueToThemeMode(value: string): ThemeMode {
  if (value === 'light' || value === 'dark') return value
  return 'system'
}

export function readCachedTheme(): ThemePreferences {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (raw) return normalizeTheme(JSON.parse(raw))
  } catch {
    // ignore malformed storage
  }
  return { ...DEFAULT_THEME }
}

export function applyTheme(partial?: Partial<ThemePreferences>): ThemePreferences {
  const next = normalizeTheme({ ...readCachedTheme(), ...partial })
  const { store } = useColorMode()
  store.value = next.mode === 'system' ? 'auto' : next.mode

  const appConfig = useAppConfig()
  appConfig.ui.colors.primary = next.primary
  appConfig.ui.colors.neutral = next.neutral

  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
  } catch {
    // ignore storage quota errors
  }
  return next
}

export function initThemeFromCache(): ThemePreferences {
  return applyTheme(readCachedTheme())
}
