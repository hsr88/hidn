import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  ArrowLeft,
  ChevronRight,
  Globe2,
  KeyRound,
  LockKeyhole,
  LockKeyholeOpen,
  Minus,
  PanelTopClose,
  Settings2,
  X,
} from 'lucide-react'
import { Cat, Logo } from './Cat'
import { Start, Settings, Websites, PasswordField, Switch } from './Screens'
import { perform, forget, type View } from './api'
import { Footer, useUpdates } from './Extras'
import './style.css'

type Target = 'websites' | 'settings' | 'unlock' | 'toggle'
type Page = 'start' | 'home' | 'gate' | 'settings' | 'websites'
const empty = { first: '', second: '' }

function App() {
  const [view, setView] = useState<View>()
  const [page, setPage] = useState<Page>('home')
  const [target, setTarget] = useState<Target>('unlock')
  const [minimum, setMinimum] = useState(10)
  const updates = useUpdates(!!view?.installed)
  const [step, setStep] = useState(1)
  const [password, setPassword] = useState(empty)
  const [sites, setSites] = useState<string[]>([])
  const [pass, setPass] = useState('')
  const [problem, setProblem] = useState('')
  const [notice, setNotice] = useState('')
  const [busy, setBusy] = useState('')
  const inFlight = useRef(false)
  const generation = useRef(0)

  function clearPrivate() {
    setView((current) => current && { ...current, sites: null, ticket: null, startup: null })
    setPass('')
    setPassword(empty)
    setSites([])
    setStep(1)
  }
  function home(current: View, message = '') {
    setView(current)
    clearPrivate()
    setPage(current.ready ? 'home' : 'start')
    setNotice(
      current.warning ||
        (current.partial
          ? (current.closed || 0) + ' closed. Some tabs may still be open. Check your windows.'
          : current.closed !== null
            ? current.closed + ' matching ' + (current.closed === 1 ? 'tab' : 'tabs') + ' closed.'
            : message),
    )
  }
  async function run(
    label: string,
    task: () => Promise<View>,
    accept: (value: View) => void = home,
  ) {
    if (inFlight.current) return
    inFlight.current = true
    const id = ++generation.current
    setBusy(label)
    setProblem('')
    setNotice('')
    try {
      const data = await task()
      if (id === generation.current) accept(data)
    } catch (error) {
      if (id === generation.current) {
        const message =
          typeof error === 'string' ? error : 'Hidn couldn’t finish. Please try again.'
        setProblem(message)
        if (page === 'home' || page === 'websites' || page === 'settings') {
          clearPrivate()
          setPage('home')
          try {
            const latest = await perform({ type: 'status' })
            if (id === generation.current) home(latest)
          } catch {
            if (id === generation.current) setView(undefined)
          }
        }
      }
    } finally {
      if (id === generation.current) {
        inFlight.current = false
        setBusy('')
      }
    }
  }
  async function install() {
    if (!updates.available || inFlight.current) return
    inFlight.current = true
    setNotice('')
    setProblem('')
    setBusy('Downloading and verifying Hidn')
    try {
      await updates.install()
    } catch (error) {
      setProblem(
        typeof error === 'string' ? error : 'Couldn’t install the update. Try again later.',
      )
    } finally {
      inFlight.current = false
      setBusy('')
    }
  }
  function gate(which: Target) {
    setPass('')
    setNotice('')
    setProblem('')
    setTarget(which)
    setPage('gate')
  }
  function refresh(route = 'home') {
    void run(
      'Checking websites',
      () => perform({ type: 'status' }),
      (data) => {
        home(data)
        if (!data.ready) return
        if (route === 'settings' || route === 'websites' || (route === 'unlock' && data.locked))
          gate(route)
      },
    )
  }
  function back() {
    if (page === 'start') {
      if (step === 2) setPassword(empty)
      setStep((n) => Math.max(1, n - 1))
      setProblem('')
      return
    }
    clearPrivate()
    setPage('home')
    void run('Checking websites', async () => {
      await forget()
      return perform({ type: 'status' })
    })
  }
  function verify() {
    const password = pass
    setPass('')
    if (target === 'unlock') {
      void run('Unlocking websites', () => perform({ type: 'unlock', password }))
    } else {
      const scope = target === 'websites' ? 'websites' : 'settings'
      void run(
        'Checking password',
        async () => {
          const opened = await perform({ type: 'open', scope, password })
          if (target !== 'toggle') return opened
          return perform({
            type: 'preferences',
            ticket: opened.ticket!,
            startup: null,
            close: !opened.close,
          })
        },
        (data) => {
          if (target === 'toggle') home(data)
          else {
            setView(data)
            setPage(scope)
          }
        },
      )
    }
  }

  const navigate = useEffectEvent((route: string) => {
    if (route === 'busy') return
    if (route === 'locking') {
      clearPrivate()
      setPage('home')
      setProblem('')
      setNotice('')
      setBusy('Locking websites')
      inFlight.current = true
      generation.current++
      return
    }
    if (!inFlight.current) refresh(route)
  })
  const focus = useEffectEvent(() => {
    // A native tray route can arrive in the same frame as the focus event.
    // A status read must never consume the pending route or busy state.
    if (page !== 'home' || inFlight.current) return
    const id = generation.current
    void perform({ type: 'status' })
      .then((data) => {
        if (
          id === generation.current &&
          (!view ||
            view.count !== data.count ||
            view.close !== data.close ||
            view.locked !== data.locked ||
            view.ready !== data.ready)
        )
          home(data)
      })
      .catch(() => {})
  })
  const dismiss = useEffectEvent(() => {
    if (page === 'start' && step === 1) setPassword(empty)
    if (page === 'gate' || page === 'settings' || page === 'websites') {
      // UAC takes focus while an authorized change is underway.
      if (inFlight.current && (page !== 'gate' || target === 'unlock' || target === 'toggle'))
        return
      generation.current++
      inFlight.current = false
      setBusy('')
      clearPrivate()
      setPage('home')
      setProblem('')
      void forget().catch(() => {})
    }
  })
  useEffect(() => {
    const handlers = [
      listen<string>('navigate', (event) => navigate(event.payload)),
      listen<View>('locked', (event) => {
        inFlight.current = false
        setBusy('')
        home(event.payload)
      }),
      listen<string>('lock-error', (event) => {
        inFlight.current = false
        setBusy('')
        setProblem(event.payload)
        void perform({ type: 'status' })
          .then((data) => home(data))
          .catch(() => setView(undefined))
      }),
    ]
    window.addEventListener('focus', focus)
    window.addEventListener('blur', dismiss)
    refresh()
    return () => {
      for (const handler of handlers) void handler.then((stop) => stop())
      window.removeEventListener('focus', focus)
      window.removeEventListener('blur', dismiss)
    }
  }, [])
  useEffect(() => {
    if (page !== 'websites' && page !== 'settings') return
    const timeout = setTimeout(() => dismiss(), 180000)
    return () => clearTimeout(timeout)
  }, [page])
  useEffect(() => {
    if (page !== 'home') return
    const timer = setInterval(() => {
      if (!document.hasFocus() || inFlight.current) return
      const id = generation.current
      void perform({ type: 'status' })
        .then((data) => {
          if (id !== generation.current) return
          if (
            !data.ready ||
            !view ||
            view.locked !== data.locked ||
            view.count !== data.count ||
            view.close !== data.close
          )
            home(data)
        })
        .catch(() => {
          if (id === generation.current) {
            setView(undefined)
            setProblem('Couldn’t verify the active rules. Try again.')
          }
        })
    }, 5000)
    return () => clearInterval(timer)
  }, [page, view])

  const showBack = page !== 'home' && (page !== 'start' || step > 1)
  const locked = view?.locked === true
  const heading =
    target === 'unlock'
      ? 'Unlock websites'
      : target === 'websites'
        ? 'Manage websites'
        : target === 'settings'
          ? 'Settings'
          : view?.close
            ? 'Keep tabs open'
            : 'Close matching tabs'
  return (
    <main
      onKeyDown={(e) => {
        if (e.key === 'Escape' && showBack && !busy) back()
      }}
    >
      <header data-tauri-drag-region>
        {showBack ? (
          <button className="icon" aria-label="Back" onClick={back} disabled={!!busy}>
            <ArrowLeft />
          </button>
        ) : (
          <Logo />
        )}
        {page === 'start' && <span className="steps">Step {step} of 3</span>}
        <span className="space" data-tauri-drag-region />
        {page === 'home' && view?.ready && (
          <button
            className="icon gear"
            aria-label="Settings"
            onClick={() => gate('settings')}
            disabled={!!busy}
          >
            <Settings2 />
          </button>
        )}
        <button
          className="icon"
          aria-label="Minimize"
          onClick={() => void getCurrentWindow().minimize()}
        >
          <Minus />
        </button>
        <button
          className="icon"
          aria-label="Close to tray"
          title="Close to tray"
          onClick={() => void getCurrentWindow().close()}
        >
          <X />
        </button>
      </header>
      <div className="content" inert={!!busy}>
        {view && page === 'start' && (
          <Start
            key={step}
            minimum={minimum}
            setMinimum={setMinimum}
            step={step}
            password={password}
            setPassword={setPassword}
            sites={sites}
            setSites={setSites}
            next={() => setStep(step + 1)}
            finish={(startup) =>
              void run('Saving your setup', () =>
                perform({ type: 'initialize', minimum, password, sites, startup }),
              )
            }
          />
        )}
        {view?.ready && page === 'home' && (
          <div className="screen home">
            <Cat sleep={locked} />
            {updates.offer && (
              <div className="update-banner">
                <strong>Hidn {updates.offer} is available</strong>
                <button onClick={install} disabled={updates.checking}>
                  Update now
                </button>
                <button onClick={updates.later}>Later</button>
              </div>
            )}
            <h1>{locked ? 'Sites are locked' : 'Sites are open'}</h1>
            <p>
              {view.count} {view.count === 1 ? 'website' : 'websites'}{' '}
              {locked ? 'blocked on this PC' : 'on your list'}
            </p>
            <button
              className="primary"
              onClick={() =>
                locked
                  ? gate('unlock')
                  : !view.count
                    ? gate('websites')
                    : void run(view.close ? 'Locking and checking tabs' : 'Locking websites', () =>
                        perform({ type: 'lock' }),
                      )
              }
            >
              {locked ? <LockKeyholeOpen /> : <LockKeyhole />}
              {locked ? 'Unlock websites' : view.count ? 'Lock websites' : 'Add websites'}
            </button>
            <div className="rows">
              <button className="row" onClick={() => gate('websites')}>
                <Globe2 />
                <span>Manage websites</span>
                <ChevronRight />
              </button>
              <Switch
                title="Close matching tabs"
                icon={<PanelTopClose />}
                hint="Chrome & Edge · Save drafts first."
                checked={view.close}
                onChange={() => gate('toggle')}
              />
            </div>
            <Footer error={setProblem} />
          </div>
        )}
        {page === 'gate' && (
          <form
            className="screen gate"
            onSubmit={(e) => {
              e.preventDefault()
              verify()
            }}
          >
            <Cat sleep={locked} />
            <h1>{heading}</h1>
            <p>
              {target === 'toggle' && !view?.close
                ? 'Hidn will try to close verified Chrome and Edge tabs when you lock. Unsaved drafts can be lost.'
                : 'Enter your Hidn password to continue.'}
            </p>
            <PasswordField
              label="Password"
              value={pass}
              autoFocus
              onChange={(s) => {
                setProblem('')
                setPass(s)
              }}
            />
            <button className="primary bottom" disabled={!pass}>
              <KeyRound />
              {target === 'unlock'
                ? 'Unlock websites'
                : target === 'toggle'
                  ? 'Confirm change'
                  : 'Continue'}
            </button>
          </form>
        )}
        {view && page === 'websites' && (
          <Websites
            initial={view.sites!}
            locked={view.locked}
            onSave={(sites) =>
              void run('Saving websites', () =>
                perform({ type: 'replace', ticket: view.ticket!, sites }),
              )
            }
          />
        )}
        {view && page === 'settings' && (
          <Settings
            view={view}
            updates={updates}
            install={install}
            save={(close, startup, minimum, autoUpdates, password) =>
              void run('Saving settings', () =>
                perform({
                  type: 'preferences',
                  ticket: view.ticket!,
                  close,
                  startup,
                  minimum,
                  autoUpdates,
                  password,
                }),
              )
            }
          />
        )}
        {!view && !busy && (
          <div className="screen gate">
            <Cat />
            <h1>Check your block</h1>
            <p>Hidn couldn’t read the current state.</p>
            <button className="primary" onClick={() => refresh()}>
              Try again
            </button>
          </div>
        )}
      </div>
      {!!busy && (
        <div role="status" className="busy">
          <span className="spinner" />
          {busy}…
        </div>
      )}
      {!busy && (notice || problem) && (
        <div role={problem ? 'alert' : 'status'} className="toast">
          <span>{problem || notice}</span>
          <button
            aria-label="Dismiss"
            className="icon"
            onClick={() => {
              setProblem('')
              setNotice('')
            }}
          >
            <X size={16} />
          </button>
        </div>
      )}
    </main>
  )
}

createRoot(document.getElementById('root')!).render(<App />)
