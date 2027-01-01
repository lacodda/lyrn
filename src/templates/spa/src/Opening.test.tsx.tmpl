import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { Opening } from '@/Opening'

/** What is inside an element, however the file is laid out. */
const inside = (element: Element | null) => element?.innerHTML.replace(/>\s+</g, '><').trim()

// Changed here and not there, the window would jump as it opens. The second
// half of a failure is what belongs inside #root in index.html.
it('is the picture the page opens with', () => {
  const page = new DOMParser().parseFromString(readFileSync('index.html', 'utf8'), 'text/html')
  const drawn = document.createElement('div')
  drawn.innerHTML = renderToStaticMarkup(<Opening />)
  // React asks for the mark ahead of drawing it; the page is asking already.
  drawn.querySelector('link[rel="preload"]')?.remove()

  expect(inside(page.getElementById('root'))).toBe(inside(drawn))
})
