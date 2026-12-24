import { useState, useEffect, type ReactNode } from 'react'
import {
  Eye,
  EyeOff,
  Plus,
  Check,
  X,
  ArrowRight,
  LockKeyhole,
  Globe2,
  KeyRound,
  Power,
  PanelTopClose,
  RefreshCw,
  ArrowUpRight,
  ChevronRight,
} from 'lucide-react'
import { normalize, presets, validate, type Password, type View } from './api'
import { Cat } from './Cat'
import { invoke } from '@tauri-apps/api/core'
import type { Updates } from './Extras'
import { version } from '../package.json'

export function PasswordField({
  label,
  autoFocus = false,
  ...props
}: {
  label: string
  autoFocus?: boolean
  value: string
  onChange: (s: string) => void
}) {
  const [visible, setVisible] = useState(false)
  return (
    <label className="password">
      {label}
      <span className="field">
        <input
          type={visible ? 'text' : 'password'}
          autoFocus={autoFocus}
          spellCheck={false}
          autoComplete="off"
          value={props.value}
          onChange={(e) => props.onChange(e.target.value)}
        />
        <button
          type="button"
          className="icon"
          aria-label={(visible ? 'Hide ' : 'Show ') + label.toLowerCase()}
          aria-pressed={visible}
          onClick={() => setVisible(!visible)}
        >
          {visible ? <EyeOff /> : <Eye />}
        </button>
      </span>
    </label>
  )
}

export function Switch({
  title,
  hint,
  icon,
  checked,
  onChange,
}: {
  title: string
  hint: string
  icon: ReactNode
  checked: boolean
  onChange: () => void
}) {
  return (
    <button
      type="button"
      className="row"
      role="switch"
      aria-checked={checked}
      aria-label={title}
      onClick={onChange}
    >
      {icon}
      <span>
        {title}
        <small>{hint}</small>
      </span>
      <i className="switch" />
    </button>
  )
}

export function PasswordPair({ value, set }: { value: Password; set: (p: Password) => void }) {
  return (
    <>
      <PasswordField
        label="New password"
        autoFocus
        value={value.first}
        onChange={(first) => set({ ...value, first })}
      />
      <PasswordField
        label="Confirm password"
        value={value.second}
        onChange={(second) => set({ ...value, second })}
      />
    </>
  )
}

