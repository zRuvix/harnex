// Runs beside the page, in a world of its own: the page can neither see nor change it.
globalThis.harnex ??= (() => {
  const names = new Map()
  const known = new WeakMap()
  let last = 0
  const nameOf = (element) => {
    let name = known.get(element)
    if (!name) { name = `e${++last}`; known.set(element, name); names.set(name, new WeakRef(element)) }
    return name
  }
  const find = (name) => {
    const element = names.get(name)?.deref()
    return element?.isConnected ? element : null
  }
  const short = (text, most = 120) => { const clean = (text ?? '').replace(/\s+/g, ' ').trim(); return clean.length > most ? `${clean.slice(0, most - 1)}…` : clean }
  const shows = (element) => {
    if (element.closest('[aria-hidden="true"], [inert]')) return false
    const style = getComputedStyle(element)
    if (style.display === 'contents') return true
    return style.visibility !== 'hidden' && style.display !== 'none' && +style.opacity > 0.02 && element.getClientRects().length > 0
  }
  const ROLES = { A: 'link', BUTTON: 'button', SELECT: 'choice', TEXTAREA: 'field', SUMMARY: 'button' }
  const roleOf = (element) => {
    const role = element.getAttribute('role')
    if (/^(button|link|checkbox|radio|switch|tab|menuitem|menuitemcheckbox|menuitemradio|option|combobox|textbox|searchbox|slider|spinbutton|treeitem)$/.test(role ?? '')) return role === 'textbox' || role === 'searchbox' || role === 'combobox' ? 'field' : role
    if (element.tagName === 'INPUT') return { checkbox: 'checkbox', radio: 'radio', submit: 'button', button: 'button', reset: 'button', image: 'button', range: 'slider', file: 'file' }[element.type] ?? (element.type === 'hidden' ? null : 'field')
    if (element.tagName === 'A') return element.hasAttribute('href') ? 'link' : null
    if (element.isContentEditable && !element.parentElement?.isContentEditable) return 'field'
    return ROLES[element.tagName] ?? (element.hasAttribute('onclick') || (element.tabIndex >= 0 && element.hasAttribute('tabindex') && !element.querySelector('a, button, input')) ? 'button' : null)
  }
  const labelOf = (element) => {
    const by = element.getAttribute('aria-labelledby')?.split(' ').map((id) => element.getRootNode().getElementById?.(id)?.textContent).filter(Boolean).join(' ')
    const typed = element.matches('input, textarea, select')
    return short(by || element.getAttribute('aria-label') || (typed ? [...(element.labels ?? [])].map((label) => label.textContent).join(' ') : '') || element.getAttribute('placeholder') || (typed ? (/submit|button|reset/.test(element.type) ? element.value : '') : element.innerText ?? element.textContent) || element.getAttribute('title') || element.querySelector?.('img[alt]')?.alt || element.getAttribute('name'))
  }
  const secret = (element) => element.matches('input[type="password"], input[autocomplete*="password"], input[autocomplete^="cc-"], input[autocomplete="one-time-code"]')
  const stateOf = (element) => {
    const out = []
    if (element.disabled || element.getAttribute('aria-disabled') === 'true') out.push('off')
    if (element.checked || element.getAttribute('aria-checked') === 'true') out.push('ticked')
    if (element.getAttribute('aria-expanded') === 'true') out.push('open')
    if (element.getAttribute('aria-selected') === 'true' || element.getAttribute('aria-current') === 'page') out.push('here')
    if (element === element.getRootNode().activeElement) out.push('has the cursor')
    return out.length ? ` (${out.join(', ')})` : ''
  }

  function read(most, from) {
    const lines = []
    let text = ''
    const flush = () => { const clean = short(text, 600); if (clean) lines.push(clean); text = '' }
    const walk = (node) => {
      if (node.nodeType === 3) { text += node.nodeValue; return }
      if (node.nodeType !== 1 || /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|SVG|HEAD)$/i.test(node.tagName)) return
      if (!shows(node)) return
      const role = roleOf(node)
      if (role) {
        flush()
        const label = labelOf(node)
        let line = `[${nameOf(node)}] ${role}${label ? ` "${label}"` : ''}`
        if (role === 'field' || role === 'slider') {
          const value = node.value ?? node.textContent
          if (secret(node)) line += ' (secret: only the person fills this in)'
          else if (value) line += ` = "${short(value)}"`
        } else if (role === 'choice') line += ` = "${short(node.selectedOptions[0]?.textContent)}" of ${[...node.options].slice(0, 12).map((option) => `"${short(option.textContent, 40)}"`).join(', ')}${node.options.length > 12 ? ` and ${node.options.length - 12} more` : ''}`
        else if (role === 'link') { const to = node.getAttribute('href'); if (!to.startsWith('javascript:')) line += ` to ${short(node.origin === location.origin ? node.pathname + node.search : node.href, 90)}` }
        lines.push(line + stateOf(node))
        return
      }
      if (/^H[1-6]$/.test(node.tagName)) { flush(); lines.push(`${'#'.repeat(+node.tagName[1])} ${short(node.innerText)}`); for (const link of node.querySelectorAll('a[href]')) walk(link); return }
      if (node.tagName === 'IMG') { if (node.alt) { flush(); lines.push(`picture "${short(node.alt)}"`) } return }
      if (node.tagName === 'IFRAME') {
        flush()
        let inside = null
        try { inside = node.contentDocument?.body } catch { /* another site */ }
        if (inside) walk(inside); else if (node.src) lines.push(`frame from ${new URL(node.src, location.href).host}`)
        return
      }
      const style = getComputedStyle(node).display
      const block = !style.startsWith('inline') && style !== 'contents'
      if (block) flush()
      if (node.tagName === 'LI') text += '- '
      for (const child of (node.shadowRoot ?? node).childNodes) walk(child)
      if (node.shadowRoot) for (const child of node.childNodes) if (child.assignedSlot) walk(child)
      if (block) flush(); else if (/^(TD|TH)$/.test(node.tagName)) text += ' | '
    }
    if (document.body) walk(document.body)
    flush()
    const all = lines.join('\n')
    const { scrollY, innerHeight } = window
    const high = document.documentElement.scrollHeight
    return { title: document.title, url: location.href, text: all.slice(from, from + most), left: Math.max(0, all.length - from - most), scroll: high > innerHeight + 4 ? Math.round(((scrollY + innerHeight) / high) * 100) : 100 }
  }

  /** Where to press, or why that would not work. */
  function aim(name) {
    const element = find(name)
    if (!element) return { why: `${name} is not on the page any more. Read the page again.` }
    element.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' })
    const box = [...element.getClientRects()].find(({ width, height }) => width > 1 && height > 1)
    if (!box) return { why: `${name} cannot be seen` }
    let x = box.left + box.width / 2
    let y = box.top + box.height / 2
    let top = element.getRootNode().elementFromPoint?.(x, y)
    if (top && !element.contains(top) && !top.contains(element) && !top.closest('label')?.control?.isSameNode(element)) return { why: `${name} is covered by "${short(top.innerText || top.getAttribute('aria-label') || top.tagName.toLowerCase(), 60)}". Close that first.` }
    if (element.disabled) return { why: `${name} is switched off` }
    // Inside a frame of the same site, places count from the frame.
    for (let view = element.ownerDocument.defaultView; view !== window && view.frameElement; view = view.parent) { const frame = view.frameElement.getBoundingClientRect(); x += frame.left; y += frame.top }
    return { x, y }
  }

  /** Gets a field ready to be typed into. */
  function ready(name) {
    const element = find(name)
    if (!element) return { why: `${name} is not on the page any more. Read the page again.` }
    if (secret(element)) return { why: 'That is a secret. Ask the person to take over in the browser and fill it in themselves.' }
    if (!element.matches('input, textarea') && !element.isContentEditable) return { why: `${name} is not a field` }
    if (element.disabled || element.readOnly) return { why: `${name} is switched off` }
    element.scrollIntoView({ block: 'center', behavior: 'instant' })
    element.focus()
    if (element.select && !/^(date|time|month|week|datetime-local|color|range|number|email)$/.test(element.type)) element.select()
    else if (element.isContentEditable) getSelection().selectAllChildren(element)
    else if (element.value) put(element, '')
    const box = element.getBoundingClientRect()
    return { x: box.left + Math.min(box.width / 2, 60), y: box.top + box.height / 2, sets: /^(date|time|month|week|datetime-local|color|range)$/.test(element.type) }
  }
  const put = (element, value) => {
    const type = element.tagName === 'SELECT' ? HTMLSelectElement : element.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement
    Object.getOwnPropertyDescriptor(type.prototype, 'value').set.call(element, value)
    element.dispatchEvent(new Event('input', { bubbles: true }))
    element.dispatchEvent(new Event('change', { bubbles: true }))
  }
  function choose(name, wanted) {
    const element = find(name)
    if (!element) return { why: `${name} is not on the page any more. Read the page again.` }
    if (element.tagName !== 'SELECT') return { why: `${name} is not a choice. Press it instead.` }
    const option = [...element.options].find((each) => short(each.textContent) === wanted) ?? [...element.options].find((each) => each.value === wanted || short(each.textContent).toLowerCase().includes(wanted.toLowerCase()))
    if (!option) return { why: `${name} has no "${wanted}"` }
    put(element, option.value)
    return {}
  }
  const set = (name, value) => { put(find(name), value); return {} }

  /**
   * Waits until nothing has changed for a moment. A page that never comes to rest is let go after `most`.
   * Says whether it came to rest.
   */
  const quiet = (still, most) => new Promise((resolve) => {
    let timer
    const end = (rests) => { watch.disconnect(); clearTimeout(limit); clearTimeout(timer); resolve(rests) }
    const again = () => { clearTimeout(timer); timer = setTimeout(end, still, true) }
    const watch = new MutationObserver(again)
    const limit = setTimeout(end, most, false)
    watch.observe(document, { childList: true, subtree: true, attributes: true, characterData: true })
    again()
  })
  /** Waits for words. The page says when it changes, so nobody has to ask again and again. */
  const until = (text, most) => new Promise((resolve) => {
    if (has(text)) { resolve(true); return }
    let looks = 0
    const end = (there) => { watch.disconnect(); clearTimeout(limit); clearTimeout(looks); resolve(there) }
    const look = () => { looks = 0; if (has(text)) end(true) }
    const watch = new MutationObserver(() => { looks ||= setTimeout(look, 30) })
    const limit = setTimeout(() => end(has(text)), most)
    watch.observe(document, { childList: true, subtree: true, attributes: true, characterData: true })
  })
  const has = (text) => document.body?.innerText.toLowerCase().includes(text.toLowerCase()) ?? false
  const scroll = (how) => { const by = innerHeight * 0.85; if (how === 'top') scrollTo(0, 0); else if (how === 'bottom') scrollTo(0, document.documentElement.scrollHeight); else scrollBy(0, how === 'up' ? -by : by); return {} }
  return { read, aim, ready, choose, set, quiet, until, scroll }
})()
