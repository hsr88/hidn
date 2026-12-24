import { test, expect, type Page } from '@playwright/test'

async function open(
  page: Page,
  ready = true,
  partial = false,
  initial = ['example.com', 'www.example.com', 'sample.test'],
  edition: 'portable' | 'installed' | 'newer' = 'installed',
  oldStartup = false,
) {
  // A test-only Tauri transport. It never writes a file or starts a native scan.
  await page.addInitScript(
    ({ ready, partial, initial, edition, oldStartup }) => {
      const callbacks: ((event: unknown) => void)[] = []
      const listeners: Record<string, number> = {}
      let names = initial
      let startup = oldStartup ? 'other' : 'off'
      let minimum = 10
      let autoUpdates = true
      const calls: string[] = []
      const state = {
        ready,
        installed: edition !== 'portable',
        close: false,
        locked: false,
        partial: false,
        closed: null,
        warning: null,
      }
      const snapshot = () => ({ ...state, count: names.length })
      Object.assign(window, {
        calls,
        tray: (name: string, value: unknown) => callbacks[listeners[name]]({ payload: value }),
        __TAURI_INTERNALS__: {
          transformCallback: (cb: (event: unknown) => void) => callbacks.push(cb) - 1,
          metadata: { currentWindow: { label: 'main' } },
          invoke: async (cmd: string, params: any) => {
            if (cmd === 'plugin:event|listen') {
              listeners[params.event] = params.handler
              return params.handler
            }
            if (cmd === 'forget') return
            if (cmd === 'visit') {
              calls.push(params.destination)
              return
            }
            if (cmd === 'check_updates') {
              calls.push(params.manual ? 'manual' : 'auto')
              return edition === 'newer' ? '0.3.2' : null
            }
            if (cmd === 'install_update') {
              calls.push('install ' + params.version)
              throw 'Verification failed.'
            }
            if (cmd === 'presets')
              return {
                ai: ['ai.test'],
                email: ['mail.test'],
                messaging: ['chat.test', 'abc.test'],
                social: ['abc.test', 'social.test'],
                work: ['work.test'],
              }
            if (cmd === 'normalize') {
              if (!params.value.includes('.')) throw Error()
              return params.value.trim().toLowerCase()
            }
            if (cmd !== 'perform') throw Error('Unexpected command')
            const a = params.action
            if (typeof a.password === 'string' && a.password.length < 6)
              throw 'Incorrect password. Try again.'
            switch (a.type) {
              case 'initialize':
                state.ready = true
                minimum = a.minimum
                names = a.sites
                startup = a.startup ? 'current' : 'off'
                break
              case 'lock':
                state.locked = true
                return { ...snapshot(), closed: partial ? 1 : null, partial }
              case 'unlock':
                window.dispatchEvent(new Event('blur'))
                state.locked = false
                break
              case 'open':
                return {
                  ...snapshot(),
                  ticket: 'temporary',
                  ...(a.scope === 'settings'
                    ? { startup, minimum, autoUpdates }
                    : { sites: names }),
                }
              case 'replace':
              case 'preferences':
                if (a.ticket !== 'temporary') throw Error()
                if (a.type === 'replace') {
                  if (state.locked) window.dispatchEvent(new Event('blur'))
                  names = a.sites
                  if (!names.length) state.locked = false
                } else {
                  state.close = a.close
                  minimum = a.minimum ?? minimum
                  autoUpdates = a.autoUpdates ?? autoUpdates
                  if (typeof a.startup === 'boolean') startup = a.startup ? 'current' : 'off'
                }
                break
              case 'cancel':
                break
              case 'status':
                if ((window as any).statusError) throw (window as any).statusError
                if (a.checkStartup && startup === 'other')
                  return {
                    ...snapshot(),
                    warning: 'Windows has an old startup path for Hidn. Open Settings to fix it.',
                  }
                break
              default:
                throw Error()
            }
            return snapshot()
          },
        },
      })
    },
    { ready, partial, initial, edition, oldStartup },
  )
  await page.goto('/')
  await page.emulateMedia({ reducedMotion: 'reduce' })
}
const click = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const enter = async (page: Page) => {
  await page.getByLabel('Password', { exact: true }).evaluate((node: HTMLInputElement) => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!
    set.call(node, crypto.randomUUID())
    node.dispatchEvent(new Event('input', { bubbles: true }))
  })
}
async function check(page: Page, name: string) {
  await page.evaluate(() => document.fonts.ready)
  expect(
    await page.locator('.content').evaluate((el) => el.scrollHeight - el.clientHeight),
  ).toBeLessThanOrEqual(1)
  if (process.env.CAPTURE)
    await page.screenshot({ path: '../../../target/desktop-' + name + '.png' })
}

