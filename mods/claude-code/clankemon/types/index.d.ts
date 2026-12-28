/** Some characters next to each other, and their color. Without one, it's the color of the terminal's own text. */
export type Piece = { text: string; color?: string }

export type Picture = {
  /** How long it stays. */
  ms: number
  rows: Piece[][]
}

/** Whoever is on your desktop, with the pictures of what it does now. */
export type Shown = {
  /** Empty for an egg. */
  name: string
  /** A few words that are only there for a moment, such as "Level 7!". They take the place of its name. */
  says: string
  does: string
  wide: number
  high: number
  /** Where its eyes are, so that a small terminal shows its face. */
  eyes: { row: number; column: number }
  pictures: Picture[]
}

declare module 'claude-code' {
  interface PluginState {
    clankemon: { shown: Shown | null }
  }
}
