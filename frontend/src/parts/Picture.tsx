import { go } from '../desk'
import { Icon, type IconName } from '../icons'
import { useStore, type SharedFile } from '../store'

export const isPicture = ({ mime }: Pick<SharedFile, 'mime'>) => /^image\/(png|jpeg|webp|gif)$/.test(mime)
export const kindOf = (mime: string): IconName => (mime.startsWith('image/') ? 'picture' : /json|javascript|html|xml|x-/.test(mime) ? 'code' : 'file')
export const sizeOf = (bytes: number) => (bytes < 1000 ? `${bytes} bytes` : bytes < 1_000_000 ? `${Math.round(bytes / 1000)} KB` : `${(bytes / 1_000_000).toFixed(1)} MB`)

/** Something one gave to another, in the middle of the talk. */
export function Shared({ id, name, mime }: { id: number; name: string; mime: string }) {
  const file = useStore((state) => state.files.find((each) => each.id === id))
  if (!file) return <span className="gave gave-gone"><Icon name={kindOf(mime)} size={17} />{name}, no longer there</span>
  return (
    <button type="button" className="gave" data-picture={isPicture(file)} title="Open it" onClick={() => void go('shared', { file: id })}>
      {isPicture(file) ? <img src={file.src} alt={file.note || name} width={file.w} height={file.h} loading="lazy" draggable={false} /> : <Icon name={kindOf(mime)} size={19} />}
      <span>{name}</span>
    </button>
  )
}
