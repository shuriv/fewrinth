<script setup lang="ts">
import {
	CheckIcon,
	CopyIcon,
	DownloadIcon,
	FileArchiveIcon,
	FolderOpenIcon,
	SpinnerIcon,
	UploadIcon,
} from '@modrinth/assets'
import {
	Button,
	Combobox,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { open, save } from '@tauri-apps/plugin-dialog'
import { computed, ref } from 'vue'

import { list as listInstances } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import { highlightInFolder } from '@/helpers/utils'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	copyWorldToInstance,
	exportWorldZip,
	getInstanceWorldsDetails,
	importWorldZip,
	type WorldDetailedInfo,
} from '@/platform/app-lib/fewrinth/commands'

const emit = defineEmits<{
	changed: []
}>()

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()
const queryClient = useQueryClient()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const instanceId = ref('')
const instanceName = ref('')
const worlds = ref<WorldDetailedInfo[]>([])
const otherInstances = ref<GameInstance[]>([])
const targetInstanceId = ref('')
const loading = ref(false)
const busyKey = ref<string | null>(null)
const copiedSeedFolder = ref<string | null>(null)

const targetInstanceOptions = computed(() =>
	otherInstances.value.map((inst) => ({
		value: inst.id,
		label: `${inst.name} (${inst.game_version} · ${inst.loader})`,
	})),
)

async function refresh() {
	if (!instanceId.value) return
	loading.value = true
	try {
		const [details, allInst] = await Promise.all([
			getInstanceWorldsDetails(instanceId.value),
			listInstances(),
		])
		worlds.value = details
		otherInstances.value = allInst
			.filter((inst) => inst.id !== instanceId.value)
			.sort((a, b) => a.name.localeCompare(b.name))
		if (!targetInstanceId.value && otherInstances.value.length > 0) {
			targetInstanceId.value = otherInstances.value[0].id
		}
	} catch (error) {
		handleError(error as Error)
	} finally {
		loading.value = false
	}
}

async function show(id: string, name?: string) {
	instanceId.value = id
	instanceName.value = name || id
	copiedSeedFolder.value = null
	modal.value?.show()
	await refresh()
}

async function copySeed(world: WorldDetailedInfo) {
	if (!world.seed) return
	await navigator.clipboard.writeText(world.seed)
	copiedSeedFolder.value = world.folderName
	addNotification({
		type: 'success',
		title: formatMessage(messages.seedCopiedTitle),
		text: world.seed,
	})
}

