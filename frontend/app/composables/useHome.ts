/** "Home" is the dashboard for signed-in users and the public library for guests (who have no dashboard). */
export function useHome() {
  const { user } = useAuth()
  return computed(() => (user.value ? { to: '/exams', label: 'Trang chủ' } : { to: '/library', label: 'Thư viện' }))
}
