export default defineNuxtPlugin(async () => {
  await useAuth().fetchMe()
})
