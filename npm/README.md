# Hidn CLI for Windows x64

Want the app with buttons and a cat in the system tray? [Download Hidn Desktop](https://hidn.run/). This package contains the command line version. Both use the same password and list on your Windows account.

Block selected websites before lending your computer. Hidn can also try to close verified Chrome and Edge tabs once. You stay signed in.

The package includes the native Rust executable and a small Node.js launcher. It requires x64 Node.js on Windows. There are no runtime dependencies or install scripts.

## Run from PowerShell

```powershell
npx hidnrun --help
```

For regular use, install the `hidnrun` package once. It adds the `hidn` command to your terminal.

```powershell
npm install --global hidnrun
hidn status
```

If you have already set up Desktop, skip initialization. On a new account, run `hidn init` once. To add a site and preview your block, run `hidn add web.whatsapp.com` and then `hidn lock --dry-run`.

Enter passwords only at the private prompts. The preview leaves HOSTS unchanged. Run `hidn lock` to apply the rules and `hidn unlock` to remove them. Approve Windows elevation as the same user. Run `hidn status` to check the result.

HOSTS affects all accounts. Existing connections may still work. Save drafts before using `hidn lock --close-tabs`. Tab closing is experimental. Check background tabs yourself, especially after exit code 2.

## Remove

Run `hidn unlock` before uninstalling. To also remove saved settings, run `hidn reset` and confirm the prompt. Then run `npm uninstall --global hidnrun`. Removing the package alone leaves existing rules and settings in place.

[Full guide](https://github.com/hsr88/hidn#readme) · [Recovery](https://github.com/hsr88/hidn/blob/main/docs/security.md) · [Website](https://hidn.run/)
