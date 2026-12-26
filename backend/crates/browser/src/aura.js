// The glow around a page an agent is using, in the browser's own window. It runs beside the page like
// `page.js`, takes no clicks away from it, and is not in the pictures agents take.
globalThis.harnexAura ??= (() => {
  let host, root
  const make = () => {
    host = document.createElement('harnex-aura')
    host.setAttribute('aria-hidden', 'true')
    host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none'
    root = host.attachShadow({ mode: 'closed' })
    root.innerHTML = `<style>
      .glow { position: fixed; inset: 0; box-shadow: inset 0 0 0 3px var(--c), inset 0 0 44px -6px var(--c); animation: breathe 2.4s ease-in-out infinite alternate; }
      .who { position: fixed; left: 50%; bottom: 18px; translate: -50% 0; display: flex; align-items: center; gap: 12px; padding: 7px 7px 7px 16px; border-radius: 17px; color: #fff; background: #111; font: 600 14px/20px system-ui, sans-serif; pointer-events: auto; }
      button { all: unset; padding: 8px 14px; border-radius: 12px; color: #000; background: #fff; cursor: pointer; } button:focus-visible { outline: 2px solid var(--c); }
      @keyframes breathe { from { opacity: .55 } } @media (prefers-reduced-motion: reduce) { .glow { animation: none } }
    </style><div class="glow"></div><div class="who"><span></span><button type="button"></button></div>`
    root.querySelector('button').addEventListener('click', (event) => { if (event.isTrusted) globalThis.harnexTake?.(root.querySelector('button').dataset.take) })
  }
  return ({ name, color, taken, hidden }) => {
    if (!name || hidden) { host?.remove(); return }
    if (!host) make()
    host.style.setProperty('--c', taken ? '#fff' : color)
    root.querySelector('span').textContent = taken ? `You have the page. ${name} waits.` : `${name} is using this page`
    const button = root.querySelector('button')
    button.textContent = taken ? 'Hand it back' : 'Take control'
    button.dataset.take = taken ? 'no' : 'yes'
    if (!host.isConnected) document.documentElement?.append(host)
  }
})()
