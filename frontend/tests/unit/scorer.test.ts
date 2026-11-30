import { describe, expect, it } from 'vitest'
import { isQuestionAttempted, isQuestionCorrect, normalizeTextAnswer } from '../../app/utils/scorer'

const single = { question_type: 'single' as const, choices: ['3', '4', '5'], answer: '4' }
const multi = { question_type: 'multiple' as const, choices: ['2', '3', '4', '6'], answer: ['2', '3'] }

describe('normalizeTextAnswer', () => {
  it('trims, collapses whitespace and lowercases', () => {
    expect(normalizeTextAnswer('  Hello   WORLD \t\n ')).toBe('hello world')
    expect(normalizeTextAnswer('Tokyo')).toBe('tokyo')
    expect(normalizeTextAnswer('   ')).toBe('')
  })
})

describe('isQuestionAttempted', () => {
  it('is false for empty values', () => {
    for (const v of [undefined, null, '', [], '   ', '\t\n  ', ['   '], [' ', '\t\n']]) {
      expect(isQuestionAttempted(v)).toBe(false)
    }
  })
  it('is true when something non-blank is there', () => {
    for (const v of ['4', ['2'], ['2', '3'], ['   ', 'a']]) {
      expect(isQuestionAttempted(v)).toBe(true)
    }
  })
})

describe('isQuestionCorrect', () => {
  it('checks single choice exactly', () => {
    expect(isQuestionCorrect(single, '4')).toBe(true)
    expect(isQuestionCorrect(single, '3')).toBe(false)
    expect(isQuestionCorrect(single, undefined)).toBe(false)
    expect(isQuestionCorrect(single, null)).toBe(false)
    expect(isQuestionCorrect(single, '')).toBe(false)
    expect(isQuestionCorrect(single, ' 4 ')).toBe(false)
  })

  it('compares multiple choice as sets', () => {
    expect(isQuestionCorrect(multi, ['2', '3'])).toBe(true)
    expect(isQuestionCorrect(multi, ['3', '2'])).toBe(true)
    for (const wrong of [['2'], ['2', '3', '4'], ['2', '4'], ['2', '2'], [], undefined, null]) {
      expect(isQuestionCorrect(multi, wrong)).toBe(false)
    }
  })

  it('keeps choice answers case-sensitive', () => {
    const tokyo = { question_type: 'single' as const, choices: ['Tokyo', 'Osaka'], answer: 'Tokyo' }
    expect(isQuestionCorrect(tokyo, 'Tokyo')).toBe(true)
    expect(isQuestionCorrect(tokyo, 'tokyo')).toBe(false)
    expect(isQuestionCorrect(tokyo, '  Tokyo  ')).toBe(false)
  })

  it('normalises text answers for fill-in-the-blank and choice-less questions', () => {
    const fill = { question_type: 'fill_in_blank' as const, answer: 'New York' }
    expect(isQuestionCorrect(fill, '  new   YORK ')).toBe(true)
    expect(isQuestionCorrect(fill, 'NEW\t\nYORK')).toBe(true)
    expect(isQuestionCorrect(fill, ['  new   york  '])).toBe(true)
    expect(isQuestionCorrect(fill, 'Los Angeles')).toBe(false)
    expect(isQuestionCorrect(fill, '   ')).toBe(false)
    expect(isQuestionCorrect(fill, ['New York', 'NYC'])).toBe(false)

    const bare = { question_type: 'single' as const, choices: [], answer: 'H2O' }
    expect(isQuestionCorrect(bare, ' h2o ')).toBe(true)
    expect(isQuestionCorrect(bare, 'CO2')).toBe(false)
  })

  it('accepts any variant of a fill-in answer, even when choices exist', () => {
    const variants = { question_type: 'fill_in_blank' as const, choices: ['Paris', 'Lyon'], answer: ['Paris', 'City of Light'] }
    expect(isQuestionCorrect(variants, 'paris')).toBe(true)
    expect(isQuestionCorrect(variants, '  city   of   LIGHT ')).toBe(true)
    expect(isQuestionCorrect(variants, 'Lyon')).toBe(false)
    expect(isQuestionCorrect(variants, '   ')).toBe(false)
  })
})
