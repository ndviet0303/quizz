// TypeScript mirrors of the API DTOs from the backend (design D4).

export interface User {
  id: string
  email: string
  display_name: string
  created_at: string
}

export interface SubjectSummary {
  id: string
  name: string
  slug: string
  bank_count: number
  created_at: string
}

export interface BankSummary {
  id: string
  subject_id: string
  title: string
  description: string | null
  version: string
  author: string | null
  question_count: number
  template_count: number
  updated_at: string
}

export type QuestionType = 'single' | 'multiple' | 'fill_in_blank'
export type Answer = string | string[]

export interface Question {
  id: string
  bank_id: string
  type: string
  question_type: QuestionType
  difficulty: string
  chapter: string | null
  question: string
  image_url: string | null
  choices: string[] | null
  answer: Answer
  explanation: string | null
  position: number
}

export interface ExamRule {
  type: string
  count: number
  chapter?: string | null
  difficulty?: string | null
}

export type Pricing = 'free' | 'freemium'

export interface Template {
  id: string
  bank_id: string
  name: string
  description: string | null
  mode: 'practice' | 'exam'
  time_limit_seconds: number | null
  shuffle_questions: boolean
  shuffle_answers: boolean
  rules: ExamRule[]
  is_public: boolean
  pricing: Pricing
  school: string | null
  published_at: string | null
  pool_count: number
}

export interface BankDetail {
  id: string
  subject_id: string
  subject_name: string
  title: string
  description: string | null
  version: string
  author: string | null
  templates: Template[]
  questions: Question[]
  created_at: string
  updated_at: string
}

export interface MistakeRow {
  question_id: string
  question: string
  chapter: string | null
  difficulty: string
  attempts: number
  wrong_count: number
  is_flagged: boolean
}

export interface SessionSummary {
  id: string
  bank_id: string
  bank_title: string | null
  template_name: string | null
  mode: 'practice' | 'exam'
  source: 'template' | 'mistake' | 'mix'
  status: 'in_progress' | 'completed'
  time_limit_seconds: number | null
  elapsed_seconds: number
  question_count: number
  attempted_count: number
  score: number | null
  correct_count: number
  wrong_count: number
  unattempted_count: number
  started_at: string
  ended_at: string | null
}

export interface SessionDetail extends SessionSummary {
  questions: Question[]
  user_answers: Record<string, Answer>
  flagged_question_ids: string[]
}

export interface CardFront {
  text?: string
  kanji?: string
  hiragana?: string
  image_url?: string
}

export interface CardBack {
  meaning: string
  note?: string
  example?: string
}

export interface Flashcard {
  id: string
  front: CardFront
  back: CardBack
  tags: string[]
  position: number
}

export type Rating = 'again' | 'hard' | 'good' | 'easy'

export interface CardProgress {
  ease_factor: number
  interval_days: number
  repetitions: number
  lapses: number
  next_review_at: string
  last_reviewed_at: string | null
  box: number
}

export interface DeckSummary {
  id: string
  title: string
  description: string | null
  subject_id: string | null
  visibility: 'private' | 'public'
  is_owner: boolean
  card_count: number
  due_count: number
  updated_at: string
}

export interface DeckDetail extends DeckSummary {
  cards: Flashcard[]
  progress: Record<string, CardProgress>
  box_counts: Record<string, number>
}

export interface Note {
  target_type: 'question' | 'card'
  target_id: string
  content: string
  updated_at: string
}

export interface LibraryTemplate {
  id: string
  name: string
  description: string | null
  pricing: Pricing
  author_name: string
  subject_name: string
  school: string | null
  bank_title: string
  published_at: string | null
  pool_count: number
  preview_count: number
  entitled: boolean
}

export interface PublicQuestion {
  id: string
  question_type: QuestionType
  chapter: string | null
  difficulty: string
  question: string
  image_url: string | null
  choices: string[] | null
}

export interface LibraryTemplateDetail extends LibraryTemplate {
  questions: PublicQuestion[]
}

export interface TemplateRef {
  id: string
  name: string
}

export interface LibraryDocument {
  id: string
  title: string
  pricing: Pricing
  author_name: string
  subject_name: string | null
  school: string | null
  template: TemplateRef | null
  block_count: number
  preview_blocks: number
  entitled: boolean
  published_at: string | null
}

export interface LibraryDocumentDetail extends LibraryDocument {
  content_md: string
}

export interface DocumentItem {
  id: string
  title: string
  is_public: boolean
  pricing: Pricing
  template_id: string | null
  updated_at: string
}

export interface DocumentFull {
  id: string
  title: string
  content_md: string
  template_id: string | null
  template: TemplateRef | null
  is_public: boolean
  pricing: Pricing
  school: string | null
  published_at: string | null
  updated_at: string
}

export interface Order {
  id: string
  item_type: 'template' | 'document'
  item_id: string
  amount_vnd: number
  currency: string
  status: 'pending' | 'paid'
  qr_payload: string
  created_at: string
  paid_at: string | null
}
