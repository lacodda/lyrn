import { useEffect, type HTMLAttributes, type ReactNode } from 'react'
import { cn } from 'dowel-ui'

/*
 * What the window shows while the application is opening.
 *
 * A desktop product has a second or two between the window appearing and
 * the first screen being ready - a workspace to open, a database to migrate,
 * a plugin to start - and a blank window for that long reads as a crash. So
 * the window shows the product instead: the mark, the name, the promise, the
 * version, and a bar that sweeps until there is something to draw.
 *
 * It is the second half of a picture, and the first half is not React. The
 * page paints the same thing in inline CSS before the bundle arrives, so
 * that the window is never blank at all: `splashPage()` of `dowel-ui/vite`
 * writes it, from the words this component is given. On the first render this
 * takes over from it, pixel for pixel, and takes it off the page.
 *
 * Two lines only the application can say, some of the time: what it is doing,
 * in the person's language, and one thing worth knowing. An empty string holds
 * a line's place for them, so that words arriving a moment later move nothing.
 *
 * It is a status region, not a dialog: the reader is told what is happening
 * and cannot act on it. The sweep's keyframes are the theme's: a `<style>`
 * rendered here is refused under a desktop window's Content-Security-Policy,
 * and the bar would sit off the end of its track. Under reduced motion the
 * theme stops every animation dead, which would leave it parked there too - so
 * the bar is drawn full and still instead.
 */

export interface SplashProps extends Omit<HTMLAttributes<HTMLDivElement>, 'children'> {
  /** The product's mark, drawn at 56px. */
  mark?: ReactNode
  /** The product's name. */
  name: string
  /** The line under the name. */
  tagline?: string
  /** The version, drawn in the mono face; the `v` is the product's to add. */
  version?: string
  /** What the application is doing right now. An empty string holds the
   * line's place for words that come later. */
  status?: string
  /** One thing worth knowing while it does it. An empty string holds its
   * place. */
  tip?: string
  /** Whether the bar is sweeping. Still and full when the application is
   * waiting on something that has no progress, such as a person. */
  busy?: boolean
}

/** The sweep. The class names the theme's keyframes in full: Tailwind finds its
 * classes by scanning the source text, and a class assembled from a template is
 * one it never sees - the bar rendered with the right class name and no CSS
 * behind it, and the stand showed an empty track. */
const SWEEPING = 'animate-[dowel-splash-sweep_1.1s_ease-in-out_infinite]'

/** A line with nothing in it yet: as tall as one with words. */
const HELD = '\u00a0'

export function Splash({
  mark,
  name,
  tagline,
  version,
  status,
  tip,
  busy = true,
  className,
  ...props
}: SplashProps) {
  // The page's half, which this one is now drawn over. Left in place it would
  // lie under the whole application, and over it once this is gone.
  useEffect(() => {
    document.getElementById('splash')?.remove()
  }, [])

  return (
    <div
      role="status"
      aria-live="polite"
      className={cn(
        'fixed inset-0 flex flex-col items-center justify-center gap-2.5 bg-bg px-6 text-center text-text select-none',
        className,
      )}
      {...props}
    >
      {mark ? <div className="mb-1.5 size-14 shrink-0 [&>svg:not([class*=size-])]:size-full">{mark}</div> : null}
      <div className="text-2xl font-semibold tracking-[0.02em]">{name}</div>
      {tagline ? <div className="text-base text-dim">{tagline}</div> : null}
      {version ? <div className="mt-1.5 font-mono text-xs text-faint">{version}</div> : null}
      <div className="relative mt-4 h-0.5 w-40 shrink-0 overflow-hidden rounded-full bg-line forced-edge">
        <div
          data-sweep={busy ? 'on' : 'off'}
          className={cn(
            'absolute top-0 h-full rounded-full bg-accent forced-fill',
            busy
              ? cn(
                  '-left-2/5 w-2/5',
                  SWEEPING,
                  'motion-reduce:left-0 motion-reduce:w-full motion-reduce:animate-none',
                )
              : 'left-0 w-full',
          )}
        />
      </div>
      {status === undefined ? null : <p className="mt-3 text-sm text-dim">{status || HELD}</p>}
      {tip === undefined ? null : <p className="text-xs text-faint">{tip || HELD}</p>}
    </div>
  )
}
