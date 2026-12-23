# Hidn for Windows x64

Temporarily block selected hostnames before lending your computer. Hidn can also try to close verified Chrome and Edge tabs once. You stay signed in.

The package includes the native Rust executable and a small Node.js launcher. It requires x64 Node.js on Windows. There are no runtime dependencies or install scripts.

## Run from PowerShell

```powershell
npx hidnrun --help
```

For regular use, install the `hidnrun` package once. It adds the `hidn` command to your terminal.

```powershell
npm install --global hidnrun
hidn init
hidn add messenger.com
hidn lock --dry-run
```

Enter passwords only at the private prompts. The preview leaves HOSTS unchanged. Run `hidn lock` to apply the rules and `hidn unlock` to remove them. Approve Windows elevation as the same user. Run `hidn status` to check the result.

HOSTS affects all accounts. Existing connections may still work. Save drafts before using `hidn lock --close-tabs`. Tab closing is experimental. Check background tabs yourself, especially after exit code 2.

## Remove

Run `hidn unlock` before uninstalling. To also remove saved settings, run `hidn reset` and confirm the prompt. Then run `npm uninstall --global hidnrun`. Removing the package alone leaves existing rules and settings in place.

[Full guide](https://github.com/hsr88/hidn#readme) · [Recovery](https://github.com/hsr88/hidn/blob/main/docs/security.md) · [Website](https://hidn.run/)
