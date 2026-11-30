import type { SubjectSummary } from '~/types/api'

/** Subjects of the signed-in user, shared by the sidebar and the /exams page. */
export function useSubjects() {
  const { api } = useApi()
  const subjects = useState<SubjectSummary[]>('subjects', () => [])
  const loading = useState<boolean>('subjects-loading', () => false)
  const error = useState<string | null>('subjects-error', () => null)

  async function refresh() {
    loading.value = true
    try {
      subjects.value = await api<SubjectSummary[]>('/subjects')
      error.value = null
    }
    catch (e) {
      error.value = errorMessage(e)
    }
    finally {
      loading.value = false
    }
  }

  return { subjects, loading, error, refresh }
}
