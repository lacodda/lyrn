import type { InputHTMLAttributes, Ref } from 'react'
import { cn } from 'dowel-ui'

/*
 * Input.
 *
 * A single-line field. It is a plain `<input>` with the line's clothes on, so
 * everything a browser gives an input for free - autofill, spellcheck, the
 * right keyboard on a phone, `type="email"` validation - still works.
 *
 * The focus ring is the accent, two pixels where the border was one: a field
 * that only changes colour on focus is invisible to anyone who cannot
 * distinguish those two colours, and a change of weight is not a colour.
 *
 * It is drawn inside the box, over the border, and not outside it. A field
 * stands at the edge of something that clips more often than not - a
 * ScrollArea's viewport, a dialog's body, a panel with `overflow: hidden` -
 * and a ring drawn outside lost the side that touched it. kilna overrode the
 * offset for every field in its own stylesheet to get it back; the fields of
 * the set that draw their ring on a box around the input (NumberField,
 * PasswordField, TagInput, Combobox) draw it the same way.
 */
export const fieldClasses = cn(
  /* The box is `edge`, not a hairline: an empty field with no placeholder is
   * found by its box and nothing else, so its edge owes 3:1 (WCAG 1.4.11),
   * which `line` at 1.2:1 never paid. The pointer darkens it a step further. */
  'w-full rounded-md border border-edge bg-transparent px-2.5 py-1.5',
  /* 16px under a finger. iOS Safari zooms the page into any field whose
   * text is smaller when it takes the focus, and does not zoom back out - on
   * a sign-in screen that is the form at 130% with the password off the side
   * of the screen. Keyed to the pointer rather than the width: a phone on its
   * side is wider than `sm` and zooms all the same, and a narrow desktop
   * window has a mouse and wants the set's 12px. A different variant from a
   * size's own `text-xs` or `text-base`, so it survives every one of them.
   * `tests/entry-text.test.ts` holds every field in the set to it. */
  'text-sm pointer-coarse:text-lg text-text placeholder:text-faint',
  'transition-colors hover:border-faint',
  'focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent',
  // A field nobody can type in should look like one.
  'disabled:cursor-not-allowed disabled:opacity-50',
  // `aria-invalid` rather than a prop: the attribute is what a screen reader
  // reads, so making it the source of the colour keeps the two in step.
  'aria-invalid:border-bad aria-invalid:focus-visible:outline-bad',
)

export interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  /** React 19 passes `ref` as a plain prop; it is declared so callers can
   * reach the element to focus it or read its selection. */
  ref?: Ref<HTMLInputElement>
}

export function Input({ className, ref, ...props }: InputProps) {
  return <input ref={ref} className={cn(fieldClasses, 'h-control', className)} {...props} />
}
