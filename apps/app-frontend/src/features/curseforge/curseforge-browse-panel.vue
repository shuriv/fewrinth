<script setup lang="ts">
import {
	CheckIcon,
	ChevronLeftIcon,
	ChevronRightIcon,
	DownloadIcon,
	ExternalIcon,
	ListIcon,
	PlusIcon,
	SearchIcon,
	SpinnerIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	Combobox,
	commonMessages,
	defineMessages,
	injectNotificationManager,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import type { GameInstance } from '@/helpers/types'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	type CurseForgeModSummary,
	getInstanceContentSources,
	installCurseForgeFile,
	searchCurseForge,
} from '@/platform/app-lib/fewrinth/commands'

import CurseForgeInstallModal from './curseforge-install-modal.vue'

const props = defineProps<{
	projectType: string
	instance: GameInstance | null
	gameVersions: string[]
	selectableProjectTypes: Array<{ label: string; href: string; shown?: boolean }>
}>()

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()
const router = useRouter()

const installModal = ref<InstanceType<typeof CurseForgeInstallModal> | null>(null)
const query = ref('')
const selectedGameVersion = ref(props.instance?.game_version ?? '')
const selectedLoader = ref(
	props.instance && ['fabric', 'forge', 'neoforge', 'quilt'].includes(props.instance.loader)
		? props.instance.loader
		: '',
)
const selectedSort = ref('popularity')
const pageIndex = ref(0)
const pageSize = 20

const loading = ref(false)
const results = ref<CurseForgeModSummary[]>([])
const totalCount = ref(0)
const installingIds = ref<Set<number>>(new Set())
const installedCfIds = ref<Set<number>>(new Set())
let debounceTimer: number | null = null
let activeSearchRequest = 0

const gameVersionOptions = computed(() => [
	{ value: '', label: formatMessage(messages.anyVersion) },
	...props.gameVersions.slice(0, 80).map((v) => ({ value: v, label: v })),
])

const loaderOptions = computed(() => [
	{ value: '', label: formatMessage(messages.anyLoader) },
	{ value: 'fabric', label: 'Fabric' },
	{ value: 'forge', label: 'Forge' },
	{ value: 'neoforge', label: 'NeoForge' },
	{ value: 'quilt', label: 'Quilt' },
])

const sortOptions = computed(() => [
	{ value: 'popularity', label: formatMessage(messages.sortPopularity) },
	{ value: 'downloads', label: formatMessage(messages.sortDownloads) },
	{ value: 'updated', label: formatMessage(messages.sortUpdated) },
	{ value: 'featured', label: formatMessage(messages.sortFeatured) },
	{ value: 'name', label: formatMessage(messages.sortName) },
])

const showLoaderFilter = computed(
	() => props.projectType === 'mod' || props.projectType === 'modpack',
)

const totalPages = computed(() => Math.max(1, Math.ceil(totalCount.value / pageSize)))
const currentPage = computed(() => Math.floor(pageIndex.value / pageSize) + 1)

async function refreshInstalledCfIds() {
	if (!props.instance) {
		installedCfIds.value = new Set()
		return
	}
	try {
		const sources = await getInstanceContentSources(props.instance.id)
		const ids = new Set<number>()
		for (const rec of Object.values(sources)) {
			if (rec.source === 'curseforge') {
				const parsed = Number(rec.projectId)
				if (Number.isFinite(parsed)) ids.add(parsed)
			}
		}
		installedCfIds.value = ids
	} catch {
		installedCfIds.value = new Set()
	}
}

async function runSearch(resetPage = false) {
	if (resetPage) pageIndex.value = 0
	const requestId = ++activeSearchRequest
	loading.value = true
	try {
		const res = await searchCurseForge({
			projectType: props.projectType,
			query: query.value.trim() || null,
			gameVersion: selectedGameVersion.value || null,
			loader: showLoaderFilter.value ? selectedLoader.value || null : null,
			sort: selectedSort.value,
			index: pageIndex.value,
			pageSize,
		})
		if (requestId !== activeSearchRequest) return
		results.value = res.hits
		totalCount.value = res.totalCount
	} catch (error) {
		if (requestId !== activeSearchRequest) return
		handleError(error as Error)
		results.value = []
		totalCount.value = 0
	} finally {
		if (requestId === activeSearchRequest) {
			loading.value = false
		}
	}
}

