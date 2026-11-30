<script setup lang="ts">
const { register, user } = useAuth()
const route = useRoute()
const email = ref('')
const password = ref('')
const displayName = ref('')
const error = ref('')
const busy = ref(false)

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
    await register(email.value, password.value, displayName.value.trim())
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
      Đăng ký
    </h1>
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Email</span>
        <UiInput v-model="email" type="email" autocomplete="email" required />
      </label>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Tên hiển thị (tùy chọn)</span>
        <UiInput v-model="displayName" maxlength="60" autocomplete="name" />
      </label>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Mật khẩu (tối thiểu 8 ký tự)</span>
        <UiInput v-model="password" type="password" autocomplete="new-password" minlength="8" maxlength="128" required />
      </label>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <UiButton type="submit" variant="primary" class="w-full" :disabled="busy">
        Tạo tài khoản
      </UiButton>
    </form>
    <p class="mt-6 text-sm text-muted">
      Đã có tài khoản?
      <NuxtLink :to="{ path: '/login', query: route.query }" class="text-accent">
        Đăng nhập
      </NuxtLink>
    </p>
  </div>
</template>
