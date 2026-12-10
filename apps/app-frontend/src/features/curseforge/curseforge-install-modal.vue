<script setup lang="ts">
import {
	CheckIcon,
	DownloadIcon,
	ExternalIcon,
	SpinnerIcon,
	TriangleAlertIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	Checkbox,
	Combobox,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import { list as listInstances } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	type BlockedFileInfo,
	cancelManifestOperation,
	type CurseForgeFileSummary,
	type CurseForgeManualFile,
	type CurseForgeModSummary,
	getCurseForgeFiles,
	installCurseForgeFile,
	installCurseForgeModpack,
	type ManifestApplyEvent,
} from '@/platform/app-lib/fewrinth/commands'

const emit = defineEmits<{
	installed: [projectId: number, instanceId: string]
}>()

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()
const queryClient = useQueryClient()
const router = useRouter()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const currentMod = ref<CurseForgeModSummary | null>(null)
const currentProjectType = ref<string>('mod')
const instances = ref<GameInstance[]>([])
const selectedInstanceId = ref('')
const files = ref<CurseForgeFileSummary[]>([])
const selectedFileId = ref<string>('')
const loadingFiles = ref(false)
const installing = ref(false)
const installDependencies = ref(true)
const modpackInstanceName = ref('')
const manualUrl = ref<string | null>(null)
const manualDeps = ref<CurseForgeManualFile[]>([])
const activeOpId = ref<string | null>(null)
const modpackBlocked = ref<BlockedFileInfo[]>([])
const modpackMatched = ref<Set<string>>(new Set())
const modpackStatusText = ref('')

const isModpack = computed(() => currentProjectType.value === 'modpack')
const selectedInstance = computed(
	() => instances.value.find((inst) => inst.id === selectedInstanceId.value) ?? null,
)

const instanceOptions = computed(() =>
	instances.value.map((inst) => ({
		value: inst.id,
		label: `${inst.name} (${inst.game_version} · ${inst.loader})`,
	})),
)

const fileOptions = computed(() =>
	files.value.map((file) => {
		const tag = formatMessage(
			file.releaseType === 1
				? messages.releaseTag
				: file.releaseType === 2
					? messages.betaTag
					: messages.alphaTag,
		)
		const sizeText = file.fileLength ? ` · ${formatBytes(file.fileLength, 1)}` : ''
		return {
			value: String(file.id),
			label: `${file.displayName || file.fileName} [${tag}]${sizeText}`,
		}
	}),
)

async function loadFiles() {
	if (!currentMod.value) return
	loadingFiles.value = true
	files.value = []
	selectedFileId.value = ''
	try {
		const inst = selectedInstance.value
		const gv = !isModpack.value ? (inst?.game_version ?? null) : null
		const loader =
			!isModpack.value && currentProjectType.value === 'mod' ? (inst?.loader ?? null) : null
		let loaded = await getCurseForgeFiles(currentMod.value.id, gv, loader, 30)
		if (loaded.length === 0 && (gv || loader)) {
			loaded = await getCurseForgeFiles(currentMod.value.id, null, null, 30)
		}
		files.value = loaded
		const preferred =
			loaded.find((f) => f.releaseType === 1) ??
			loaded.find((f) => f.releaseType === 2) ??
			loaded[0]
		selectedFileId.value = preferred ? String(preferred.id) : ''
	} catch (error) {
		handleError(error as Error)
	} finally {
		loadingFiles.value = false
	}
}

watch(selectedInstanceId, () => {
	if (currentMod.value && !isModpack.value) {
		void loadFiles()
	}
})

async function show(
	mod: CurseForgeModSummary,
	projectType: string,
	initialInstanceId?: string | null,
) {
	currentMod.value = mod
	currentProjectType.value = projectType
	manualUrl.value = null
	manualDeps.value = []
	modpackBlocked.value = []
	modpackMatched.value = new Set()
	modpackStatusText.value = ''
	modpackInstanceName.value = mod.name
	installDependencies.value = true
	modal.value?.show()

	if (projectType !== 'modpack') {
		try {
			const list = await listInstances()
			instances.value = [...list].sort((a, b) => a.name.localeCompare(b.name))
			selectedInstanceId.value =
				initialInstanceId && instances.value.some((i) => i.id === initialInstanceId)
					? initialInstanceId
					: (instances.value[0]?.id ?? '')
		} catch (error) {
			handleError(error as Error)
		}
	}

	await loadFiles()
}