test('a stale startup path changes only after an explicit choice and save', async ({ page }) => {
  await open(page, true, false, ['example.test'], 'installed', true)
  await expect(page.getByRole('status')).toContainText('old startup path')
  await click(page, 'Dismiss')
  const settings = async () => {
    await click(page, 'Settings')
    await enter(page)
    await click(page, 'Continue')
  }
  await settings()
  await expect(page.getByText('Old startup path detected.')).toBeVisible()
  await check(page, 'stale-startup')
  await click(page, 'Save settings')
  await settings()
  await click(page, 'Turn off')
  await click(page, 'Back')
  await settings()
  await click(page, 'Use this copy')
  await click(page, 'Save settings')
  await settings()
  await expect(page.getByRole('switch', { name: /Start with Windows/ })).toBeChecked()
  await expect(page.getByText('Use this copy')).toHaveCount(0)

  // Reload the fixture with the old registration and opt out instead.
  await page.reload()
  await click(page, 'Dismiss')
  await settings()
  await click(page, 'Turn off')
  await click(page, 'Save settings')
  await settings()
  await expect(page.getByRole('switch', { name: /Start with Windows/ })).not.toBeChecked()
})

test('polling preserves the configuration error and clears it after recovery', async ({ page }) => {
  await page.clock.install()
  await open(page)
  await expect(page.getByText('Sites are open')).toBeVisible()
  await page.evaluate(() => {
    ;(window as any).statusError = 'Invalid configuration. See the recovery guide.'
  })
  await page.clock.fastForward(5100)
  await expect(page.getByRole('alert')).toContainText('Invalid configuration')
  await expect(page.getByText('Try again', { exact: true })).toBeVisible()
  await page.clock.fastForward(5100)
  await expect(page.getByRole('alert')).toContainText('Invalid configuration')
  await page.evaluate(() => {
    ;(window as any).statusError = null
  })
  await page.clock.fastForward(5100)
  await expect(page.getByText('Sites are open')).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('first launch, exact website selection and optional startup', async ({ page }) => {
  await open(page, false)
  await expect(page.getByText('Step 1 of 3')).toBeVisible()
  await check(page, 'start')
  await click(page, 'Continue')
  await expect(page.getByRole('alert')).toBeVisible()
  await page.evaluate(() => {
    const value = crypto.randomUUID()
    for (const input of document.querySelectorAll('input')) {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, value)
      input.dispatchEvent(new Event('input', { bubbles: true }))
    }
  })
  await click(page, 'Continue')
  await expect(page.getByRole('button', { name: 'Continue' })).toBeDisabled()
  await click(page, 'Messaging')
  await click(page, 'Social')
  await expect(page.getByText('3 addresses')).toBeVisible()
  await click(page, 'Social')
  await expect(page.getByText('abc.test')).toBeVisible()
  await expect(page.getByText('2 addresses')).toBeVisible()
  await click(page, 'Social')
  await page.getByLabel('Website address').fill('bad')
  await click(page, 'Add website')
  await expect(page.getByRole('alert')).toBeVisible()
  await page.getByLabel('Website address').fill('site.test')
  await click(page, 'Add website')
  await expect(page.getByText('4 addresses')).toBeVisible()
  await check(page, 'sites')
  await click(page, 'Continue')
  await check(page, 'startup')
  await page.getByRole('switch').click()
  await click(page, 'Finish setup')
  await expect(page.getByText('4 websites on your list')).toBeVisible()
  await click(page, 'Settings')
  await enter(page)
  await click(page, 'Continue')
  await expect(page.getByRole('switch', { name: 'Start with Windows' })).toBeChecked()
})
test('lock, rejected password and successful unlock after UAC focus change', async ({ page }) => {
  await open(page)
  await expect(page.getByText('Sites are open')).toBeVisible()
  await check(page, 'open')
  await click(page, 'Lock websites')
  await expect(page.getByText('Sites are locked')).toBeVisible()
  await check(page, 'locked')
  await click(page, 'Unlock websites')
  await check(page, 'gate')
  await page.getByLabel('Password', { exact: true }).press('a')
  await click(page, 'Unlock websites')
  await expect(page.getByRole('alert')).toBeVisible()
  await enter(page)
  await click(page, 'Unlock websites')
  await expect(page.getByText('Sites are open')).toBeVisible()
})
test('settings, tab preference, partial result and protected list', async ({ page }) => {
  await open(page, true, true)
  await click(page, 'Settings')
  await enter(page)
  await click(page, 'Continue')
  await expect(page.getByText('Save settings')).toBeVisible()
  await check(page, 'settings')
  await click(page, 'Change password')
  await check(page, 'password')
  await click(page, 'Keep current password')
  await click(page, 'Save settings')
  await page.getByRole('switch').click()
  await enter(page)
  await click(page, 'Confirm change')
  await expect(page.getByRole('switch')).toBeChecked()
  await click(page, 'Lock websites')
  await expect(page.getByRole('status')).toContainText('Some tabs')
  await click(page, 'Manage websites')
  await enter(page)
  await click(page, 'Continue')
  await click(page, 'Remove sample.test')
  await click(page, 'Save websites')
  await expect(page.getByText('2 websites blocked on this PC')).toBeVisible()
})
test('tray routes request authentication and private fields disappear on blur', async ({
  page,
}) => {
  await open(page)
  await expect(page.getByText('Sites are open')).toBeVisible()
  await page.evaluate(() => Reflect.get(window, 'tray')('navigate', 'websites'))
  await enter(page)
  await click(page, 'Continue')
  await expect(page.getByText('sample.test')).toBeVisible()
  await page.evaluate(() => window.dispatchEvent(new Event('blur')))
  await expect(page.getByText('sample.test')).toHaveCount(0)
  await expect(page.getByText('Sites are open')).toBeVisible()
})

test('removing the last locked website saves an empty list after Windows approval', async ({
  page,
}) => {
  await open(page, true, false, ['www.facebook.com'])
  await click(page, 'Lock websites')
  await expect(page.getByText('1 website blocked on this PC')).toBeVisible()
  const edit = async () => {
    await click(page, 'Manage websites')
    await enter(page)
    await click(page, 'Continue')
  }
  await edit()
  await click(page, 'Remove www.facebook.com')
  const save = page.getByRole('button', { name: 'Save websites' })
  await expect(save).toBeEnabled()
  await expect(page.getByRole('status')).toContainText('lift the block')
  await check(page, 'empty-locked')
  await click(page, 'Back')
  await expect(page.getByText('1 website blocked on this PC')).toBeVisible()
  await edit()
  await click(page, 'Remove www.facebook.com')
  await save.click()
  await expect(page.getByText('Sites are open')).toBeVisible()
  await expect(page.getByText('0 websites on your list')).toBeVisible()
  await click(page, 'Add websites')
  await enter(page)
  await click(page, 'Continue')
  await expect(page.getByText('0 addresses')).toBeVisible()
  await expect(page.getByText('www.facebook.com')).toHaveCount(0)
  await page.getByLabel('Website address').fill('other.test')
  await click(page, 'Add website')
  await save.click()
  await expect(page.getByText('1 website on your list')).toBeVisible()
})

test('footer destinations, manual portable updates and updated product screenshots', async ({
  page,
}) => {
  await open(
    page,
    true,
    false,
    ['messenger.com', 'web.whatsapp.com', 'www.messenger.com'],
    'portable',
  )
  await check(page, 'release-open')
  await click(page, 'hidn.run')
  await click(page, 'Support on Ko-fi')
  await click(page, 'Manage websites')
  await enter(page)
  await click(page, 'Continue')
  await expect(page.getByText('messenger.com', { exact: true })).toBeVisible()
  await check(page, 'release-manage')
  await click(page, 'Back')
  await click(page, 'Lock websites')
  await expect(page.getByText('Sites are locked')).toBeVisible()
  await check(page, 'release-locked')
  await click(page, 'Settings')
  await enter(page)
  await click(page, 'Continue')
  await expect(page.getByText('Check now')).toHaveCount(0)
  await check(page, 'portable-settings')
  await page.getByRole('button', { name: /^Latest release/ }).click()
  expect(await page.evaluate(() => (window as any).calls)).toEqual([
    'website',
    'support',
    'releases',
  ])
})

test('setup and settings allow six characters and reject five', async ({ page }) => {
  await open(page, false)
  const length = page.getByLabel('Minimum length')
  const fillPair = (n: number) =>
    page.evaluate((n) => {
      const value = crypto.randomUUID().slice(0, n)
      for (const input of document.querySelectorAll('input')) {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
          input,
          value,
        )
        input.dispatchEvent(new Event('input', { bubbles: true }))
      }
    }, n)
  await expect(length).toHaveValue('10')
  await length.selectOption('6')
  await fillPair(5)
  await click(page, 'Continue')
  await expect(page.getByRole('alert')).toHaveText('Use at least 6 characters.')
  await fillPair(6)
  await click(page, 'Continue')
  await click(page, 'Email')
  await click(page, 'Continue')
  await click(page, 'Finish setup')
  await click(page, 'Settings')
  await enter(page)
  await click(page, 'Continue')
  await click(page, 'Change password')
  await expect(length).toHaveValue('6')
  await check(page, 'password-six')
  await length.selectOption('12')
  await fillPair(6)
  await click(page, 'Save settings')
  await expect(page.getByRole('alert')).toHaveText('Use at least 12 characters.')
  await length.selectOption('6')
  await click(page, 'Save settings')
  await expect(page.getByText('Sites are open')).toBeVisible()
})

