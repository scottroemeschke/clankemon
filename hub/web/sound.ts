/** The sounds of a page: one plays at a time, and a second tap stops it. */

let player: HTMLAudioElement | undefined
let playing: HTMLElement | null = null

function stop(failed = false) {
  player?.pause()
  playing?.classList.remove('playing')
  playing?.classList.toggle('failed', failed)
  playing = null
}

export function playSound(button: HTMLElement) {
  const again = playing === button
  stop()
  if (again) return
  // One element for all of them, started inside the tap: a phone plays nothing else.
  if (!player) {
    player = new Audio()
    player.onended = () => stop()
    player.onerror = () => stop(true)
  }
  playing = button
  button.classList.remove('failed')
  button.classList.add('playing')
  player.src = button.dataset.sound ?? ''
  player.play().catch((error: Error) => {
    if (playing === button && error.name !== 'AbortError') stop(true)
  })
}