async function handleExportZip(world: WorldDetailedInfo) {
	if (busyKey.value) return
	const safe = world.folderName.replace(/[<>:"/\\|?*]/g, '_') || 'world'
	const dest = await save({
		defaultPath: `${safe}.zip`,
		filters: [{ name: 'Minecraft World ZIP', extensions: ['zip'] }],
	}).catch(handleError)
	if (!dest) return

	busyKey.value = `export:${world.folderName}`
	try {
		const size = await exportWorldZip(instanceId.value, world.folderName, dest)
		addNotification({
			type: 'success',
			title: formatMessage(messages.exportedTitle),
			text: `${world.levelName} (${formatBytes(size)})`,
		})
		void highlightInFolder(dest).catch(() => {})
	} catch (error) {
		handleError(error as Error)
	} finally {
		busyKey.value = null
	}
}

async function handleImportZip() {
	if (busyKey.value) return
	const picked = await open({
		multiple: false,
		directory: false,
		filters: [{ name: 'Minecraft World ZIP', extensions: ['zip'] }],
	}).catch(handleError)
	if (!picked || Array.isArray(picked)) return

	busyKey.value = 'import'
	try {
		const createdFolder = await importWorldZip(instanceId.value, picked)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.worlds(instanceId.value) })
		emit('changed')
		await refresh()
		addNotification({
			type: 'success',
			title: formatMessage(messages.importedTitle),
			text: createdFolder,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		busyKey.value = null
	}
}

async function handleCopyToInstance(world: WorldDetailedInfo) {
	if (busyKey.value || !targetInstanceId.value) return
	busyKey.value = `copy:${world.folderName}`
	try {
		const copiedFolder = await copyWorldToInstance(
			instanceId.value,
			world.folderName,
			targetInstanceId.value,
		)
		await queryClient.invalidateQueries({
			queryKey: instanceKeys.worlds(targetInstanceId.value),
		})
		const targetName =
			otherInstances.value.find((i) => i.id === targetInstanceId.value)?.name ??
			targetInstanceId.value
		addNotification({
			type: 'success',
			title: formatMessage(messages.copiedTitle),
			text: formatMessage(messages.copiedText, { world: copiedFolder, target: targetName }),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		busyKey.value = null
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: { id: 'app.world-tools.header', defaultMessage: 'World Manager — {name}' },
	importZip: { id: 'app.world-tools.import-zip', defaultMessage: 'Import world (.zip)' },
	empty: {
		id: 'app.world-tools.empty',
		defaultMessage: 'No singleplayer worlds found yet. Import a .zip world archive above.',
	},
	seedLabel: { id: 'app.world-tools.seed', defaultMessage: 'Seed' },
	copySeed: { id: 'app.world-tools.copy-seed', defaultMessage: 'Copy seed' },
	daysLabel: { id: 'app.world-tools.days', defaultMessage: 'Day {days}' },
	hardcoreBadge: { id: 'app.world-tools.hardcore', defaultMessage: 'Hardcore' },
	exportZip: { id: 'app.world-tools.export-zip', defaultMessage: 'Export .zip' },
	copyTargetLabel: {
		id: 'app.world-tools.copy-target',
		defaultMessage: 'Target instance for world copy:',
	},
	copyToInstance: { id: 'app.world-tools.copy-to-instance', defaultMessage: 'Copy to instance' },
	seedCopiedTitle: { id: 'app.world-tools.seed-copied', defaultMessage: 'World seed copied' },
	exportedTitle: { id: 'app.world-tools.exported', defaultMessage: 'World exported to .zip' },
	importedTitle: { id: 'app.world-tools.imported', defaultMessage: 'World imported' },
	copiedTitle: { id: 'app.world-tools.copied-title', defaultMessage: 'World copied' },
	copiedText: {
		id: 'app.world-tools.copied-text',
		defaultMessage: 'Copied "{world}" to {target}.',
	},
	gamemodeSurvival: { id: 'app.world-tools.gamemode.survival', defaultMessage: 'Survival' },
	gamemodeCreative: { id: 'app.world-tools.gamemode.creative', defaultMessage: 'Creative' },
	gamemodeAdventure: { id: 'app.world-tools.gamemode.adventure', defaultMessage: 'Adventure' },
	gamemodeSpectator: { id: 'app.world-tools.gamemode.spectator', defaultMessage: 'Spectator' },
})

function formatGameMode(mode: string): string {
	switch (mode.toLowerCase()) {
		case 'survival':
			return formatMessage(messages.gamemodeSurvival)
		case 'creative':
			return formatMessage(messages.gamemodeCreative)
		case 'adventure':
			return formatMessage(messages.gamemodeAdventure)
		case 'spectator':
			return formatMessage(messages.gamemodeSpectator)
		default:
			return mode
	}
}
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { name: instanceName })"
		width="740px"
		max-width="min(780px, 94vw)"
	>
		<div class="flex flex-col gap-4">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<div v-if="targetInstanceOptions.length > 0" class="flex flex-1 items-center gap-2 min-w-0">
					<span class="shrink-0 text-xs font-medium text-secondary">
						{{ formatMessage(messages.copyTargetLabel) }}
					</span>
					<Combobox
						v-model="targetInstanceId"
						:options="targetInstanceOptions"
						class="max-w-xs flex-1"
					/>
				</div>
				<Button
					type="colored"
					color="brand"
					size="sm"
					:disabled="busyKey !== null"
					@click="handleImportZip"
				>
					<SpinnerIcon v-if="busyKey === 'import'" class="motion-safe:animate-spin" />
					<UploadIcon v-else />
					{{ formatMessage(messages.importZip) }}
				</Button>
			</div>

			<div v-if="loading" class="flex items-center justify-center py-10">
				<SpinnerIcon class="size-6 text-brand motion-safe:animate-spin" />
			</div>

			<div
				v-else-if="worlds.length === 0"
				class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-8 text-center text-sm text-secondary"
			>
				{{ formatMessage(messages.empty) }}
			</div>

			<div v-else class="flex max-h-[56vh] flex-col gap-2.5 overflow-y-auto pr-1">
				<div
					v-for="world in worlds"
					:key="world.folderName"
					class="flex flex-col gap-2.5 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
				>
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div class="flex min-w-0 flex-col gap-1">
							<div class="flex flex-wrap items-center gap-2">
								<span class="text-sm font-bold text-contrast">{{ world.levelName }}</span>
								<span class="rounded-full bg-surface-4 px-2 py-0.5 text-[11px] text-primary">
									{{ formatGameMode(world.gameMode) }}
								</span>
								<span
									v-if="world.hardcore"
									class="rounded-full bg-highlight-red px-2 py-0.5 text-[11px] font-semibold text-brand-red"
								>
									{{ formatMessage(messages.hardcoreBadge) }}
								</span>
								<span
									v-if="world.versionName"
									class="rounded-full bg-surface-4 px-2 py-0.5 text-[11px] text-secondary"
								>
									MC {{ world.versionName }}
								</span>
							</div>
							<div class="flex flex-wrap items-center gap-3 text-xs text-secondary tabular-nums">
								<span>{{ formatBytes(world.sizeBytes) }}</span>
								<span v-if="world.dayCount !== null && world.dayCount !== undefined">
									{{ formatMessage(messages.daysLabel, { days: world.dayCount }) }}
								</span>
								<span class="font-mono opacity-80">{{ world.folderName }}</span>
							</div>
						</div>

						<div class="flex flex-wrap items-center gap-1.5">
							<Button
								size="sm"
								type="outlined"
								:disabled="busyKey !== null"
								@click="handleExportZip(world)"
							>
								<SpinnerIcon
									v-if="busyKey === `export:${world.folderName}`"
									class="motion-safe:animate-spin"
								/>
								<FileArchiveIcon v-else />
								{{ formatMessage(messages.exportZip) }}
							</Button>
							<Button
								v-if="targetInstanceOptions.length > 0"
								size="sm"
								type="outlined"
								:disabled="busyKey !== null"
								@click="handleCopyToInstance(world)"
							>
								<SpinnerIcon
									v-if="busyKey === `copy:${world.folderName}`"
									class="motion-safe:animate-spin"
								/>
								<FolderOpenIcon v-else />
								{{ formatMessage(messages.copyToInstance) }}
							</Button>
						</div>
					</div>

					<div
						v-if="world.seed"
						class="flex items-center justify-between gap-2 rounded-xl bg-surface-2 px-3 py-1.5 text-xs"
					>
						<div class="flex min-w-0 items-center gap-2">
							<span class="font-semibold text-secondary">
								{{ formatMessage(messages.seedLabel) }}:
							</span>
							<code class="truncate font-mono text-contrast">{{ world.seed }}</code>
						</div>
						<Button size="xs" type="quiet" @click="copySeed(world)">
							<CheckIcon v-if="copiedSeedFolder === world.folderName" class="text-green" />
							<CopyIcon v-else />
							<DownloadIcon class="hidden" />
							{{ formatMessage(messages.copySeed) }}
						</Button>
					</div>
				</div>
			</div>
		</div>
	</NewModal>
</template>
