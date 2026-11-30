// Display helpers for the SRS UI plus a client-side preview of the next SM-2 interval.
// The server owns the real scheduling; this only labels the rating buttons.
import type { CardProgress, Rating } from '~/types/api'

export function boxLabel(box: number): string {
  return `Hộp ${box}`
}

/** "10 phút" for a lapse, otherwise "{n} ngày". */
export function intervalLabel(days: number, rating: Rating): string {
  return rating === 'again' ? '10 phút' : `${days} ngày`
}

type Scheduling = Pick<CardProgress, 'ease_factor' | 'interval_days' | 'repetitions'>

/** The interval in days the server will assign after `rating` (0 for a lapse). */
export function nextIntervalDays(progress: Scheduling | undefined, rating: Rating): number {
  if (rating === 'again') return 0
  const base = progress ?? { ease_factor: 2.5, interval_days: 0, repetitions: 0 }
  const diff = 5 - (rating === 'hard' ? 3 : rating === 'good' ? 4 : 5)
  const ease = Math.max(1.3, base.ease_factor + (0.1 - diff * (0.08 + diff * 0.02)))
  const baseInterval = base.repetitions === 0 ? 1 : base.repetitions === 1 ? 6 : Math.round(base.interval_days * ease)
  if (rating === 'hard') return Math.max(1, Math.round(baseInterval * 0.8))
  if (rating === 'easy') return Math.max(1, Math.round(baseInterval * 1.3))
  return baseInterval
}

export const BOXES = [1, 2, 3, 4, 5] as const
