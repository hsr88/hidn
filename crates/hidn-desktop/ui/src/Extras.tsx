import { useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

export function Footer({ error }: { error: (message: string) => void }) {
  function open(destination: 'website' | 'support') {
    void invoke('visit', { destination }).catch(() => error('Couldn’t open your browser.'))
  }
  return (
    <footer className="resources">
      <button type="button" onClick={() => open('website')}>
        <span>
          hidn<b>.</b>run
        </span>
        <svg
          className="out"
          viewBox="0 0 16 16"
          stroke="currentColor"
          fill="none"
          strokeWidth="1.85"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <path d="M3 13 13 3M4 3h9v9" />
        </svg>
      </button>
      <button type="button" onClick={() => open('support')}>
        <svg
          className="cup"
          aria-hidden="true"
          viewBox="0 0 34 32"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.1"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <path d="M10 7c2-2-2-3 0-5m6 5c2-2-2-3 0-5m6 5c2-2-2-3 0-5" />
          <path d="M25 13h3a4.5 4.5 0 0 1 0 9h-4" />
          <path d="M3 11h23v5c0 7-4.5 11-11.5 11S3 23 3 16Z" fill="#ffda9d" />
          <path
            d="M14.5 23C13 21.8 9 19.6 9 17a3 3 0 0 1 5.5-1.6A3 3 0 0 1 20 17c0 2.6-4 4.8-5.5 6Z"
            fill="#b33432"
            stroke="none"
          />
          <path d="M2 28.5q13 2 26 0" />
        </svg>
        Support on Ko-fi
      </button>
    </footer>
  )
}

export function useUpdates(installed: boolean) {
  const [available, setAvailable] = useState<string | null>(null)
  const [checking, setChecking] = useState(false)
  const [message, setMessage] = useState('')
  const [later, setLater] = useState<string | null>(null)
  const running = useRef(false)
  async function check(manual: boolean) {
    if (!installed || running.current) return
    running.current = true
    setChecking(true)
    try {
      const version = await invoke<string | null>('check_updates', { manual })
      setAvailable(version)
      if (manual) {
        setLater(null)
        setMessage(version ? '' : 'You’re up to date.')
      }
    } catch {
      if (manual) {
        setAvailable(null)
        setMessage('Couldn’t reach GitHub. Try again later.')
      }
    } finally {
      running.current = false
      setChecking(false)
    }
  }
  useEffect(() => {
    if (!installed) return
    // Rust reads the saved preference and rate-limits automatic requests across launches.
    void check(false)
    const timer = setInterval(() => void check(false), 3_600_000)
    return () => clearInterval(timer)
  }, [installed])

  return {
    available,
    message,
    checking,
    offer: installed && available !== later ? available : null,
    later: () => setLater(available),
    check: () => check(true),
    install: () => invoke<void>('install_update', { version: available }),
  }
}
export type Updates = ReturnType<typeof useUpdates>
