import { smooth } from './groove'

/** BERU splits in two and the two run back together. The closed notch has its own copy in face.rs. */
export const splitTime = 2300

const SNAP = .3
const HIT = .76

const clamp = (value: number) => Math.max(0, Math.min(1, value))
const mix = (from: number, to: number, t: number) => from + (to - from) * t
const pulse = (t: number, start: number, end: number) => t < start || t > end ? 0 : Math.sin((t - start) / (end - start) * Math.PI)

/** The two heads at time `t` (0 to 1), in the face's own units. `far` is how far apart they get. */
function halves(t: number, amount: number, far: number) {
  const part = (start: number, end: number) => clamp((t - start) / (end - start))
  let gap = 0
  if (t >= .56) gap = far * 1.07 * (1 - part(.56, HIT) ** 1.7)
  else if (t >= SNAP) {
    const u = part(SNAP, .47)
    gap = mix(54, far, 1 - Math.exp(-5 * u) * Math.cos(u * 9)) + far * .07 * smooth(part(.49, .56))
  } else if (t >= .09) gap = 54 * part(.09, SNAP) ** 1.5

  const wind = pulse(t, 0, .14)
  const pull = t < SNAP ? smooth(part(.09, SNAP)) : 0
  const spring = part(SNAP, .56)
  const jelly = t > SNAP && t < .56 ? Math.exp(-7 * spring) * Math.cos(spring * 22) : 0
  const after = part(HIT, 1)
  const bonk = t > HIT ? Math.exp(-4.5 * after) * Math.cos(after * 21) : 0
  const running = t > .56 && t < HIT
  const run = Number(running)
  const lean = t < .56 ? 9 * smooth(part(.49, .56)) : 0
  const stride = part(.56, HIT) * Math.PI * 9
  const size = mix(1, .84, smooth(gap / 40))
  const open = t > HIT ? mix(.12, 1, smooth(part(HIT + .05, HIT + .13)))
    : t > SNAP && t < .45 ? 1.42
      : running ? .72 : 1 - pulse(t, .45, .485) * .94 + pull * .12

  const heads = [-1, 1].map((side) => ({
    x: side * gap / 2,
    y: -(Math.abs(Math.sin(stride + (side > 0 ? .9 : 0))) * 7 * run + pulse(t, SNAP, .4) * 9) * amount,
    turn: side * (lean - run * 13 + pull * 5) * Math.min(amount, 1.25),
    wide: size * (1 + (wind * .13 + pull * .16 - jelly * .17 - bonk * .2) * amount),
    tall: size * (1 - (wind * .16 + pull * .17 - jelly * .2 - bonk * .24) * amount),
    look: gap > 4 ? -side * 3.2 * smooth(part(.36, .41)) : 0,
    step: stride + (side > 0 ? 1.3 : 0),
  }))
  // The strand between them thins until it snaps.
  const joined = gap > 1 && (t < SNAP || t > HIT - .012)
  const neck = joined ? mix(1.2, 17, t < SNAP ? 1 - smooth(part(.15, SNAP)) : 1) : 0
  return { heads, gap, neck, open, running, inner: smooth((gap - 11) / 13) }
}

const make = (name: string, look: string) => {
  const node = document.createElementNS('http://www.w3.org/2000/svg', name)
  node.setAttribute('class', look)
  return node
}

type Twins = { group: SVGElement; strand: SVGElement; heads: { feet: SVGElement[]; head: SVGElement; eyes: SVGElement; each: SVGElement[] }[]; room: number }
const twins = new WeakMap<SVGSVGElement, Twins>()

