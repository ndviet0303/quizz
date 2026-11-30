export class ApiError extends Error {
  code: string
  status: number

  constructor(code: string, message: string, status = 0) {
    super(message)
    this.name = 'ApiError'
    this.code = code
    this.status = status
  }
}

export const NETWORK_MESSAGE = 'Không thể kết nối tới máy chủ. Vui lòng thử lại.'

type Body = Record<string, unknown> | FormData | unknown[]
export interface ApiOptions {
  method?: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE'
  body?: Body
  query?: Record<string, string | number | boolean | undefined | null>
}

/** Typed API client: cookies are sent, failures surface as `ApiError`. */
export function useApi() {
  const base = useRuntimeConfig().public.apiBase as string

  const client = $fetch.create({
    baseURL: base,
    credentials: 'include',
    onRequestError() {
      throw new ApiError('network', NETWORK_MESSAGE)
    },
    onResponseError({ response }) {
      const err = (response._data as { error?: { code?: string, message?: string } } | undefined)?.error
      throw new ApiError(err?.code ?? 'unknown', err?.message ?? 'Đã xảy ra lỗi. Vui lòng thử lại.', response.status)
    },
  })

  function api<T = unknown>(path: string, options: ApiOptions = {}): Promise<T> {
    return client<T>(path, options as never) as Promise<T>
  }

  /** Fetches a file with the session cookie and hands it to the browser as a download. */
  async function download(path: string, fallbackName: string) {
    let res: Response
    try {
      res = await fetch(base + path, { credentials: 'include' })
    }
    catch {
      throw new ApiError('network', NETWORK_MESSAGE)
    }
    if (!res.ok) {
      const data = await res.json().catch(() => null)
      throw new ApiError(data?.error?.code ?? 'unknown', data?.error?.message ?? 'Không thể tải tệp.', res.status)
    }
    const disposition = res.headers.get('content-disposition') ?? ''
    const name = /filename\*?=(?:UTF-8'')?"?([^";]+)"?/i.exec(disposition)?.[1]
    const url = URL.createObjectURL(await res.blob())
    const a = document.createElement('a')
    a.href = url
    a.download = name ? decodeURIComponent(name) : fallbackName
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
  }

  return { api, download }
}

export function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : 'Đã xảy ra lỗi. Vui lòng thử lại.'
}
