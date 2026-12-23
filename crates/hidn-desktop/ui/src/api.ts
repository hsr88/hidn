import { invoke } from '@tauri-apps/api/core'
export type Password = { first: string; second: string }
export type View = {
  ready: boolean
  count: number
  locked: boolean
  close: boolean
  sites: string[] | null
  startup: boolean | null
  ticket: string | null
  closed: number | null
  partial: boolean
  warning: string | null
}
export type Scope = 'websites' | 'settings'
type Action =
  | { type: 'status' | 'lock' }
  | { type: 'initialize'; password: Password; sites: string[]; startup: boolean }
  | { type: 'unlock'; password: string }
  | { type: 'open'; scope: Scope; password: string }
  | { type: 'replace'; ticket: string; sites: string[] }
  | {
      type: 'preferences'
      ticket: string
      close: boolean
      startup: boolean | null
      password?: Password
    }
export const perform = (action: Action) => invoke<View>('perform', { action })
export const forget = () => invoke<void>('forget')
export const presets = () => invoke<Record<string, string[]>>('presets')
export const normalize = (value: string) => invoke<string>('normalize', { value })
export function validate({ first, second }: Password) {
  if (Array.from(first).length < 10 || !first.trim()) return 'Use at least 10 characters.'
  if (new TextEncoder().encode(first).length > 1024) return 'That password is too long.'
  if (first !== second) return 'The passwords don’t match.'
  return ''
}
