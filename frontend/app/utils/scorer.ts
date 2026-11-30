// Client-side port of the answer checks, used only for instant feedback in practice mode and the
// review page. The score that is stored always comes from the server.
import type { Answer, QuestionType } from '~/types/api'

export type UserAnswer = Answer | undefined | null

export interface Scorable {
  question_type?: QuestionType
  choices?: string[] | null
  answer: Answer
}

/** Trim, collapse inner whitespace and lowercase, for text answers. */
export function normalizeTextAnswer(val: string): string {
  return val.trim().replace(/\s+/g, ' ').toLowerCase()
}

export function isQuestionAttempted(userAnswer: UserAnswer): boolean {
  if (userAnswer === undefined || userAnswer === null) return false
  if (typeof userAnswer === 'string') return userAnswer.trim().length > 0
  return userAnswer.some(item => item.trim().length > 0)
}

export function isQuestionCorrect(question: Scorable, userAnswer: UserAnswer): boolean {
  if (!isQuestionAttempted(userAnswer)) return false

  const isChoiceBased = Boolean(question.choices && question.choices.length > 0)
    && question.question_type !== 'fill_in_blank'

  if (!isChoiceBased) {
    const userText = typeof userAnswer === 'string'
      ? userAnswer
      : Array.isArray(userAnswer) && userAnswer.length === 1 ? userAnswer[0]! : null
    if (userText === null) return false
    const normalizedUser = normalizeTextAnswer(userText)
    if (normalizedUser.length === 0) return false
    const accepted = Array.isArray(question.answer) ? question.answer : [question.answer]
    return accepted.some(variant => normalizeTextAnswer(variant) === normalizedUser)
  }

  if (Array.isArray(question.answer)) {
    const expected = new Set(question.answer)
    const actual = new Set(Array.isArray(userAnswer) ? userAnswer : [userAnswer as string])
    return expected.size === actual.size && [...expected].every(e => actual.has(e))
  }
  return userAnswer === question.answer
}