function handleHide() {
	if (activeOpId.value) {
		void cancelManifestOperation(activeOpId.value)
		activeOpId.value = null
	}
}

async function performInstall() {
	if (!currentMod.value || installing.value) return
	installing.value = true
	manualUrl.value = null
	manualDeps.value = []

	try {
		const parsedFileId = selectedFileId.value ? Number(selectedFileId.value) : null

		if (isModpack.value) {
			const opId = `cf-pack-${Date.now()}`
			activeOpId.value = opId
			modpackBlocked.value = []
			modpackMatched.value = new Set()
			modpackStatusText.value = formatMessage(messages.downloadingModpack)

			const result = await installCurseForgeModpack(
				currentMod.value.id,
				opId,
				(event: ManifestApplyEvent) => {
					if (event.type === 'waitingForDownloads') {
						modpackBlocked.value = event.files
					} else if (event.type === 'downloadMatched') {
						const next = new Set(modpackMatched.value)
						next.add(event.path)
						modpackMatched.value = next
					} else if (event.type === 'fetched') {
						modpackStatusText.value = event.path
					}
				},
				parsedFileId,
				modpackInstanceName.value.trim() || currentMod.value.name,
			)
			activeOpId.value = null

			if (result.status === 'manual_required' && result.manualUrl) {
				manualUrl.value = result.manualUrl
				return
			}

			if (result.importResult) {
				await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
				addNotification({
					type: 'success',
					title: formatMessage(messages.modpackInstalledTitle),
					text: formatMessage(messages.modpackInstalledText, {
						name: result.importResult.instanceName,
					}),
				})
				modal.value?.hide()
				void router.push(`/instance/${encodeURIComponent(result.importResult.instanceId)}`)
			}
			return
		}

		if (!selectedInstanceId.value) return
		const res = await installCurseForgeFile(
			selectedInstanceId.value,
			currentMod.value.id,
			currentProjectType.value,
			parsedFileId,
			installDependencies.value,
		)

		if (res.status === 'manual_required' && res.manualUrl) {
			manualUrl.value = res.manualUrl
			return
		}

		manualDeps.value = res.manualDependencies
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		emit('installed', currentMod.value.id, selectedInstanceId.value)

		addNotification({
			type: 'success',
			title: formatMessage(messages.installedTitle),
			text:
				res.dependenciesInstalled.length > 0
					? formatMessage(messages.installedWithDepsText, {
							name: currentMod.value.name,
							deps: res.dependenciesInstalled.length,
						})
					: formatMessage(messages.installedText, { name: currentMod.value.name }),
		})

		if (res.manualDependencies.length === 0) {
			modal.value?.hide()
		}
	} catch (error) {
		handleError(error as Error)
	} finally {
		installing.value = false
		activeOpId.value = null
	}
}

function openExternal(url: string) {
	openUrl(url).catch(handleError)
}