/** Copies BERU's own head and eyes, so the twins keep the chosen icon colors. */
function build(svg: SVGSVGElement): Twins {
  const face = svg.querySelector('g')!
  const group = make('g', 'split')
  const strand = make('path', 'strand')
  strand.setAttribute('fill', face.querySelector('.face')!.getAttribute('fill')!)
  const heads = [0, 1].map(() => {
    const head = make('g', 'half')
    head.append(face.querySelector('.face')!.cloneNode())
    const eyes = make('g', 'half')
    const each = [...face.querySelectorAll('.eyes')].map((eye) => eye.cloneNode() as SVGElement)
    eyes.append(...each)
    const feet = [0, 1].map(() => {
      const foot = make('ellipse', 'foot')
      foot.setAttribute('rx', '4.6')
      foot.setAttribute('ry', '3.4')
      return foot
    })
    return { feet, head, eyes, each }
  })
  group.append(strand, ...heads.flatMap(({ feet, head }) => [...feet, head]), ...heads.map(({ eyes }) => eyes))
  svg.append(group)
  // How many of the face's 46 units fit across the space around it.
  const room = svg.parentElement!.clientWidth / (svg.clientWidth || 1) * 46
  return { group, strand, heads, room }
}

export function endSplit(svg: SVGSVGElement) {
  const made = twins.get(svg)
  if (!made) return
  twins.delete(svg)
  made.group.remove()
  svg.removeAttribute('data-split')
  svg.closest('.notch-head')?.removeAttribute('data-split')
}

/** Draws the twins in place of the face. `resting` is where the face is without them. */
export function drawSplit(svg: SVGSVGElement, t: number, amount: number, resting: { x: number; y: number; turn: number; lookX: number; lookY: number }) {
  let made = twins.get(svg)
  if (!made) {
    made = build(svg)
    twins.set(svg, made)
    svg.setAttribute('data-split', '')
  }
  const { group, strand, heads: nodes, room } = made
  // In the top bar one twin stays near home and the other runs out over the title.
  const bar = svg.closest('.notch-head')
  const { heads, gap, neck, open, running, inner } = halves(t, amount, bar ? 150 : 82)
  bar?.toggleAttribute('data-split', t > .05 && t < .8)
  const drift = bar ? gap * .4 : 0
  const zoom = bar ? 1 : mix(1, Math.min(1, room / 136), smooth(gap / 54))
  // The dance or the nap that was going on eases out, and back in at the end.
  const calm = smooth(t / .09) * (1 - smooth((t - .9) / .1))
  const keep = 1 - calm
  group.setAttribute('transform',
    `translate(${32 + drift + resting.x * keep} ${50 + resting.y * keep}) rotate(${resting.turn * keep}) scale(${zoom}) translate(0 -50)`)

  const [a, b] = heads
  strand.setAttribute('d', neck
    ? `M${a.x} 33Q0 ${41.5 - neck / 2 + (8.5 - neck / 2) * .9} ${b.x} 33V50Q0 ${41.5 + neck / 2 - (8.5 - neck / 2) * .9} ${a.x} 50Z` : '')
  heads.forEach((half, index) => {
    const { feet, head, eyes, each } = nodes[index]
    const place = `translate(${half.x} ${50 + half.y}) rotate(${half.turn}) scale(${half.wide} ${half.tall}) translate(-32 -50)`
    head.setAttribute('transform', place)
    eyes.setAttribute('transform', place)
    each.forEach((eye, right) => {
      const out = right === index ? 1 : inner
      const middle = right ? 40 : 24
      eye.setAttribute('visibility', out < .02 ? 'hidden' : 'inherit')
      eye.setAttribute('transform',
        `translate(${middle + half.look + resting.lookX * keep} ${39 + resting.lookY * keep}) scale(${out} ${Math.max(.06, open * out)}) translate(${-middle} -39)`)
    })
    feet.forEach((foot, right) => {
      foot.setAttribute('visibility', running ? 'inherit' : 'hidden')
      const phase = half.step * 1.6 + right * Math.PI
      foot.setAttribute('cx', String(half.x + (right ? 6 : -6) + Math.cos(phase) * 6))
      foot.setAttribute('cy', String(53 + half.y * .55 - Math.max(0, Math.sin(phase)) * 4))
    })
  })
}
