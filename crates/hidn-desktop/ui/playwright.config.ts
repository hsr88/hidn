import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './tests',
  timeout: 15000,
  use: {
    baseURL: 'http://127.0.0.1:4367',
    viewport: { width: 420, height: 520 },
    launchOptions: { executablePath: process.env.HIDN_TEST_CHROMIUM },
    trace: 'off',
  },
  webServer: {
    command: 'vite preview --host 127.0.0.1 --port 4367 --strictPort',
    url: 'http://127.0.0.1:4367',
  },
})
