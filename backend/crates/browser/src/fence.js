// Keeps a page's hands off the person's mouse. A page that asks for the pointer for itself, like most
// games do, would get the real one of this computer, even from a browser without a window, and the
// person could not move it any more. So it gets one that only the page believes in. This runs before
// anything of the page does.
(() => {
  const ask = Element.prototype.requestPointerLock
  if (!ask) return
  // Harnex wants to know, so that a person who plays can move without an end. See `Input::Look`.
  const hold = globalThis.harnexHolds
  delete globalThis.harnexHolds
  let held = null
  const say = (page, what) => setTimeout(() => page.dispatchEvent(new Event(what, { bubbles: true })), 0)
  const letGo = () => { if (!held) return; const page = held.ownerDocument; held = null; hold?.('no'); say(page, 'pointerlockchange') }
  const put = (at, name, how) => { try { Object.defineProperty(at, name, { configurable: true, enumerable: true, ...how }) } catch { /* It is fixed already. */ } }
  put(Element.prototype, 'requestPointerLock', { writable: true, value: function requestPointerLock() {
    if (!this.isConnected) { say(this.ownerDocument, 'pointerlockerror'); return Promise.reject(new DOMException('The element is not in the page', 'WrongDocumentError')) }
    if (held !== this) { held = this; hold?.('yes'); say(this.ownerDocument, 'pointerlockchange') }
    return Promise.resolve()
  } })
  put(Document.prototype, 'exitPointerLock', { writable: true, value: function exitPointerLock() { letGo() } })
  put(Document.prototype, 'pointerLockElement', { get() { return held?.isConnected && held.ownerDocument === this ? held : null } })
  addEventListener('keydown', (event) => { if (event.key === 'Escape') letGo() }, true)
})()