function scheduleSearch() {
	if (debounceTimer !== null) window.clearTimeout(debounceTimer)
	debounceTimer = window.setTimeout(() => {
		void runSearch(true)
	}, 260)
}

watch(
	() => props.instance,
	(inst) => {
		if (inst) {
			selectedGameVersion.value = inst.game_version
			selectedLoader.value = ['fabric', 'forge', 'neoforge', 'quilt'].includes(inst.loader)
				? inst.loader
				: ''
		}
		void refreshInstalledCfIds()
		void runSearch(true)
	},
	{ immediate: true },
)

watch(
	() => props.projectType,
	() => {
		void runSearch(true)
	},
)

watch([selectedGameVersion, selectedLoader, selectedSort], () => {
	void runSearch(true)
})

function formatDownloadCount(count: number) {
	if (count >= 1_000_000) return `${(count / 1_000_000).toFixed(1)}M`
	if (count >= 1_000) return `${(count / 1_000).toFixed(1)}K`
	return String(count)
}

function openWebsite(mod: CurseForgeModSummary) {
	const url = mod.websiteUrl || `https://www.curseforge.com/projects/${mod.id}`
	openUrl(url).catch(handleError)
}

async function quickInstall(mod: CurseForgeModSummary) {
	if (props.projectType === 'modpack' || !props.instance) {
		void installModal.value?.show(mod, props.projectType, props.instance?.id)
		return
	}

	if (installingIds.value.has(mod.id)) return
	const next = new Set(installingIds.value)
	next.add(mod.id)
	installingIds.value = next

	try {
		const res = await installCurseForgeFile(
			props.instance.id,
			mod.id,
			props.projectType,
			null,
			true,
		)
		if (res.status === 'manual_required') {
			void installModal.value?.show(mod, props.projectType, props.instance.id)
			return
		}

		const nextInstalled = new Set(installedCfIds.value)
		nextInstalled.add(mod.id)
		installedCfIds.value = nextInstalled
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })

		addNotification({
			type: 'success',
			title: formatMessage(messages.quickInstallTitle),
			text:
				res.dependenciesInstalled.length > 0
					? formatMessage(messages.quickInstallDepsText, {
							name: mod.name,
							deps: res.dependenciesInstalled.length,
						})
					: formatMessage(messages.quickInstallText, { name: mod.name }),
		})

		if (res.manualDependencies.length > 0) {
			void installModal.value?.show(mod, props.projectType, props.instance.id)
		}
	} catch (error) {
		handleError(error as Error)
	} finally {
		const after = new Set(installingIds.value)
		after.delete(mod.id)
		installingIds.value = after
	}
}

function onModalInstalled(projectId: number, instanceId: string) {
	if (props.instance && props.instance.id === instanceId) {
		const next = new Set(installedCfIds.value)
		next.add(projectId)
		installedCfIds.value = next
	}
}

function prevPage() {
	if (pageIndex.value <= 0) return
	pageIndex.value = Math.max(0, pageIndex.value - pageSize)
	void runSearch(false)
}

function nextPage() {
	if (currentPage.value >= totalPages.value) return
	pageIndex.value += pageSize
	void runSearch(false)
}

function navigateTab(href: string) {
	const url = new URL(href, 'http://localhost')
	url.searchParams.set('source', 'curseforge')
	void router.push(`${url.pathname}${url.search}`)
}

