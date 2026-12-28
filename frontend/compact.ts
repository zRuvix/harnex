/** The style sheets are written in the sizes of a phone, with room for a finger. This makes everything
    smaller where there is a mouse: `--u` in `app.css` is for sizes and `--t` for text, and both are 1 on
    a phone. It works while the app is built, so that the sheets themselves stay easy to read. */
import type { Plugin } from 'postcss'

const SIZES = /^(width|height|min-width|min-height|flex|flex-basis|gap|row-gap|column-gap|inset|top|right|bottom|left|padding.*|margin.*|grid|grid-template.*|grid-auto-.*|scroll-margin|--side)$/
/** Drawn dot by dot, or placed by the camera of the canvas. */
const LEFT = /\.(nine|cells|dot|live|news|aura)\b/

export const compact = (): Plugin => ({
  postcssPlugin: 'compact',
  Declaration(each) {
    const rule = each.parent
    if (rule?.type !== 'rule' || !('selector' in rule) || LEFT.test(String(rule.selector)) || each.value.includes('var(--u)') || each.value.includes('var(--t)')) return
    if (each.source?.input.file?.endsWith('canvas.css')) return
    if (each.prop === 'font-size' || each.prop === 'font') each.value = each.value.replace(/(\d*\.?\d+)px/g, 'calc($1px * var(--t))')
    // Up to three pixels it is a line or a hair, and those stay sharp.
    else if (SIZES.test(each.prop)) each.value = each.value.replace(/(?<![\w.#-])(-?\d*\.?\d+)px/g, (all, size) => (Math.abs(Number(size)) > 3 ? `calc(${size}px * var(--u))` : all))
  },
})
