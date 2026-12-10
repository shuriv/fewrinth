<script setup lang="ts">
import {
	CheckIcon,
	DownloadIcon,
	ExternalIcon,
	FolderOpenIcon,
	GlobeIcon,
	IssuesIcon,
	SpinnerIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	injectPageContext,
	Input,
	NewModal,
	ProgressBar,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

import { instanceKeys } from '@/pages/instance/query-options'
import {
	type BlockedFileInfo,
	cancelManifestOperation,
	importPackFromUrl,
	importPackWithManifest,
	type ManifestApplyEvent,
	type ManifestApplyReport,
	type ManifestImportResult,
	syncInstanceManifest,
} from '@/platform/app-lib/fewrinth/commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const { openExternalUrl } = injectPageContext()
const queryClient = useQueryClient()
const router = useRouter()

type Mode = 'import' | 'sync'
type ImportSourceTab = 'file' | 'url'
type Stage = 'select' | 'running' | 'done'

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const mode = ref<Mode>('import')
const importTab = ref<ImportSourceTab>('file')
const stage = ref<Stage>('select')
const selectedFilePath = ref('')
const manifestUrl = ref('')
const customName = ref('')
const syncTargetInstanceId = ref('')
const syncTargetInstanceName = ref('')
const activeOpId = ref<string | null>(null)

const fetchedCount = ref(0)
const linkedCount = ref(0)
const copiedCount = ref(0)
const skippedCount = ref(0)
const failedFiles = ref<Array<{ path: string; error: string }>>([])

const blockedFiles = ref<BlockedFileInfo[]>([])
const matchedPaths = ref<Set<string>>(new Set())

const finalImportResult = ref<ManifestImportResult | null>(null)
const finalSyncReport = ref<ManifestApplyReport | null>(null)

const isWatchingDownloads = computed(
	() => stage.value === 'running' && blockedFiles.value.length > 0,
)
const matchedBlockedCount = computed(
	() => blockedFiles.value.filter((file) => matchedPaths.value.has(file.path)).length,
)
const remainingBlockedFiles = computed(() =>
	blockedFiles.value.filter((file) => !matchedPaths.value.has(file.path)),
)
const blockedProgress = computed(() =>
	blockedFiles.value.length > 0 ? matchedBlockedCount.value / blockedFiles.value.length : 0,
)

const modalHeader = computed(() =>
	mode.value === 'sync'
		? formatMessage(messages.syncHeader, { name: syncTargetInstanceName.value })
		: formatMessage(messages.importHeader),
)

const selectedFileName = computed(() => {
	if (!selectedFilePath.value) return ''
	return selectedFilePath.value.split(/[/\\]/).pop() ?? selectedFilePath.value
})

function resetCounters() {
	fetchedCount.value = 0
	linkedCount.value = 0
	copiedCount.value = 0
	skippedCount.value = 0
	failedFiles.value = []
	blockedFiles.value = []
	matchedPaths.value = new Set()
	finalImportResult.value = null
	finalSyncReport.value = null
}

function handleEvent(event: ManifestApplyEvent) {
	switch (event.type) {
		case 'waitingForDownloads':
			blockedFiles.value = event.files
			break
		case 'downloadMatched': {
			const next = new Set(matchedPaths.value)
			next.add(event.path)
			matchedPaths.value = next
			break
		}
		case 'fetched':
			fetchedCount.value++
			break
		case 'linked':
			linkedCount.value++
			break
		case 'copied':
			copiedCount.value++
			break
		case 'skipped':
			skippedCount.value++
			break
		case 'failed':
			failedFiles.value.push({ path: event.path, error: event.error })
			break
	}
}

async function pickPackFile() {
	const picked = await open({
		multiple: false,
		directory: false,
		filters: [
			{
				name: 'Modpacks & Manifests',
				extensions: ['json', 'zip', 'mrpack'],
			},
		],
	}).catch(handleError)

	if (!picked || Array.isArray(picked)) return
	selectedFilePath.value = picked
}

const canStartImport = computed(() =>
	importTab.value === 'url'
		? /^https?:\/\/.+/i.test(manifestUrl.value.trim())
		: !!selectedFilePath.value,
)

async function startImport() {
	if (!canStartImport.value || stage.value === 'running') return
	resetCounters()
	stage.value = 'running'
	const opId = `import-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`
	activeOpId.value = opId

	try {
		const result =
			importTab.value === 'url'
				? await importPackFromUrl(manifestUrl.value.trim(), opId, handleEvent, customName.value)
				: await importPackWithManifest(selectedFilePath.value, opId, handleEvent, customName.value)
		finalImportResult.value = result
		stage.value = 'done'
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.importDoneTitle),
			text: result.instanceName,
		})
	} catch (error) {
		handleError(error as Error)
		stage.value = 'select'
	} finally {
		activeOpId.value = null
	}
}

