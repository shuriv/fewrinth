import type { NewsArticle } from '@modrinth/ui'
import { queryOptions } from '@tanstack/vue-query'

import { translateTexts } from '@/platform/app-lib/fewrinth/commands'

type NewsFeedArticle = Omit<NewsArticle, 'path'> & { link: string }

export const newsKeys = {
	articles: (lang = 'en') => ['news', 'articles', lang] as const,
}

function normalizeLang(locale?: string | null): string {
	const raw = (locale ?? 'en').trim().split(/[-_]/)[0]?.toLowerCase() ?? 'en'
	return raw || 'en'
}

export function newsArticlesQueryOptions(locale?: string | null) {
	const lang = normalizeLang(locale)
	return queryOptions({
		queryKey: newsKeys.articles(lang),
		queryFn: async ({ signal }): Promise<NewsArticle[]> => {
			const response = await fetch('https://modrinth.com/news/feed/articles.json', { signal })
			if (!response.ok) {
				throw new Error(`Failed to fetch news articles: HTTP ${response.status}`)
			}
			const feed: { articles?: NewsFeedArticle[] } | null = await response.json()
			const articles = (feed?.articles ?? []).map((article) => ({ ...article, path: article.link }))

			if (lang === 'en' || articles.length === 0) {
				return articles
			}

			const visible = articles.slice(0, 6)
			const batch: string[] = []
			for (const item of visible) {
				batch.push(item.title ?? '')
				batch.push(item.summary ?? '')
			}

			try {
				const translated = await translateTexts(batch, lang)
				return visible.map((item, idx) => ({
					...item,
					title: translated[idx * 2] || item.title,
					summary: translated[idx * 2 + 1] || item.summary,
				}))
			} catch (err) {
				console.warn('[news] Failed to translate news articles:', err)
				return visible
			}
		},
		staleTime: 1000 * 60 * 30,
		retry: 1,
		refetchOnMount: true,
		refetchOnWindowFocus: false,
		refetchOnReconnect: true,
	})
}
