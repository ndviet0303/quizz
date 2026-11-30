import type { User } from '~/types/api'

interface AuthResponse { user: User, token: string }

export function useAuth() {
  const { api } = useApi()
  const user = useState<User | null>('auth-user', () => null)
  const ready = useState<boolean>('auth-ready', () => false)

  async function fetchMe() {
    try {
      user.value = await api<User>('/auth/me')
    }
    catch {
      user.value = null
    }
    ready.value = true
  }

  async function login(email: string, password: string) {
    const res = await api<AuthResponse>('/auth/login', { method: 'POST', body: { email, password } })
    user.value = res.user
  }

  async function register(email: string, password: string, displayName?: string) {
    const res = await api<AuthResponse>('/auth/register', {
      method: 'POST',
      body: { email, password, display_name: displayName || undefined },
    })
    user.value = res.user
  }

  async function logout() {
    await api('/auth/logout', { method: 'POST' }).catch(() => undefined)
    user.value = null
  }

  return { user, ready, fetchMe, login, register, logout }
}
