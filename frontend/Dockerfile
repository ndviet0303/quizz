FROM node:22-alpine AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --ignore-scripts
COPY . .
# SPA is served same-origin; nginx proxies /api to the backend.
ENV NUXT_PUBLIC_API_BASE=/api
RUN npx nuxt prepare && npx nuxt generate

FROM nginx:1.27-alpine
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /app/.output/public /usr/share/nginx/html
EXPOSE 80