const messages = defineMessages({
	searchPlaceholder: {
		id: 'app.curseforge.browse.search-placeholder',
		defaultMessage: 'Search CurseForge...',
	},
	anyVersion: {
		id: 'app.curseforge.browse.any-version',
		defaultMessage: 'Any MC version',
	},
	anyLoader: {
		id: 'app.curseforge.browse.any-loader',
		defaultMessage: 'Any loader',
	},
	sortPopularity: {
		id: 'app.curseforge.browse.sort.popularity',
		defaultMessage: 'Popularity',
	},
	sortDownloads: {
		id: 'app.curseforge.browse.sort.downloads',
		defaultMessage: 'Downloads',
	},
	sortUpdated: {
		id: 'app.curseforge.browse.sort.updated',
		defaultMessage: 'Last updated',
	},
	sortFeatured: {
		id: 'app.curseforge.browse.sort.featured',
		defaultMessage: 'Featured',
	},
	sortName: {
		id: 'app.curseforge.browse.sort.name',
		defaultMessage: 'Name',
	},
	backToInstance: {
		id: 'app.curseforge.browse.back-to-instance',
		defaultMessage: 'Back to {name}',
	},
	versionsButton: {
		id: 'app.curseforge.browse.versions',
		defaultMessage: 'Versions',
	},
	noResults: {
		id: 'app.curseforge.browse.no-results',
		defaultMessage: 'No CurseForge projects matched your filters.',
	},
	pageIndicator: {
		id: 'app.curseforge.browse.page-indicator',
		defaultMessage: 'Page {page} of {total}',
	},
	quickInstallTitle: {
		id: 'app.curseforge.browse.quick-install.title',
		defaultMessage: 'Installed from CurseForge',
	},
	quickInstallText: {
		id: 'app.curseforge.browse.quick-install.text',
		defaultMessage: '{name} was added to the instance.',
	},
	quickInstallDepsText: {
		id: 'app.curseforge.browse.quick-install.deps-text',
		defaultMessage: '{name} and {deps} required dependency(ies) were added.',
	},
	byAuthor: {
		id: 'app.curseforge.browse.by-author',
		defaultMessage: 'by {author}',
	},
})
</script>

