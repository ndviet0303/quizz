export default defineNuxtRouteMiddleware(async (to) => {
  const { user, ready, fetchMe } = useAuth()
  if (!ready.value) await fetchMe()
  if (!user.value) {
    return navigateTo({ path: '/login', query: { next: to.fullPath } })
  }
})