export function Websites({
  initial,
  onSave,
  locked = false,
  setup = false,
}: {
  initial: string[]
  onSave: (sites: string[]) => void
  locked?: boolean
  setup?: boolean
}) {
  const [groups, setGroups] = useState<Record<string, string[]>>({})
  const [picked, setPicked] = useState<string[]>([])
  const [sites, setSites] = useState(initial)
  const [text, setText] = useState('')
  const [error, setError] = useState('')
  const [adding, setAdding] = useState(false)
  useEffect(() => {
    presets()
      .then(setGroups)
      .catch(() => setError('Couldn’t load website groups.'))
  }, [])
  async function add() {
    if (!text.trim() || adding) return
    setAdding(true)
    try {
      const host = await normalize(text)
      if (sites.includes(host)) setError('That address is already on your list.')
      else if (sites.length >= 2048) setError('You can save up to 2,048 addresses.')
      else {
        setSites((prev) => [host, ...prev])
        setText('')
        setError('')
      }
    } catch {
      setError('Enter an address like example.com.')
    } finally {
      setAdding(false)
    }
  }
  function toggleGroup(name: string, names: string[], selected: boolean) {
    setError('')
    if (selected) {
      // The social and messaging presets overlap. Removing one should leave
      // addresses still covered by another chosen group in place.
      const keep = picked.filter((group) => group !== name)
      const shared = new Set(keep.flatMap((group) => groups[group]))
      setPicked(keep)
      setSites(sites.filter((host) => !names.includes(host) || shared.has(host)))
    } else {
      setPicked([...new Set([...picked, name])])
      setSites([...new Set([...sites, ...names])])
    }
  }
  return (
    <div className="screen sites">
      <h1>{setup ? 'Choose websites' : 'Manage websites'}</h1>
      <p>
        {locked
          ? 'Saving changes updates the active block.'
          : 'Add exact addresses. Include www separately.'}
      </p>
      <div className="groups">
        {Object.entries(groups).map(([name, names]) => {
          const selected = names.every((s) => sites.includes(s))
          return (
            <button
              key={name}
              type="button"
              aria-pressed={selected}
              title={names.join(', ')}
              onClick={() => toggleGroup(name, names, selected)}
            >
              {selected && <Check size={12} />}
              {name === 'ai' ? 'AI' : name[0].toUpperCase() + name.slice(1)}
            </button>
          )
        })}
      </div>
      <form
        className="field"
        onSubmit={(e) => {
          e.preventDefault()
          void add()
        }}
      >
        <Globe2 size={17} />
        <input
          aria-label="Website address"
          placeholder="example.com"
          spellCheck={false}
          autoComplete="off"
          value={text}
          onChange={(e) => {
            setText(e.target.value)
            setError('')
          }}
        />
        <button
          type="submit"
          className="icon add"
          aria-label="Add website"
          disabled={!text.trim() || adding}
        >
          <Plus />
        </button>
      </form>
      {error && <small role="alert">{error}</small>}
      <div className="list-label">
        {sites.length} {sites.length === 1 ? 'address' : 'addresses'}
      </div>
      <ul className="addresses" aria-label="Selected websites">
        {sites.length === 0 && (
          <li className="empty">
            <span role="status">
              {locked
                ? 'Save to remove all websites and lift the block.'
                : 'Pick a group above or add your own.'}
            </span>
          </li>
        )}
        {sites.map((host) => (
          <li key={host}>
            <span>{host}</span>
            <button
              className="icon"
              aria-label={'Remove ' + host}
              onClick={() => {
                setSites(sites.filter((s) => s !== host))
                setPicked(picked.filter((group) => !groups[group].includes(host)))
                setError('')
              }}
            >
              <X size={15} />
            </button>
          </li>
        ))}
      </ul>
      <button
        className="primary"
        disabled={adding || (setup && sites.length === 0)}
        onClick={() =>
          text.trim() ? setError('Press + to add the address or clear the field.') : onSave(sites)
        }
      >
        {setup ? 'Continue' : 'Save websites'}
        {setup ? <ArrowRight /> : <Check />}
      </button>
    </div>
  )
}

function Minimum({ value, change }: { value: number; change: (n: number) => void }) {
  return (
    <label className="minimum">
      Minimum length
      <select value={value} onChange={(e) => change(Number(e.target.value))}>
        {Array.from({ length: 27 }, (_, i) => (
          <option key={i} value={i + 6}>
            {i + 6} characters
          </option>
        ))}
      </select>
    </label>
  )
}

