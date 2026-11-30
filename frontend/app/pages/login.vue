<script setup lang="ts">
const { login, user } = useAuth()
const route = useRoute()
const email = ref('')
const password = ref('')
const error = ref('')
const busy = ref(false)

/** Only same-site paths are honoured as redirect targets. */
function nextPath(): string {
  const next = route.query.next
  return typeof next === 'string' && next.startsWith('/') && !next.startsWith('//') ? next : '/exams'
}

onMounted(() => {
  if (user.value) navigateTo(nextPath(), { replace: true })
})

async function submit() {
  busy.value = true
  error.value = ''
  try {
    await login(email.value, password.value)
    await navigateTo(nextPath())
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="mx-auto max-w-sm pt-16">
    <h1 class="mb-8 text-4xl font-semibold">
      Đăng nhập
    </h1>
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Email</span>
        <UiInput v-model="email" type="email" autocomplete="email" required />
      </label>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Mật khẩu</span>
        <UiInput v-model="password" type="password" autocomplete="current-password" required />
      </label>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <UiButton type="submit" variant="primary" class="w-full" :disabled="busy">
        Đăng nhập
      </UiButton>
    </form>
    <p class="mt-6 text-sm text-muted">
      Chưa có tài khoản?
      <NuxtLink :to="{ path: '/register', query: route.query }" class="text-accent">
        Đăng ký
      </NuxtLink>
    </p>
  </div>
</template>
