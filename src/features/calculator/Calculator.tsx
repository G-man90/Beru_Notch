import { useEffect, useRef, useState } from 'react'
import { calculate } from './calculate'

const keys = [
  { key: 'clear', label: 'AC', title: 'Clear' },
  { key: '(', label: '(' },
  { key: ')', label: ')' },
  { key: 'backspace', label: '⌫', title: 'Backspace' },
  { key: '7', label: '7' }, { key: '8', label: '8' }, { key: '9', label: '9' }, { key: '/', label: '÷', title: 'Divide' },
  { key: '4', label: '4' }, { key: '5', label: '5' }, { key: '6', label: '6' }, { key: '*', label: '×', title: 'Multiply' },
  { key: '1', label: '1' }, { key: '2', label: '2' }, { key: '3', label: '3' }, { key: '-', label: '−', title: 'Subtract' },
  { key: '0', label: '0' }, { key: '.', label: '.', title: 'Decimal point' },
  { key: '%', label: '%', title: 'Percent' }, { key: '+', label: '+', title: 'Add' },
]

const show = (text: string) => text.replaceAll('*', '×').replaceAll('/', '÷').replaceAll('-', '−')

export function Calculator({ active }: { active: boolean }) {
  const [expression, setExpression] = useState('')
  const [previous, setPrevious] = useState('')
  const [error, setError] = useState('')
  const [evaluated, setEvaluated] = useState(false)
  const display = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (active && !document.activeElement?.closest('.page-dots')) display.current?.focus({ preventScroll: true })
  }, [active])

  function press(key: string) {
    setError('')
    if (key === 'clear') {
      setExpression('')
      setPrevious('')
      setEvaluated(false)
    } else if (key === 'backspace') {
      setExpression((value) => value.slice(0, -1))
      setEvaluated(false)
    } else if (key === '=') {
      if (!expression) return
      try {
        const result = calculate(expression)
        setPrevious(expression + ' =')
        setExpression(result)
        setEvaluated(true)
      } catch (error) {
        setError(error instanceof Error ? error.message : 'Could not calculate.')
      }
    } else {
      const startsNew = evaluated && /^[0-9.(]$/.test(key)
      const next = (startsNew ? '' : expression) + key
      if (next.length <= 120) setExpression(next)
      if (startsNew) setPrevious('')
      setEvaluated(false)
    }
  }

  return (
    <section hidden={!active} className="calculator-page" aria-label="Calculator"
      onKeyDown={(event) => {
        if (event.altKey || event.ctrlKey || event.metaKey) return
        const { key } = event
        if (event.target instanceof HTMLButtonElement && (key === 'Enter' || key === ' ')) return
        const action = key === 'Enter' || key === '=' ? '='
          : key === 'Backspace' ? 'backspace'
            : key === 'Delete' ? 'clear' : /^[0-9.+*/%()\-]$/.test(key) ? key : null
        if (action) { event.preventDefault(); press(action) }
      }}
      onPaste={(event) => {
        const input = event.clipboardData.getData('text').trim()
        if (input.length <= 120 && /^[0-9.+*/%()×÷−eE\-\s]+$/.test(input)) {
          event.preventDefault()
          setExpression(input.replace(/\s/g, '').replaceAll('×', '*').replaceAll('÷', '/').replaceAll('−', '-'))
          setPrevious('')
          setError('')
          setEvaluated(false)
        }
      }}>
      <div className="calculator-inner">
        <div className="calculator-header"><h1>Calculator</h1></div>
        <div className="calculator-display" ref={display} tabIndex={0} aria-label="Calculator expression">
          {previous && <div className="calculator-previous">{show(previous)}</div>}
          <output aria-live="polite">{show(expression) || '0'}</output>
          {error && <div className="calculator-error" role="alert">{error}</div>}
        </div>
        <div className="calculator-keys">
          {keys.map(({ key, label, title }) => (
            <button type="button" key={key} aria-label={title} className={'*/-+%'.includes(key) ? 'operator' : undefined}
              onClick={() => press(key)}>{label}</button>
          ))}
          <button type="button" className="calculator-equals" onClick={() => press('=')} aria-label="Equals">=</button>
        </div>
      </div>
    </section>
  )
}
