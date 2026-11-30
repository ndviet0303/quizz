import { describe, expect, it } from 'vitest'
import { boxLabel, intervalLabel, nextIntervalDays } from '../../app/utils/leitner'

describe('labels', () => {
  it('names boxes', () => {
    expect(boxLabel(1)).toBe('Hộp 1')
    expect(boxLabel(5)).toBe('Hộp 5')
  })

  it('labels intervals', () => {
    expect(intervalLabel(0, 'again')).toBe('10 phút')
    expect(intervalLabel(1, 'good')).toBe('1 ngày')
    expect(intervalLabel(15, 'easy')).toBe('15 ngày')
  })
})

describe('nextIntervalDays (mirrors the server SM-2)', () => {
  it('walks 1 -> 6 -> ease-scaled for good ratings', () => {
    expect(nextIntervalDays(undefined, 'good')).toBe(1)
    expect(nextIntervalDays({ ease_factor: 2.5, interval_days: 1, repetitions: 1 }, 'good')).toBe(6)
    expect(nextIntervalDays({ ease_factor: 2.5, interval_days: 6, repetitions: 2 }, 'good')).toBe(15)
  })

  it('scales hard down and easy up, never below one day', () => {
    expect(nextIntervalDays(undefined, 'hard')).toBe(1)
    expect(nextIntervalDays({ ease_factor: 2.36, interval_days: 1, repetitions: 1 }, 'hard')).toBe(5)
    expect(nextIntervalDays({ ease_factor: 2.5, interval_days: 1, repetitions: 1 }, 'easy')).toBe(8)
    expect(nextIntervalDays({ ease_factor: 2.7, interval_days: 8, repetitions: 2 }, 'easy')).toBe(29)
  })

  it('resets on again', () => {
    expect(nextIntervalDays({ ease_factor: 2.6, interval_days: 15, repetitions: 3 }, 'again')).toBe(0)
  })
})