export function Settings({
  updates,
  install,
  view,
  save,
}: {
  updates: Updates
  install: () => void
  view: View
  save: (
    close: boolean,
    startup: boolean | null,
    minimum: number,
    auto: boolean | undefined,
    password?: Password,
  ) => void
}) {
  const [minimum, setMinimum] = useState(view.minimum ?? 10)
  const [auto, setAuto] = useState(view.autoUpdates ?? true)
  const [close, setClose] = useState(view.close)
  const [startup, setStartup] = useState(view.startup)
  const [password, setPassword] = useState({ first: '', second: '' })
  const [changing, setChanging] = useState(false)
  const dirty =
    close !== view.close || startup !== view.startup || auto !== (view.autoUpdates ?? true)
  const [error, setError] = useState('')
  return (
    <form
      className="screen settings"
      onSubmit={(e) => {
        e.preventDefault()
        const replace = changing && !!(password.first || password.second)
        if (replace && validate(password, minimum)) {
          setError(validate(password, minimum))
          return
        }
        save(
          close,
          startup === view.startup || startup === null || startup === 'other'
            ? null
            : startup === 'current',
          minimum,
          view.installed ? auto : undefined,
          replace ? password : undefined,
        )
      }}
    >
      <h1>{changing ? 'Change password' : 'Settings'}</h1>
      {changing ? (
        <>
          <p>
            Choose a minimum for new passwords. Leave both fields blank to keep your current
            password.
          </p>
          <Minimum value={minimum} change={setMinimum} />
          <PasswordPair value={password} set={setPassword} />
          {error && <small role="alert">{error}</small>}
          <button
            type="button"
            className="link"
            onClick={() => {
              setPassword({ first: '', second: '' })
              setMinimum(view.minimum ?? 10)
              setChanging(false)
            }}
          >
            Keep current password
          </button>
        </>
      ) : (
        <>
          <p>
            Hidn {version}
            {!view.installed && ' · Portable'}
          </p>
          {startup === 'other' ? (
            <div className="row startup-repair">
              <Power />
              <span>
                Start with Windows<small>Old startup path detected.</small>
              </span>
              <button type="button" className="link" onClick={() => setStartup('current')}>
                Use this copy
              </button>
              <button type="button" className="link" onClick={() => setStartup('off')}>
                Turn off
              </button>
            </div>
          ) : (
            <Switch
              title="Start with Windows"
              hint={
                startup === null ? 'Startup status unavailable.' : 'Run quietly in the system tray.'
              }
              checked={startup === 'current'}
              icon={<Power />}
              onChange={() => setStartup(startup === 'current' ? 'off' : 'current')}
            />
          )}
          <Switch
            title="Close matching tabs"
            hint="Chrome and Edge. Save drafts first."
            checked={close}
            icon={<PanelTopClose />}
            onChange={() => setClose(!close)}
          />
          <button type="button" className="row" onClick={() => setChanging(true)}>
            <KeyRound />
            <span>Change password</span>
            <ChevronRight />
          </button>
          {view.installed ? (
            <>
              <Switch
                title="Check for updates automatically"
                hint="Daily via GitHub. Install when ready."
                icon={<RefreshCw />}
                checked={auto}
                onChange={() => setAuto(!auto)}
              />
              <div className="update-actions">
                <small aria-live="polite">
                  {updates.checking
                    ? 'Checking GitHub…'
                    : updates.available
                      ? dirty
                        ? 'Save changes before updating.'
                        : 'Hidn ' + updates.available + ' is ready.'
                      : updates.message}
                </small>
                {updates.available ? (
                  <button
                    type="button"
                    className="link"
                    disabled={dirty || updates.checking}
                    onClick={install}
                  >
                    Update now
                  </button>
                ) : (
                  <button
                    type="button"
                    className="link"
                    disabled={updates.checking}
                    onClick={updates.check}
                  >
                    Check now
                  </button>
                )}
              </div>
            </>
          ) : (
            <button
              type="button"
              className="row"
              onClick={() =>
                void invoke('visit', { destination: 'releases' }).catch(() =>
                  setError('Couldn’t open your browser.'),
                )
              }
            >
              <RefreshCw />
              <span>
                Latest release<small>Portable updates are manual.</small>
              </span>
              <ArrowUpRight />
            </button>
          )}
          {error && <small role="alert">{error}</small>}
        </>
      )}
      <button className="primary bottom">
        <Check />
        Save settings
      </button>
    </form>
  )
}

export function Start({
  minimum,
  setMinimum,
  step,
  password,
  setPassword,
  sites,
  setSites,
  next,
  finish,
}: {
  minimum: number
  setMinimum: (value: number) => void
  step: number
  password: Password
  setPassword: (p: Password) => void
  sites: string[]
  setSites: (s: string[]) => void
  next: () => void
  finish: (startup: boolean) => void
}) {
  const [error, setError] = useState('')
  const [startup, setStartup] = useState(false)
  if (step === 2)
    return (
      <Websites
        initial={sites}
        setup
        onSave={(s) => {
          setSites(s)
          next()
        }}
      />
    )
  if (step === 3)
    return (
      <div className="screen startup">
        <Cat sleep />
        <h1>Start with Windows?</h1>
        <p>Hidn can wait in the system tray when you sign in. No window will pop up.</p>
        <Switch
          title="Start with Windows"
          icon={<Power />}
          hint="You can change this later."
          checked={startup}
          onChange={() => setStartup(!startup)}
        />
        <button className="primary bottom" onClick={() => finish(startup)}>
          Finish setup
          <Check />
        </button>
      </div>
    )
  return (
    <form
      className="screen first"
      onSubmit={(e) => {
        e.preventDefault()
        const issue = validate(password, minimum)
        if (issue) setError(issue)
        else next()
      }}
    >
      <Cat />
      <h1>Set a password</h1>
      <p>You’ll need it to unlock sites and edit your list.</p>
      <Minimum value={minimum} change={setMinimum} />
      <PasswordPair
        value={password}
        set={(p) => {
          setError('')
          setPassword(p)
        }}
      />
      {error && <small role="alert">{error}</small>}
      <button className="primary bottom">
        <LockKeyhole />
        Continue
      </button>
    </form>
  )
}