async function runSync(instanceId: string, instanceName: string) {
	mode.value = 'sync'
	syncTargetInstanceId.value = instanceId
	syncTargetInstanceName.value = instanceName
	resetCounters()
	stage.value = 'running'
	modal.value?.show()

	const opId = `sync-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`
	activeOpId.value = opId

	try {
		const report = await syncInstanceManifest(instanceId, opId, handleEvent)
		finalSyncReport.value = report
		stage.value = 'done'
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.syncDoneTitle),
			text: instanceName,
		})
	} catch (error) {
		handleError(error as Error)
		stage.value = 'done'
	} finally {
		activeOpId.value = null
	}
}

async function cancelOperation() {
	if (activeOpId.value) {
		await cancelManifestOperation(activeOpId.value).catch(() => {})
	}
}

function openFilePage(url?: string | null) {
	if (!url) return
	openExternalUrl(url)
}

function openAllRemainingPages() {
	for (const file of remainingBlockedFiles.value) {
		if (file.curseforgeUrl) {
			openExternalUrl(file.curseforgeUrl)
		}
	}
}

function openImportedInstance() {
	const id = finalImportResult.value?.instanceId
	if (!id) return
	modal.value?.hide()
	void router.push(`/instance/${encodeURIComponent(id)}`)
}

function showImport() {
	mode.value = 'import'
	importTab.value = 'file'
	stage.value = 'select'
	selectedFilePath.value = ''
	manifestUrl.value = ''
	customName.value = ''
	resetCounters()
	modal.value?.show()
}

function handleHide() {
	if (activeOpId.value) {
		void cancelOperation()
	}
}

defineExpose({ showImport, runSync })

