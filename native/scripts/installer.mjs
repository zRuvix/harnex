// Makes the installer for the system it runs on: `npm run installer`. It ends up in `native/target/release/bundle`.
// On Linux that is a `.deb`, and an AppImage too when `APPIMAGETOOL` says where that tool is.
import { execFileSync } from 'node:child_process'
import { appendFileSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const cwd = fileURLToPath(new URL('..', import.meta.url)), windows = process.platform === 'win32'
const run = (program, ...args) => execFileSync(program, args, { cwd, stdio: 'inherit', shell: windows })

run('cargo', 'build', '--release', '--locked')
if (windows) {
  // Tauri's tool only runs NSIS here. The program has nothing of Tauri in it.
  run('npx', '--yes', '@tauri-apps/cli@2.13.1', 'bundle')
} else {
  // The tool comes from the same state of Rune as the program.
  const [, rev] = /^rune = .*rev = "(\w+)"/m.exec(readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8'))
  const [formats, icon, category] = process.platform === 'darwin' ? ['dmg', 'icons/icon.icns', 'public.app-category.developer-tools'] : [process.env.APPIMAGETOOL ? 'deb,appimage' : 'deb', 'icons/icon.png', 'Development']
  run('cargo', 'install', '--locked', '--git', 'https://github.com/anomalyco/rune', '--rev', rev, '--root', 'target/tools', 'rune-cli')
  run('target/tools/bin/rune', 'bundle', '--manifest-path', 'Cargo.toml', '--bin-path', 'target/release/harnex', '--icon', icon, '--category', category, '--out-dir', 'target/release/bundle', '--format', formats)
  if (process.platform === 'linux') {
    // Rune's tool cannot say what a package needs, so that is put in afterwards.
    const deb = `target/release/bundle/${readdirSync(new URL('../target/release/bundle', import.meta.url)).find((name) => name.endsWith('.deb'))}`
    run('dpkg-deb', '-R', deb, 'target/deb')
    appendFileSync(new URL('../target/deb/DEBIAN/control', import.meta.url), 'Depends: git, libasound2 | libasound2t64, libxkbcommon0, libxkbcommon-x11-0\n')
    run('dpkg-deb', '--root-owner-group', '-b', 'target/deb', deb)
    rmSync(new URL('../target/deb', import.meta.url), { recursive: true })
  }
}
