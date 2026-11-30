/** 75 -> "01:15"; 3725 -> "1:02:05". */
export function formatClock(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  const mm = String(m).padStart(2, '0')
  const ss = String(sec).padStart(2, '0')
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`
}

/** An answer as readable text: arrays are joined with " · ". */
export function answerText(answer: string | string[] | undefined | null): string {
  if (answer === undefined || answer === null) return ''
  return Array.isArray(answer) ? answer.join(' · ') : answer
}

/** Mirrors the backend UNLOCK_PRICE_VND constant. */
export const UNLOCK_PRICE_LABEL = '10.000 ₫'