const messages = defineMessages({
	importHeader: {
		id: 'app.fewrinth-pack.import.header',
		defaultMessage: 'Import pack or fewrinth.json',
	},
	syncHeader: {
		id: 'app.fewrinth-pack.sync.header',
		defaultMessage: 'Syncing {name}',
	},
	importDescription: {
		id: 'app.fewrinth-pack.import.description',
		defaultMessage:
			'Import a lightweight fewrinth.json manifest, a Modrinth .mrpack, or a CurseForge .zip modpack. Shared files are hard-linked via CAS and author-restricted CurseForge mods are picked up automatically from your Downloads folder.',
	},
	chooseFile: {
		id: 'app.fewrinth-pack.import.choose-file',
		defaultMessage: 'Choose file (.json, .zip, .mrpack)',
	},
	tabFile: {
		id: 'app.fewrinth-pack.import.tab-file',
		defaultMessage: 'From file',
	},
	tabUrl: {
		id: 'app.fewrinth-pack.import.tab-url',
		defaultMessage: 'From URL (Cloud Sync)',
	},
	urlLabel: {
		id: 'app.fewrinth-pack.import.url-label',
		defaultMessage: 'Remote fewrinth.json URL',
	},
	urlPlaceholder: {
		id: 'app.fewrinth-pack.import.url-placeholder',
		defaultMessage: 'https://raw.githubusercontent.com/.../fewrinth.json',
	},
	urlHint: {
		id: 'app.fewrinth-pack.import.url-hint',
		defaultMessage:
			'The created instance will stay linked to this URL so you can pull pack updates in one click.',
	},
	noFileSelected: {
		id: 'app.fewrinth-pack.import.no-file',
		defaultMessage: 'No file selected yet',
	},
	instanceNameLabel: {
		id: 'app.fewrinth-pack.import.instance-name',
		defaultMessage: 'Instance name (optional)',
	},
	instanceNamePlaceholder: {
		id: 'app.fewrinth-pack.import.instance-name-placeholder',
		defaultMessage: 'Leave blank to use pack name',
	},
	startImport: {
		id: 'app.fewrinth-pack.import.start',
		defaultMessage: 'Import pack',
	},
	resolvingStatus: {
		id: 'app.fewrinth-pack.running.resolving',
		defaultMessage: 'Resolving and materializing files into CAS...',
	},
	cfWatchTitle: {
		id: 'app.fewrinth-pack.cf-watch.title',
		defaultMessage: 'Manual CurseForge downloads required ({done}/{total})',
	},
	cfWatchDescription: {
		id: 'app.fewrinth-pack.cf-watch.description',
		defaultMessage:
			'Some mod authors block automatic downloads. Open the links below in your browser — Fewrinth is watching your Downloads folder and will import each file automatically as soon as it finishes downloading.',
	},
	openAllRemaining: {
		id: 'app.fewrinth-pack.cf-watch.open-all',
		defaultMessage: 'Open all remaining ({count})',
	},
	openPage: {
		id: 'app.fewrinth-pack.cf-watch.open-page',
		defaultMessage: 'Download',
	},
	matchedLabel: {
		id: 'app.fewrinth-pack.cf-watch.matched',
		defaultMessage: 'Detected',
	},
	waitingLabel: {
		id: 'app.fewrinth-pack.cf-watch.waiting',
		defaultMessage: 'Waiting...',
	},
	statFetched: {
		id: 'app.fewrinth-pack.stat.fetched',
		defaultMessage: 'Downloaded',
	},
	statLinked: {
		id: 'app.fewrinth-pack.stat.linked',
		defaultMessage: 'Linked (CAS)',
	},
	statSkipped: {
		id: 'app.fewrinth-pack.stat.skipped',
		defaultMessage: 'Up to date',
	},
	statFailed: {
		id: 'app.fewrinth-pack.stat.failed',
		defaultMessage: 'Failed',
	},
	cancelWatch: {
		id: 'app.fewrinth-pack.cancel',
		defaultMessage: 'Stop waiting',
	},
	importDoneTitle: {
		id: 'app.fewrinth-pack.import.done-title',
		defaultMessage: 'Pack imported',
	},
	syncDoneTitle: {
		id: 'app.fewrinth-pack.sync.done-title',
		defaultMessage: 'Manifest synced',
	},
	openInstance: {
		id: 'app.fewrinth-pack.open-instance',
		defaultMessage: 'Open instance',
	},
	close: {
		id: 'app.fewrinth-pack.close',
		defaultMessage: 'Done',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="modalHeader"
		width="680px"
		max-width="min(740px, 94vw)"
		:on-hide="handleHide"
	>
		<div class="flex flex-col gap-4">
			<template v-if="stage === 'select'">
				<p class="m-0 text-sm leading-relaxed text-secondary [text-wrap:pretty]">
					{{ formatMessage(messages.importDescription) }}
				</p>

				<div class="inline-flex w-fit items-center gap-1 rounded-xl bg-surface-2 p-1">
					<button
						type="button"
						class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border-0 px-3 py-1.5 text-xs font-semibold transition-colors"
						:class="
							importTab === 'file'
								? 'bg-brand-highlight text-brand'
								: 'bg-transparent text-secondary hover:text-contrast'
						"
						@click="importTab = 'file'"
					>
						<FolderOpenIcon class="size-3.5" aria-hidden="true" />
						{{ formatMessage(messages.tabFile) }}
					</button>
					<button
						type="button"
						class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border-0 px-3 py-1.5 text-xs font-semibold transition-colors"
						:class="
							importTab === 'url'
								? 'bg-brand-highlight text-brand'
								: 'bg-transparent text-secondary hover:text-contrast'
						"
						@click="importTab = 'url'"
					>
						<GlobeIcon class="size-3.5" aria-hidden="true" />
						{{ formatMessage(messages.tabUrl) }}
					</button>
				</div>

				<div
					v-if="importTab === 'file'"
					class="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
				>
					<div class="flex min-w-0 flex-1 flex-col gap-0.5">
						<span class="truncate text-sm font-semibold text-contrast">
							{{ selectedFileName || formatMessage(messages.noFileSelected) }}
						</span>
						<span v-if="selectedFilePath" class="truncate text-xs text-secondary">
							{{ selectedFilePath }}
						</span>
					</div>
					<Button type="outlined" @click="pickPackFile">
						<FolderOpenIcon aria-hidden="true" />
						{{ formatMessage(messages.chooseFile) }}
					</Button>
				</div>

				<div v-else class="flex flex-col gap-1.5">
					<label for="pack-import-url" class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.urlLabel) }}
					</label>
					<Input
						id="pack-import-url"
						v-model="manifestUrl"
						type="url"
						:placeholder="formatMessage(messages.urlPlaceholder)"
					/>
					<span class="text-xs text-secondary">
						{{ formatMessage(messages.urlHint) }}
					</span>
				</div>

				<div class="flex flex-col gap-1.5">
					<label for="pack-import-name" class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.instanceNameLabel) }}
					</label>
					<Input
						id="pack-import-name"
						v-model="customName"
						type="text"
						:placeholder="formatMessage(messages.instanceNamePlaceholder)"
					/>
				</div>

				<div class="flex justify-end gap-2 pt-2">
					<Button type="colored" color="brand" :disabled="!canStartImport" @click="startImport">
						<UploadIcon aria-hidden="true" />
						{{ formatMessage(messages.startImport) }}
					</Button>
				</div>
			</template>

			<template v-else>
				<div class="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
					<div
						class="flex flex-col rounded-xl border border-solid border-surface-5 bg-surface-3 p-3"
					>
						<span class="text-xs text-secondary">{{ formatMessage(messages.statFetched) }}</span>
						<span class="text-lg font-bold text-contrast tabular-nums">{{ fetchedCount }}</span>
					</div>
					<div
						class="flex flex-col rounded-xl border border-solid border-surface-5 bg-surface-3 p-3"
					>
						<span class="text-xs text-secondary">{{ formatMessage(messages.statLinked) }}</span>
						<span class="text-lg font-bold text-brand tabular-nums">{{
							linkedCount + copiedCount
						}}</span>
					</div>
					<div
						class="flex flex-col rounded-xl border border-solid border-surface-5 bg-surface-3 p-3"
					>
						<span class="text-xs text-secondary">{{ formatMessage(messages.statSkipped) }}</span>
						<span class="text-lg font-bold text-contrast tabular-nums">{{ skippedCount }}</span>
					</div>
					<div
						class="flex flex-col rounded-xl border border-solid border-surface-5 bg-surface-3 p-3"
					>
						<span class="text-xs text-secondary">{{ formatMessage(messages.statFailed) }}</span>
						<span
							class="text-lg font-bold tabular-nums"
							:class="failedFiles.length > 0 ? 'text-red' : 'text-contrast'"
						>
							{{ failedFiles.length }}
						</span>
					</div>
				</div>

				<div
					v-if="stage === 'running' && !isWatchingDownloads"
					class="flex items-center gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
				>
					<SpinnerIcon
						class="size-5 shrink-0 text-brand motion-safe:animate-spin"
						aria-hidden="true"
					/>
					<span class="text-sm font-medium text-contrast">
						{{ formatMessage(messages.resolvingStatus) }}
					</span>
				</div>

				<div
					v-if="blockedFiles.length > 0"
					class="flex flex-col gap-3 rounded-2xl border border-solid border-brand/30 bg-surface-3 p-4"
				>
					<div class="flex flex-wrap items-start justify-between gap-3">
						<div class="flex min-w-0 flex-1 flex-col gap-1">
							<div class="flex items-center gap-2">
								<DownloadIcon class="size-4 shrink-0 text-brand" aria-hidden="true" />
								<span class="text-sm font-semibold text-contrast tabular-nums">
									{{
										formatMessage(messages.cfWatchTitle, {
											done: matchedBlockedCount,
											total: blockedFiles.length,
										})
									}}
								</span>
							</div>
							<p class="m-0 text-xs leading-relaxed text-secondary">
								{{ formatMessage(messages.cfWatchDescription) }}
							</p>
						</div>
						<Button
							v-if="stage === 'running' && remainingBlockedFiles.length > 0"
							type="colored"
							color="brand"
							size="sm"
							@click="openAllRemainingPages"
						>
							<ExternalIcon aria-hidden="true" />
							{{
								formatMessage(messages.openAllRemaining, {
									count: remainingBlockedFiles.length,
								})
							}}
						</Button>
					</div>

					<ProgressBar :progress="blockedProgress" full-width />

					<div class="flex max-h-60 flex-col gap-1.5 overflow-y-auto pr-1">
						<div
							v-for="file in blockedFiles"
							:key="file.path"
							class="flex items-center justify-between gap-2 rounded-xl border border-solid border-surface-5 bg-surface-2 px-3 py-2"
						>
							<div class="flex min-w-0 items-center gap-2">
								<CheckIcon
									v-if="matchedPaths.has(file.path)"
									class="size-4 shrink-0 text-green"
									aria-hidden="true"
								/>
								<SpinnerIcon
									v-else-if="stage === 'running'"
									class="size-4 shrink-0 text-brand motion-safe:animate-spin"
									aria-hidden="true"
								/>
								<IssuesIcon v-else class="size-4 shrink-0 text-orange" aria-hidden="true" />
								<div class="flex min-w-0 flex-col">
									<span class="truncate text-xs font-semibold text-contrast">{{ file.name }}</span>
									<span class="truncate text-[11px] text-secondary">{{ file.path }}</span>
								</div>
							</div>

							<span
								v-if="matchedPaths.has(file.path)"
								class="shrink-0 rounded-full bg-highlight-green px-2 py-0.5 text-[11px] font-semibold text-green"
							>
								{{ formatMessage(messages.matchedLabel) }}
							</span>
							<Button
								v-else-if="file.curseforgeUrl"
								size="sm"
								type="outlined"
								class="shrink-0"
								@click="openFilePage(file.curseforgeUrl)"
							>
								<ExternalIcon aria-hidden="true" />
								{{ formatMessage(messages.openPage) }}
							</Button>
							<span v-else class="shrink-0 text-xs text-secondary">
								{{ formatMessage(messages.waitingLabel) }}
							</span>
						</div>
					</div>
				</div>

				<div
					v-if="failedFiles.length > 0 && stage === 'done'"
					class="flex max-h-36 flex-col gap-1.5 overflow-y-auto rounded-xl border border-solid border-red/30 bg-highlight-red p-3 text-xs text-red"
				>
					<div v-for="item in failedFiles" :key="item.path" class="flex flex-col">
						<span class="font-semibold">{{ item.path }}</span>
						<span class="opacity-85">{{ item.error }}</span>
					</div>
				</div>

				<div class="flex items-center justify-end gap-2 pt-1">
					<Button v-if="stage === 'running'" type="outlined" color="red" @click="cancelOperation">
						<XIcon aria-hidden="true" />
						{{ formatMessage(messages.cancelWatch) }}
					</Button>
					<template v-else>
						<Button type="quiet" @click="modal?.hide()">
							{{ formatMessage(messages.close) }}
						</Button>
						<Button
							v-if="finalImportResult"
							type="colored"
							color="brand"
							@click="openImportedInstance"
						>
							{{ formatMessage(messages.openInstance) }}
						</Button>
					</template>
				</div>
			</template>
		</div>
	</NewModal>
</template>