test('automatic check, Later, manual update and failed verification preserve lock', async ({
  page,
}) => {
  await open(page, true, false, ['example.test'], 'newer')
  await expect(page.getByText('Hidn 0.3.2 is available')).toBeVisible()
  await check(page, 'update-banner')
  await click(page, 'Update now')
  await expect(page.getByRole('alert')).toHaveText('Verification failed.')
  await click(page, 'Dismiss')
  await click(page, 'Later')
  await click(page, 'Lock websites')
  await expect(page.getByText('Sites are locked')).toBeVisible()
  await expect(page.getByText('Update now')).toHaveCount(0)
  await click(page, 'Settings')
  await enter(page)
  await click(page, 'Continue')
  await click(page, 'Update now')
  await expect(page.getByRole('alert')).toHaveText('Verification failed.')
  await click(page, 'Dismiss')
  await click(page, 'Back')
  await expect(page.getByText('Sites are locked')).toBeVisible()
  await click(page, 'Settings')
  await enter(page)
  await click(page, 'Continue')
  await click(page, 'Update now')
  await expect(page.getByRole('alert')).toHaveText('Verification failed.')
  expect(await page.evaluate(() => (window as any).calls)).toEqual([
    'auto',
    'install 0.3.2',
    'install 0.3.2',
    'install 0.3.2',
  ])
})

test('checks can be disabled and manual checks stay available', async ({ page }) => {
  await open(page)
  const settings = async () => {
    await click(page, 'Settings')
    await enter(page)
    await click(page, 'Continue')
  }
  await settings()
  const toggle = page.getByRole('switch', { name: 'Check for updates automatically' })
  await expect(toggle).toBeChecked()
  await toggle.click()
  await click(page, 'Save settings')
  await settings()
  await expect(toggle).not.toBeChecked()
  await click(page, 'Check now')
  await expect(page.getByText('You’re up to date.')).toBeVisible()
  await check(page, 'manual-update')
  expect(await page.evaluate(() => (window as any).calls)).toEqual(['auto', 'manual'])
})