<template>
	<div class="flex flex-col gap-4">
		<div
			v-if="instance"
			class="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 px-4 py-3"
		>
			<div class="flex items-center gap-2 text-sm">
				<span class="font-semibold text-contrast">{{ instance.name }}</span>
				<span
					class="rounded-full bg-surface-4 px-2.5 py-0.5 text-xs font-medium text-primary tabular-nums"
				>
					{{ instance.loader }} · {{ instance.game_version }}
				</span>
			</div>
			<Button size="sm" @click="router.push(`/instance/${encodeURIComponent(instance.id)}`)">
				<ChevronLeftIcon />
				{{ formatMessage(messages.backToInstance, { name: instance.name }) }}
			</Button>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<button
				v-for="tab in selectableProjectTypes.filter(
					(t) => t.shown !== false && !t.href.includes('/browse/server'),
				)"
				:key="tab.href"
				type="button"
				class="cursor-pointer rounded-xl border border-solid px-3.5 py-1.5 text-sm font-semibold transition-colors"
				:class="
					tab.href.startsWith(`/browse/${projectType}`)
						? 'border-brand bg-brand/15 text-brand'
						: 'border-surface-5 bg-surface-3 text-secondary hover:text-contrast'
				"
				@click="navigateTab(tab.href)"
			>
				{{ tab.label }}
			</button>
		</div>

		<div class="grid grid-cols-1 gap-2.5 lg:grid-cols-[1fr_170px_150px_170px]">
			<div
				class="flex items-center gap-2 rounded-xl border border-solid border-surface-5 bg-surface-2 px-3 py-1.5 focus-within:border-brand"
			>
				<SearchIcon class="size-4 shrink-0 text-secondary" aria-hidden="true" />
				<input
					v-model="query"
					type="search"
					:placeholder="formatMessage(messages.searchPlaceholder)"
					class="min-w-0 flex-1 border-0 bg-transparent text-sm text-contrast outline-none"
					@input="scheduleSearch"
					@keydown.enter.prevent="runSearch(true)"
				/>
			</div>
			<Combobox v-model="selectedGameVersion" :options="gameVersionOptions" />
			<Combobox v-if="showLoaderFilter" v-model="selectedLoader" :options="loaderOptions" />
			<Combobox v-model="selectedSort" :options="sortOptions" />
		</div>

		<div v-if="loading" class="flex items-center justify-center py-14">
			<SpinnerIcon class="size-7 text-brand motion-safe:animate-spin" />
		</div>

		<div
			v-else-if="results.length === 0"
			class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-10 text-center text-sm text-secondary"
		>
			{{ formatMessage(messages.noResults) }}
		</div>

		<div v-else class="flex flex-col gap-3">
			<article
				v-for="mod in results"
				:key="mod.id"
				class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 transition-colors hover:border-surface-5 sm:flex-row sm:items-center"
			>
				<Avatar :src="mod.iconUrl ?? undefined" :alt="mod.name" size="64px" class="shrink-0" />

				<div class="flex min-w-0 flex-1 flex-col gap-1">
					<div class="flex flex-wrap items-center gap-2">
						<h3 class="m-0 truncate text-base font-bold text-contrast">
							{{ mod.name }}
						</h3>
						<span
							class="inline-flex shrink-0 items-center rounded-full border border-solid border-[#f16436]/40 bg-[#f16436]/15 px-2 py-0.5 text-[11px] font-semibold text-[#f16436]"
						>
							CurseForge
						</span>
						<span v-if="mod.authors.length > 0" class="text-xs text-secondary">
							{{ formatMessage(messages.byAuthor, { author: mod.authors[0] }) }}
						</span>
					</div>
					<p class="m-0 line-clamp-2 text-sm leading-5 text-primary">
						{{ mod.summary }}
					</p>
					<div class="flex flex-wrap items-center gap-2 pt-0.5 text-xs text-secondary">
						<span class="inline-flex items-center gap-1 font-medium tabular-nums">
							<DownloadIcon class="size-3.5" aria-hidden="true" />
							{{ formatDownloadCount(mod.downloadCount) }}
						</span>
						<span
							v-for="cat in mod.categories.slice(0, 4)"
							:key="cat"
							class="rounded-md bg-surface-4 px-2 py-0.5 text-[11px] text-secondary"
						>
							{{ cat }}
						</span>
					</div>
				</div>

				<div class="flex shrink-0 flex-wrap items-center gap-2 sm:flex-col sm:items-end">
					<Button
						type="colored"
						color="brand"
						size="sm"
						:disabled="
							installingIds.has(mod.id) || (projectType !== 'modpack' && installedCfIds.has(mod.id))
						"
						@click="quickInstall(mod)"
					>
						<SpinnerIcon
							v-if="installingIds.has(mod.id)"
							class="motion-safe:animate-spin"
							aria-hidden="true"
						/>
						<CheckIcon
							v-else-if="projectType !== 'modpack' && installedCfIds.has(mod.id)"
							aria-hidden="true"
						/>
						<PlusIcon v-else aria-hidden="true" />
						{{
							formatMessage(
								projectType !== 'modpack' && installedCfIds.has(mod.id)
									? commonMessages.installedLabel
									: commonMessages.installButton,
							)
						}}
					</Button>
					<div class="flex items-center gap-1.5">
						<Button
							size="sm"
							type="outlined"
							@click="installModal?.show(mod, projectType, instance?.id)"
						>
							<ListIcon class="size-3.5" aria-hidden="true" />
							{{ formatMessage(messages.versionsButton) }}
						</Button>
						<Button size="sm" type="quiet" :aria-label="mod.name" @click="openWebsite(mod)">
							<ExternalIcon class="size-3.5" aria-hidden="true" />
						</Button>
					</div>
				</div>
			</article>

			<div class="flex items-center justify-between pt-2">
				<Button size="sm" :disabled="currentPage <= 1 || loading" @click="prevPage">
					<ChevronLeftIcon />
					{{ formatMessage(commonMessages.backButton) }}
				</Button>
				<span class="text-xs font-medium text-secondary tabular-nums">
					{{ formatMessage(messages.pageIndicator, { page: currentPage, total: totalPages }) }}
				</span>
				<Button size="sm" :disabled="currentPage >= totalPages || loading" @click="nextPage">
					{{ formatMessage(commonMessages.nextButton) }}
					<ChevronRightIcon />
				</Button>
			</div>
		</div>

		<CurseForgeInstallModal ref="installModal" @installed="onModalInstalled" />
	</div>
</template>
