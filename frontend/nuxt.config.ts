import tailwindcss from '@tailwindcss/vite'

// https://nuxt.com/docs/api/configuration/nuxt-config
export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  devtools: { enabled: false },
  ssr: false,
  modules: ['@nuxt/eslint'],
  css: ['~/assets/css/main.css'],
  vite: { plugins: [tailwindcss()] },
  runtimeConfig: {
    public: { apiBase: 'http://localhost:8080/api' },
  },
  // Production builds (Cloudflare Workers) call the API host directly; same-site cookies keep auth working.
  $production: { runtimeConfig: { public: { apiBase: 'https://quiz-api.ziet.dev/api' } } },
  nitro: {
    // Must match the Worker connected in Cloudflare Workers Builds, or `wrangler deploy` targets a missing Worker.
    cloudflare: { wrangler: { name: 'ziet-projects-quizz' } },
  },
  app: {
    head: {
      htmlAttrs: { lang: 'vi' },
      link: [
        {
          rel: 'stylesheet',
          href: 'https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&display=swap',
        },
      ],
    },
  },
})
