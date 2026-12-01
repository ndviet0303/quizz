<script setup lang="ts">
import { Menu } from 'lucide-vue-next'

const { user, logout } = useAuth()
const { subjects, refresh } = useSubjects()
const { subjectDialog, importDialog } = useUi()
const inspector = useState<boolean>('inspector-active', () => false)
const route = useRoute()
const drawerOpen = ref(false)
const mainEl = ref<HTMLElement | null>(null)

// a new page starts at the top and the mobile drawer gets out of the way
watch(() => route.fullPath, () => {
  drawerOpen.value = false
  mainEl.value?.scrollTo({ top: 0 })
})
function onKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') drawerOpen.value = false
}
onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))

watch(user, (u) => {
  if (u) refresh()
}, { immediate: true })

const nav = computed(() => {
  const all = [
    { label: 'Trang chủ', to: '/exams', auth: true, active: route.path === '/exams' && !route.query.subject },
    { label: 'Thư viện', to: '/library', auth: false, active: route.path.startsWith('/library') },
    { label: 'Tài liệu của tôi', to: '/documents', auth: true, active: route.path.startsWith('/documents') },
    { label: 'Flashcards', to: '/flashcards', auth: true, active: route.path.startsWith('/flashcards') },
    { label: 'Lịch sử thi', to: '/history', auth: true, active: route.path === '/history' },
  ]
  return all.filter(i => !i.auth || user.value)
})

// the login/register pages already ask the visitor to sign in
const showGuestNotice = computed(() => !user.value && !['/login', '/register'].includes(route.path))

const importKind = computed(() => (route.path.startsWith('/flashcards') ? 'deck' : 'bank'))

async function signOut() {
  await logout()
  await navigateTo('/login')
}
</script>

<template>
  <div class="flex h-screen overflow-hidden bg-background">
    <div v-if="drawerOpen" class="fixed inset-0 z-30 bg-black/40 md:hidden" data-testid="drawer-backdrop" @click="drawerOpen = false" />
    <aside
      :class="[
        'fixed inset-y-0 left-0 z-40 flex w-[260px] shrink-0 flex-col border-r border-border/60 bg-sidebar px-4 py-4 transition-transform',
        'md:static md:flex md:translate-x-0',
        drawerOpen ? 'translate-x-0' : '-translate-x-full',
      ]"
    >
      <div class="mb-6 flex items-center gap-2 px-2" aria-hidden="true">
        <span class="h-3 w-3 rounded-full bg-error" />
        <span class="h-3 w-3 rounded-full bg-warning" />
        <span class="h-3 w-3 rounded-full bg-success" />
      </div>

      <nav class="space-y-0.5" aria-label="Điều hướng chính">
        <NuxtLink
          v-for="item in nav"
          :key="item.to"
          :to="item.to"
          :class="[
            'block rounded-[8px] px-3 py-2 text-sm transition-colors',
            item.active ? 'bg-black/10 font-medium' : 'hover:bg-black/5',
          ]"
        >
          {{ item.label }}
        </NuxtLink>
      </nav>

      <section v-if="user" class="mt-6 min-h-0 flex-1 overflow-y-auto">
        <div class="mb-1 flex items-center justify-between px-3">
          <h2 class="text-xs font-semibold text-muted">
            Môn học
          </h2>
          <button
            type="button"
            aria-label="Thêm môn học"
            class="flex h-6 w-6 items-center justify-center rounded-[6px] text-muted hover:bg-black/5"
            @click="subjectDialog = true"
          >
            +
          </button>
        </div>
        <NuxtLink
          v-for="s in subjects"
          :key="s.id"
          :to="`/exams?subject=${s.id}`"
          :class="[
            'flex items-center gap-2 rounded-[8px] px-3 py-1.5 text-sm transition-colors',
            route.path === '/exams' && route.query.subject === s.id ? 'bg-accent text-white' : 'hover:bg-black/5',
          ]"
        >
          <MacOSFolderIcon class="h-4 w-5 shrink-0" />
          <span class="truncate">{{ s.name }}</span>
        </NuxtLink>
      </section>
      <div v-else class="flex-1" />

      <UiButton v-if="user" class="mb-3 w-full" @click="importDialog = true">
        Import JSON / Excel
      </UiButton>

      <div class="rounded-[12px] border border-border bg-white/70 p-3">
        <template v-if="user">
          <p class="truncate text-sm font-medium">
            {{ user.display_name }}
          </p>
          <button type="button" class="mt-0.5 text-xs text-muted hover:text-foreground" @click="signOut">
            Đăng xuất
          </button>
        </template>
        <NuxtLink v-else to="/login" class="text-sm font-medium text-accent">
          Đăng nhập
        </NuxtLink>
      </div>
    </aside>

    <div class="flex min-w-0 flex-1 flex-col">
      <header class="flex min-h-14 shrink-0 flex-wrap items-center gap-x-4 gap-y-2 border-b border-border/60 px-4 py-2 md:px-8">
        <button
          type="button"
          aria-label="Mở menu"
          class="flex h-9 w-9 items-center justify-center rounded-[8px] text-muted hover:bg-black/5 md:hidden"
          @click="drawerOpen = true"
        >
          <Menu class="h-5 w-5" aria-hidden="true" />
        </button>
        <div id="slot-breadcrumb" class="flex min-w-[160px] flex-1 items-center gap-2 text-sm text-muted" />
        <div id="slot-search" class="w-64 empty:hidden" />
        <div id="slot-actions" class="flex flex-wrap items-center gap-2 empty:hidden" />
        <PomodoroButton />
      </header>
      <div class="flex min-h-0 flex-1">
        <main ref="mainEl" class="min-w-0 flex-1 overflow-y-auto px-4 py-8 md:px-8">
          <p
            v-if="showGuestNotice"
            class="mb-6 max-w-3xl rounded-[12px] border border-border bg-white/70 px-4 py-3 text-sm"
            data-testid="guest-notice"
          >
            Bạn đang dùng với tư cách khách: xem và làm đề miễn phí không cần đăng nhập, nhưng kết quả không được lưu.
            <NuxtLink :to="`/login?next=${encodeURIComponent(route.fullPath)}`" class="font-medium text-accent">
              Đăng nhập
            </NuxtLink>
            để lưu lịch sử và mở khóa nội dung freemium.
          </p>
          <slot />
        </main>
        <aside v-if="inspector" class="w-[320px] shrink-0 overflow-y-auto border-l border-border/60 px-6 py-8" aria-label="Thông tin">
          <div id="slot-inspector" class="space-y-6" />
        </aside>
      </div>
    </div>

    <SubjectDialog v-model="subjectDialog" @saved="refresh" />
    <ImportDialog v-model="importDialog" :kind="importKind" />
  </div>
</template>