function openAllBlockedModpackLinks() {
	for (const file of modpackBlocked.value) {
		if (!modpackMatched.value.has(file.path) && file.curseforgeUrl) {
			openUrl(file.curseforgeUrl).catch(() => undefined)
		}
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: {
		id: 'app.curseforge.install-modal.header',
		defaultMessage: 'Install from CurseForge',
	},
	targetInstance: {
		id: 'app.curseforge.install-modal.target-instance',
		defaultMessage: 'Target instance',
	},
	selectInstance: {
		id: 'app.curseforge.install-modal.select-instance',
		defaultMessage: 'Select an instance...',
	},
	noInstances: {
		id: 'app.curseforge.install-modal.no-instances',
		defaultMessage: 'Create an instance first to install mods or packs.',
	},
	instanceName: {
		id: 'app.curseforge.install-modal.instance-name',
		defaultMessage: 'New instance name',
	},
	versionLabel: {
		id: 'app.curseforge.install-modal.version',
		defaultMessage: 'File / version',
	},
	noFiles: {
		id: 'app.curseforge.install-modal.no-files',
		defaultMessage: 'No compatible files found on CurseForge.',
	},
	installDeps: {
		id: 'app.curseforge.install-modal.install-deps',
		defaultMessage: 'Automatically install required CurseForge dependencies',
	},
	installButton: {
		id: 'app.curseforge.install-modal.install',
		defaultMessage: 'Install',
	},
	installingButton: {
		id: 'app.curseforge.install-modal.installing',
		defaultMessage: 'Installing...',
	},
	manualRequiredTitle: {
		id: 'app.curseforge.install-modal.manual-title',
		defaultMessage: 'Author restricted direct downloads',
	},
	manualRequiredBody: {
		id: 'app.curseforge.install-modal.manual-body',
		defaultMessage:
			'This CurseForge author disabled third-party CDN downloads. Open the file page in your browser and drop the downloaded file into the instance folder.',
	},
	openCurseForgeFile: {
		id: 'app.curseforge.install-modal.open-file',
		defaultMessage: 'Open CurseForge download page',
	},
	manualDepsHeading: {
		id: 'app.curseforge.install-modal.manual-deps',
		defaultMessage: 'Some required dependencies need manual download:',
	},
	downloadingModpack: {
		id: 'app.curseforge.install-modal.downloading-modpack',
		defaultMessage: 'Downloading CurseForge modpack...',
	},
	modpackBlockedTitle: {
		id: 'app.curseforge.install-modal.modpack-blocked',
		defaultMessage: 'Download author-restricted mods in your browser (Fewrinth watches Downloads):',
	},
	openAllRemaining: {
		id: 'app.curseforge.install-modal.open-all',
		defaultMessage: 'Open all remaining',
	},
	installedTitle: {
		id: 'app.curseforge.install.success.title',
		defaultMessage: 'Installed from CurseForge',
	},
	installedText: {
		id: 'app.curseforge.install.success.text',
		defaultMessage: '{name} was added to the instance.',
	},
	installedWithDepsText: {
		id: 'app.curseforge.install.success.deps-text',
		defaultMessage: '{name} and {deps} required dependency(ies) were added.',
	},
	modpackInstalledTitle: {
		id: 'app.curseforge.install.modpack.title',
		defaultMessage: 'CurseForge modpack installed',
	},
	modpackInstalledText: {
		id: 'app.curseforge.install.modpack.text',
		defaultMessage: 'Created instance "{name}".',
	},
	releaseTag: { id: 'app.curseforge.release-type.release', defaultMessage: 'Release' },
	betaTag: { id: 'app.curseforge.release-type.beta', defaultMessage: 'Beta' },
	alphaTag: { id: 'app.curseforge.release-type.alpha', defaultMessage: 'Alpha' },
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		:on-hide="handleHide"
		width="560px"
		max-width="min(600px, 94vw)"
	>
		<div v-if="currentMod" class="flex flex-col gap-4">
			<div
				class="flex items-center gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3"
			>
				<Avatar :src="currentMod.iconUrl ?? undefined" :alt="currentMod.name" size="48px" />
				<div class="flex min-w-0 flex-1 flex-col gap-0.5">
					<span class="truncate font-semibold text-contrast">{{ currentMod.name }}</span>
					<span v-if="currentMod.authors.length > 0" class="truncate text-xs text-secondary">
						{{ currentMod.authors.join(', ') }}
					</span>
				</div>
				<span
					class="shrink-0 rounded-full border border-solid border-[#f16436]/40 bg-[#f16436]/15 px-2.5 py-0.5 text-xs font-semibold text-[#f16436]"
				>
					CurseForge
				</span>
			</div>

			<div v-if="isModpack" class="flex flex-col gap-1.5">
				<label class="text-xs font-semibold text-secondary">
					{{ formatMessage(messages.instanceName) }}
				</label>
				<input
					v-model="modpackInstanceName"
					type="text"
					class="rounded-xl border border-solid border-surface-5 bg-surface-2 px-3 py-2 text-sm text-contrast outline-none focus:border-brand"
				/>
			</div>

			<div v-else class="flex flex-col gap-1.5">
				<span class="text-xs font-semibold text-secondary">
					{{ formatMessage(messages.targetInstance) }}
				</span>
				<Combobox
					v-if="instanceOptions.length > 0"
					v-model="selectedInstanceId"
					:options="instanceOptions"
					:placeholder="formatMessage(messages.selectInstance)"
				/>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.noInstances) }}
				</p>
			</div>

			<div class="flex flex-col gap-1.5">
				<span class="text-xs font-semibold text-secondary">
					{{ formatMessage(messages.versionLabel) }}
				</span>
				<div v-if="loadingFiles" class="flex items-center gap-2 py-2 text-sm text-secondary">
					<SpinnerIcon class="size-4 text-brand motion-safe:animate-spin" />
				</div>
				<Combobox
					v-else-if="fileOptions.length > 0"
					v-model="selectedFileId"
					:options="fileOptions"
				/>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.noFiles) }}
				</p>
			</div>

			<label
				v-if="!isModpack && currentProjectType === 'mod'"
				class="flex cursor-pointer items-center gap-2 text-sm text-primary"
			>
				<Checkbox v-model="installDependencies" />
				<span>{{ formatMessage(messages.installDeps) }}</span>
			</label>

			<div
				v-if="manualUrl"
				class="flex flex-col gap-2 rounded-2xl border border-solid border-orange/40 bg-orange/10 p-3.5 text-sm"
			>
				<div class="flex items-center gap-2 font-semibold text-contrast">
					<TriangleAlertIcon class="size-4 shrink-0 text-orange" />
					<span>{{ formatMessage(messages.manualRequiredTitle) }}</span>
				</div>
				<p class="m-0 text-xs text-primary">
					{{ formatMessage(messages.manualRequiredBody) }}
				</p>
				<div>
					<Button type="colored" color="brand" size="sm" @click="openExternal(manualUrl)">
						<ExternalIcon />
						{{ formatMessage(messages.openCurseForgeFile) }}
					</Button>
				</div>
			</div>

			<div
				v-if="manualDeps.length > 0"
				class="flex flex-col gap-2 rounded-2xl border border-solid border-orange/40 bg-orange/10 p-3.5 text-xs"
			>
				<span class="font-semibold text-contrast">
					{{ formatMessage(messages.manualDepsHeading) }}
				</span>
				<div
					v-for="dep in manualDeps"
					:key="dep.fileId"
					class="flex items-center justify-between gap-2 rounded-xl bg-surface-2 px-3 py-2"
				>
					<span class="truncate font-medium text-contrast">{{ dep.title }}</span>
					<Button size="sm" @click="openExternal(dep.downloadPageUrl)">
						<ExternalIcon />
						CurseForge
					</Button>
				</div>
			</div>

			<div
				v-if="isModpack && installing && modpackStatusText"
				class="flex items-center gap-2 text-xs text-secondary"
			>
				<SpinnerIcon class="size-4 shrink-0 text-brand motion-safe:animate-spin" />
				<span class="truncate">{{ modpackStatusText }}</span>
			</div>

			<div
				v-if="modpackBlocked.length > 0"
				class="flex flex-col gap-2 rounded-2xl border border-solid border-orange/40 bg-orange/10 p-3.5 text-xs"
			>
				<div class="flex items-center justify-between gap-2">
					<span class="font-semibold text-contrast">
						{{ formatMessage(messages.modpackBlockedTitle) }}
					</span>
					<Button size="sm" type="colored" color="brand" @click="openAllBlockedModpackLinks">
						<ExternalIcon />
						{{ formatMessage(messages.openAllRemaining) }}
					</Button>
				</div>
				<div class="flex max-h-40 flex-col gap-1.5 overflow-y-auto">
					<div
						v-for="file in modpackBlocked"
						:key="file.path"
						class="flex items-center justify-between gap-2 rounded-xl bg-surface-2 px-2.5 py-1.5"
					>
						<span class="truncate text-contrast">{{ file.name }}</span>
						<CheckIcon v-if="modpackMatched.has(file.path)" class="size-4 shrink-0 text-green" />
						<Button
							v-else-if="file.curseforgeUrl"
							size="sm"
							@click="openExternal(file.curseforgeUrl)"
						>
							<ExternalIcon />
						</Button>
					</div>
				</div>
			</div>

			<div
				class="flex items-center justify-end gap-2 border-0 border-t border-solid border-surface-5 pt-3"
			>
				<Button
					type="colored"
					color="brand"
					:disabled="
						installing ||
						loadingFiles ||
						fileOptions.length === 0 ||
						(!isModpack && !selectedInstanceId)
					"
					@click="performInstall"
				>
					<SpinnerIcon v-if="installing" class="motion-safe:animate-spin" />
					<DownloadIcon v-else />
					{{ formatMessage(installing ? messages.installingButton : messages.installButton) }}
				</Button>
			</div>
		</div>
	</NewModal>
</template>
