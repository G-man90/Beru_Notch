import { useEffect, useState } from 'react'
import { ipc, type ClipboardAction, type ClipboardEntry } from '../../ipc'
import { useSnapshot } from '../../hooks/useSnapshot'
import { report } from '../../store/shell'
import { Icon } from '../../ui/Icon'

function Thumbnail({ id }: { id: string }) {
  const [image, setImage] = useState('')
  useEffect(() => {
    let active = true
    void ipc.clipboardThumbnail(id).then((url) => { if (active) setImage(url) }).catch(() => {})
    return () => { active = false }
  }, [id])
  return image ? <img src={image} alt="" /> : <Icon name="clipboard" size={14} />
}

export function Clipboard() {
  const [items, setItems] = useSnapshot<ClipboardEntry[]>(ipc.clipboard, ipc.onClipboard, [])
  const [copied, setCopied] = useState<string>()

  function apply(action: ClipboardAction) {
    void ipc.clipboardAction(action).then((next) => {
      setItems(next)
      if (action.type === 'copy') setCopied(action.id)
    }).catch(report)
  }

  return (
    <section className="module clipboard-module">
      <h2>Clipboard <span className="module-count">{items.length}/20</span>
        <button className="small-button" disabled={!items.some((item) => !item.pinned)} onClick={() => apply({ type: 'clear' })}>Clear unpinned</button>
      </h2>
      {!items.length && <p className="empty">Copied text and images appear here.</p>}
      <div className="clipboard-list">
        {items.map((item) => (
          <div className="clipboard-item" key={item.id}>
            <button className="clipboard-copy" title="Copy again" onClick={() => apply({ type: 'copy', id: item.id })}>
              {item.text === null ? <Thumbnail id={item.id} /> : <Icon name={item.pinned ? 'pin' : 'clipboard'} size={14} />}
              <span>{item.text ?? 'Clipboard image'}</span>
              {copied === item.id && <Icon name="check" size={14} />}
            </button>
            <button className="small-button" title={item.pinned ? 'Unpin item' : 'Pin item'} aria-label={item.pinned ? 'Unpin item' : 'Pin item'}
              onClick={() => apply({ type: 'pin', id: item.id })}>{item.pinned ? 'Unpin' : 'Pin'}</button>
          </div>
        ))}
      </div>
    </section>
  )
}
