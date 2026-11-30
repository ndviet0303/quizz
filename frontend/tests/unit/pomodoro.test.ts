import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

async function fresh() {
  vi.resetModules()
  return await import('../../app/composables/usePomodoro')
}

const clock = (s: number) => `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`

describe('usePomodoro', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    localStorage.clear()
    document.title = 'Exam Studio'
  })
  afterEach(() => vi.useRealTimers())

  it('starts a 25:00 focus phase and counts down', async () => {
    const { usePomodoro } = await fresh()
    const p = usePomodoro()
    expect(p.phase.value).toBe('idle')
    p.start()
    expect(clock(p.remainingSeconds.value)).toBe('25:00')
    vi.advanceTimersByTime(1000)
    expect(clock(p.remainingSeconds.value)).toBe('24:59')
  })

  it('switches to a 05:00 break after 25 minutes and prefixes the tab title', async () => {
    const { usePomodoro } = await fresh()
    const p = usePomodoro()
    p.start()
    vi.advanceTimersByTime(25 * 60_000)
    expect(p.phase.value).toBe('break')
    expect(clock(p.remainingSeconds.value)).toBe('05:00')
    expect(document.title).toBe('(Nghỉ) Exam Studio')
    vi.advanceTimersByTime(5 * 60_000)
    expect(p.phase.value).toBe('focus')
    expect(document.title).toBe('Exam Studio')
  })

  it('pauses with the remaining time and resumes from it', async () => {
    const { usePomodoro } = await fresh()
    const p = usePomodoro()
    p.start()
    vi.advanceTimersByTime(60_000)
    p.pause()
    vi.advanceTimersByTime(10 * 60_000)
    expect(clock(p.remainingSeconds.value)).toBe('24:00')
    p.start()
    expect(clock(p.remainingSeconds.value)).toBe('24:00')
  })

  it('reset clears storage', async () => {
    const { usePomodoro, POMODORO_KEY } = await fresh()
    const p = usePomodoro()
    p.start()
    expect(localStorage.getItem(POMODORO_KEY)).not.toBeNull()
    p.reset()
    expect(localStorage.getItem(POMODORO_KEY)).toBeNull()
    expect(p.phase.value).toBe('idle')
  })

  it('restores a running timer after a reload', async () => {
    const first = await fresh()
    first.usePomodoro().start()
    vi.advanceTimersByTime(30_000)
    const second = await fresh()
    const p = second.usePomodoro()
    expect(p.running.value).toBe(true)
    expect(clock(p.remainingSeconds.value)).toBe('24:30')
  })
})
