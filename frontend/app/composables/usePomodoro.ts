import { computed, ref } from 'vue'

export type PomodoroPhase = 'idle' | 'focus' | 'break'

interface Stored {
  phase: PomodoroPhase
  /** Epoch ms when the running phase ends; null when idle or paused. */
  endsAt: number | null
  /** Milliseconds left while paused. */
  pausedMs: number | null
}

export const POMODORO_KEY = 'exam-studio.pomodoro'
const DURATION: Record<'focus' | 'break', number> = { focus: 25 * 60_000, break: 5 * 60_000 }
const BREAK_PREFIX = '(Nghỉ) '

// One timer for the whole SPA (ssr:false), so a module-level singleton is enough.
const state = ref<Stored>({ phase: 'idle', endsAt: null, pausedMs: null })
const now = ref(Date.now())
let timer: ReturnType<typeof setInterval> | undefined

function persist() {
  if (state.value.phase === 'idle') localStorage.removeItem(POMODORO_KEY)
  else localStorage.setItem(POMODORO_KEY, JSON.stringify(state.value))
}

function syncTitle() {
  const bare = document.title.startsWith(BREAK_PREFIX) ? document.title.slice(BREAK_PREFIX.length) : document.title
  document.title = state.value.phase === 'break' ? BREAK_PREFIX + bare : bare
}

function tick() {
  now.value = Date.now()
  const s = state.value
  if (s.endsAt !== null && now.value >= s.endsAt) {
    const next = s.phase === 'focus' ? 'break' : 'focus'
    state.value = { phase: next, endsAt: now.value + DURATION[next], pausedMs: null }
    persist()
    syncTitle()
  }
}

function startTimer() {
  clearInterval(timer)
  timer = setInterval(tick, 1000)
}

function stopTimer() {
  clearInterval(timer)
  timer = undefined
}

/** Reads the stored state; called once when the module is first used. */
export function restorePomodoro() {
  try {
    const raw = localStorage.getItem(POMODORO_KEY)
    if (raw) state.value = JSON.parse(raw) as Stored
  }
  catch {
    localStorage.removeItem(POMODORO_KEY)
  }
  if (state.value.endsAt !== null) {
    tick()
    startTimer()
  }
  syncTitle()
}

let restored = false

export function usePomodoro() {
  if (!restored) {
    restored = true
    restorePomodoro()
  }

  const phase = computed(() => state.value.phase)
  const running = computed(() => state.value.endsAt !== null)
  const remainingSeconds = computed(() => {
    const s = state.value
    const ms = s.endsAt !== null ? s.endsAt - now.value : (s.pausedMs ?? DURATION.focus)
    return Math.max(0, Math.ceil(ms / 1000))
  })

  function start() {
    const s = state.value
    const phaseNow = s.phase === 'idle' ? 'focus' : s.phase
    now.value = Date.now()
    state.value = { phase: phaseNow, endsAt: now.value + (s.pausedMs ?? DURATION[phaseNow]), pausedMs: null }
    persist()
    startTimer()
  }

  function pause() {
    const s = state.value
    if (s.endsAt === null) return
    state.value = { phase: s.phase, endsAt: null, pausedMs: Math.max(0, s.endsAt - Date.now()) }
    persist()
    stopTimer()
  }

  function reset() {
    state.value = { phase: 'idle', endsAt: null, pausedMs: null }
    persist()
    stopTimer()
    syncTitle()
  }

  return { phase, running, remainingSeconds, start, pause, reset, toggle: () => (running.value ? pause() : start()) }
}
