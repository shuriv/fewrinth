<script setup lang="ts">
import {
	CheckIcon,
	DownloadIcon,
	FolderOpenIcon,
	HistoryIcon,
	InfoIcon,
	IssuesIcon,
	PlusIcon,
	RotateCounterClockwiseIcon,
	SpinnerIcon,
	TrashIcon,
	TriangleAlertIcon,
	UploadIcon,
} from '@modrinth/assets'
import {
	ButtonStyled,
	Checkbox,
	defineMessages,
	injectNotificationManager,
	useVIntl,
} from '@modrinth/ui'
import { formatBytes } from '@modrinth/utils'
import { open, save } from '@tauri-apps/plugin-dialog'
import dayjs from 'dayjs'
import { computed, onUnmounted, ref } from 'vue'

import ConfirmModalWrapper from '@/components/ui/modal/ConfirmModalWrapper.vue'
import { process_listener } from '@/helpers/events'
import { get_by_profile_path } from '@/helpers/process'
import {
	check_instance_health,
	create_snapshot,
	delete_all_snapshots,
	delete_snapshot,
	export_instance_diagnostics,
	export_snapshot,
	import_snapshot,
	list_snapshots,
	prune_snapshots,
	restore_snapshot,
} from '@/helpers/snapshots'
import { highlightInFolder } from '@/helpers/utils'

import type {
	HealthIssueLevel,
	InstanceHealth,
	InstanceSettingsTabProps,
	InstanceSnapshot,
} from '../../../helpers/types'

const props = defineProps<InstanceSettingsTabProps>()
const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()

const restoreModal = ref()
const deleteModal = ref()
const deleteAllModal = ref()
const pruneModal = ref()

const health = ref<InstanceHealth | null>(null)
const healthError = ref<string | null>(null)
const checking = ref(false)
const exportingDiagnostics = ref(false)

const snapshots = ref<InstanceSnapshot[]>([])
const loadingSnapshots = ref(true)
const creating = ref(false)
const restoring = ref(false)
const deleting = ref(false)
const deletingAll = ref(false)
const pruning = ref(false)
const importingSnapshot = ref(false)
const instanceRunning = ref(false)
const SNAPSHOT_RETENTION = 10
const newSnapshotName = ref('')
const safetyBackup = ref(true)
const selectedSnapshot = ref<InstanceSnapshot | null>(null)

const messages = defineMessages({
	healthTitle: {
		id: 'instance.settings.tabs.maintenance.health.title',
		defaultMessage: 'Instance health',
	},
	healthDescription: {
		id: 'instance.settings.tabs.maintenance.health.description',
		defaultMessage:
			'Check for common problems like duplicate mods, a missing Java path, or an incomplete installation.',
	},
	runCheck: {
		id: 'instance.settings.tabs.maintenance.health.run-check',
		defaultMessage: 'Run check',
	},
	checking: {
		id: 'instance.settings.tabs.maintenance.health.checking',
		defaultMessage: 'Checking...',
	},
	healthOk: {
		id: 'instance.settings.tabs.maintenance.health.ok',
		defaultMessage: 'No problems found',
	},
	healthOkDescription: {
		id: 'instance.settings.tabs.maintenance.health.ok.description',
		defaultMessage:
			'This instance looks healthy. Snapshots are still a good idea before big changes.',
	},
	healthFailed: {
		id: 'instance.settings.tabs.maintenance.health.failed',
		defaultMessage: 'Health check failed:',
	},
	healthIssues: {
		id: 'instance.settings.tabs.maintenance.health.issues',
		defaultMessage: '{count} issue(s) found',
	},
	enabledMods: {
		id: 'instance.settings.tabs.maintenance.health.enabled-mods',
		defaultMessage: '{count} enabled mod(s)',
	},
	disabledMods: {
		id: 'instance.settings.tabs.maintenance.health.disabled-mods',
		defaultMessage: '{count} disabled',
	},
	snapshotsTitle: {
		id: 'instance.settings.tabs.maintenance.snapshots.title',
		defaultMessage: 'Snapshots',
	},
	snapshotsDescription: {
		id: 'instance.settings.tabs.maintenance.snapshots.description',
		defaultMessage:
			'Save a full copy of this instance before updating mods or changing your setup.',
	},
	snapshotNamePlaceholder: {
		id: 'instance.settings.tabs.maintenance.snapshots.name-placeholder',
		defaultMessage: 'Snapshot name (optional)',
	},
	createSnapshot: {
		id: 'instance.settings.tabs.maintenance.snapshots.create',
		defaultMessage: 'Create snapshot',
	},
	creatingSnapshot: {
		id: 'instance.settings.tabs.maintenance.snapshots.creating',
		defaultMessage: 'Creating...',
	},
	loadingSnapshots: {
		id: 'instance.settings.tabs.maintenance.snapshots.loading',
		defaultMessage: 'Loading snapshots...',
	},
	noSnapshots: {
		id: 'instance.settings.tabs.maintenance.snapshots.empty',
		defaultMessage: 'No snapshots yet',
	},
	noSnapshotsDescription: {
		id: 'instance.settings.tabs.maintenance.snapshots.empty.description',
		defaultMessage: 'Create one before a big modpack update so you can roll back safely.',
	},
	restore: {
		id: 'instance.settings.tabs.maintenance.snapshots.restore',
		defaultMessage: 'Restore',
	},
	restoring: {
		id: 'instance.settings.tabs.maintenance.snapshots.restoring',
		defaultMessage: 'Restoring snapshot...',
	},
	delete: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete',
		defaultMessage: 'Delete',
	},
	restoreConfirmTitle: {
		id: 'instance.settings.tabs.maintenance.snapshots.restore.title',
		defaultMessage: 'Restore this snapshot?',
	},
	restoreConfirmDescription: {
		id: 'instance.settings.tabs.maintenance.snapshots.restore.description',
		defaultMessage:
			'This will replace the current instance files with the snapshot. A safety snapshot of the current state will be created first.',
	},
	restoreConfirmDescriptionNamed: {
		id: 'instance.settings.tabs.maintenance.snapshots.restore.description-named',
		defaultMessage:
			'This will replace the current instance files with “{name}” (created {date}). A safety snapshot of the current state will be created first.',
	},
	deleteConfirmTitle: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete.title',
		defaultMessage: 'Delete this snapshot?',
	},
	deleteConfirmDescription: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete.description',
		defaultMessage: 'This permanently deletes “{name}”. The instance itself will not be changed.',
	},
	safetyBackup: {
		id: 'instance.settings.tabs.maintenance.snapshots.safety-backup',
		defaultMessage: 'Create a safety snapshot before restoring',
	},
	snapshotCreated: {
		id: 'instance.settings.tabs.maintenance.snapshots.created',
		defaultMessage: 'Snapshot created',
	},
	snapshotRestored: {
		id: 'instance.settings.tabs.maintenance.snapshots.restored',
		defaultMessage: 'Snapshot restored',
	},
	snapshotDeleted: {
		id: 'instance.settings.tabs.maintenance.snapshots.deleted',
		defaultMessage: 'Snapshot deleted',
	},
	safetyBackupCreated: {
		id: 'instance.settings.tabs.maintenance.snapshots.safety-backup-created',
		defaultMessage: 'A safety snapshot of the previous state was created.',
	},
	deleteAll: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete-all',
		defaultMessage: 'Delete all',
	},
	deleteAllConfirmTitle: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete-all.title',
		defaultMessage: 'Delete all snapshots?',
	},
	deleteAllConfirmDescription: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete-all.description',
		defaultMessage:
			'This permanently deletes all {count} snapshots for this instance. The instance itself will not be changed.',
	},
	deleteAllDone: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete-all.done',
		defaultMessage: 'All snapshots deleted',
	},
	keepLatest: {
		id: 'instance.settings.tabs.maintenance.snapshots.keep-latest',
		defaultMessage: 'Keep latest {count}',
	},
	deleteOlder: {
		id: 'instance.settings.tabs.maintenance.snapshots.delete-older',
		defaultMessage: 'Delete older',
	},
	pruneConfirmTitle: {
		id: 'instance.settings.tabs.maintenance.snapshots.prune.title',
		defaultMessage: 'Delete older snapshots?',
	},
	pruneConfirmDescription: {
		id: 'instance.settings.tabs.maintenance.snapshots.prune.description',
		defaultMessage:
			'This keeps the {keep} most recent snapshots and permanently deletes the other {count} ({size}).',
	},
	snapshotsPruned: {
		id: 'instance.settings.tabs.maintenance.snapshots.pruned',
		defaultMessage: 'Deleted {count} old snapshot(s)',
	},
	importSnapshot: {
		id: 'instance.settings.tabs.maintenance.snapshots.import',
		defaultMessage: 'Import snapshot',
	},
	exportSnapshot: {
		id: 'instance.settings.tabs.maintenance.snapshots.export',
		defaultMessage: 'Export snapshot',
	},
	snapshotImported: {
		id: 'instance.settings.tabs.maintenance.snapshots.imported',
		defaultMessage: 'Snapshot imported',
	},
	snapshotExported: {
		id: 'instance.settings.tabs.maintenance.snapshots.exported',
		defaultMessage: 'Snapshot exported',
	},
	revealInFolder: {
		id: 'instance.settings.tabs.maintenance.snapshots.reveal',
		defaultMessage: 'Show in folder',
	},
	snapshotsSummary: {
		id: 'instance.settings.tabs.maintenance.snapshots.summary',
		defaultMessage: '{count} snapshot(s) · {size}',
	},
	exportDiagnostics: {
		id: 'instance.settings.tabs.maintenance.diagnostics.export',
		defaultMessage: 'Export diagnostics',
	},
	diagnosticsExported: {
		id: 'instance.settings.tabs.maintenance.diagnostics.exported',
		defaultMessage: 'Diagnostics report saved',
	},
	instanceRunningHint: {
		id: 'instance.settings.tabs.maintenance.snapshots.instance-running',
		defaultMessage: 'Stop the instance before restoring a snapshot.',
	},
	openInstallation: {
		id: 'instance.settings.tabs.maintenance.health.open-installation',
		defaultMessage: 'Open Installation',
	},
	openJava: {
		id: 'instance.settings.tabs.maintenance.health.open-java',
		defaultMessage: 'Open Java settings',
	},
	openSettings: {
		id: 'instance.settings.tabs.maintenance.health.open-settings',
		defaultMessage: 'Open settings',
	},
})

const deleteConfirmDescription = computed(() =>
	selectedSnapshot.value
		? formatMessage(messages.deleteConfirmDescription, { name: selectedSnapshot.value.name })
		: '',
)

const restoreConfirmDescription = computed(() =>
	selectedSnapshot.value
		? formatMessage(messages.restoreConfirmDescriptionNamed, {
				name: selectedSnapshot.value.name,
				date: dayjs(selectedSnapshot.value.created).format('MMM D, YYYY [at] h:mm A'),
			})
		: formatMessage(messages.restoreConfirmDescription),
)

const deleteAllConfirmDescription = computed(() =>
	formatMessage(messages.deleteAllConfirmDescription, { count: snapshots.value.length }),
)

const snapshotsSize = computed(() =>
	snapshots.value.reduce((total, snapshot) => total + snapshot.size, 0),
)

const pruneCandidates = computed(() => snapshots.value.slice(SNAPSHOT_RETENTION))
const pruneCount = computed(() => pruneCandidates.value.length)
const pruneSize = computed(() =>
	pruneCandidates.value.reduce((total, snapshot) => total + snapshot.size, 0),
)
const pruneConfirmDescription = computed(() =>
	formatMessage(messages.pruneConfirmDescription, {
		keep: SNAPSHOT_RETENTION,
		count: pruneCount.value,
		size: formatBytes(pruneSize.value),
	}),
)

const snapshotsSummary = computed(() =>
	formatMessage(messages.snapshotsSummary, {
		count: snapshots.value.length,
		size: formatBytes(snapshotsSize.value),
	}),
)

const healthSummary = computed(() => {
	if (!health.value) return formatMessage(messages.healthDescription)
	if (health.value.issues.length === 0) return formatMessage(messages.healthOk)
	return formatMessage(messages.healthIssues, { count: health.value.issues.length })
})

async function refreshSnapshots() {
	loadingSnapshots.value = true
	try {
		snapshots.value = await list_snapshots(props.instance.path)
	} catch (error) {
		handleError(error)
	} finally {
		loadingSnapshots.value = false
	}
}

async function runHealthCheck() {
	checking.value = true
	healthError.value = null
	try {
		health.value = await check_instance_health(props.instance.path)
	} catch (error) {
		health.value = null
		healthError.value = error instanceof Error ? error.message : String(error)
	} finally {
		checking.value = false
	}
}

async function refreshRunning() {
	const processes = await get_by_profile_path(props.instance.path).catch(() => [])
	instanceRunning.value = processes.length > 0
}

async function exportDiagnostics() {
	exportingDiagnostics.value = true
	try {
		const path = await export_instance_diagnostics(props.instance.path)
		addNotification({
			type: 'success',
			title: formatMessage(messages.diagnosticsExported),
			text: path,
		})
		highlightInFolder(path).catch(handleError)
	} catch (error) {
		handleError(error)
	} finally {
		exportingDiagnostics.value = false
	}
}

async function createSnapshot() {
	creating.value = true
	try {
		const snapshot = await create_snapshot(
			props.instance.path,
			newSnapshotName.value.trim() || undefined,
		)
		newSnapshotName.value = ''
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotCreated),
			text: snapshot.name,
		})
	} catch (error) {
		handleError(error)
	} finally {
		creating.value = false
	}
}

async function importSnapshot() {
	const source = await open({
		multiple: false,
		directory: false,
		filters: [{ name: 'Fewrinth snapshot', extensions: ['zip'] }],
	}).catch(handleError)

	if (!source || Array.isArray(source)) return

	importingSnapshot.value = true
	try {
		const snapshot = await import_snapshot(props.instance.path, source)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotImported),
			text: snapshot.name,
		})
	} catch (error) {
		handleError(error)
	} finally {
		importingSnapshot.value = false
	}
}

async function exportSnapshot(snapshot: InstanceSnapshot) {
	const destination = await save({
		defaultPath: `${snapshot.name}.zip`,
		filters: [{ name: 'Fewrinth snapshot', extensions: ['zip'] }],
	}).catch(handleError)

	if (!destination) return

	try {
		await export_snapshot(props.instance.path, snapshot.id, destination)
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotExported),
			text: destination,
		})
	} catch (error) {
		handleError(error)
	}
}

function confirmRestore(snapshot: InstanceSnapshot) {
	selectedSnapshot.value = snapshot
	restoreModal.value?.show()
}

function confirmDelete(snapshot: InstanceSnapshot) {
	selectedSnapshot.value = snapshot
	deleteModal.value?.show()
}

async function restoreSelected() {
	if (!selectedSnapshot.value) return

	restoring.value = true
	const snapshotName = selectedSnapshot.value.name
	try {
		const result = await restore_snapshot(
			props.instance.path,
			selectedSnapshot.value.id,
			safetyBackup.value,
		)
		await Promise.all([refreshSnapshots(), runHealthCheck()])
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotRestored),
			text: result.safety_backup
				? formatMessage(messages.safetyBackupCreated)
				: formatMessage(messages.snapshotRestored) + ': ' + snapshotName,
		})
	} catch (error) {
		handleError(error)
	} finally {
		restoring.value = false
		restoreModal.value?.hide()
		selectedSnapshot.value = null
	}
}

async function deleteSelected() {
	if (!selectedSnapshot.value) return

	deleting.value = true
	const snapshotName = selectedSnapshot.value.name
	try {
		await delete_snapshot(props.instance.path, selectedSnapshot.value.id)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotDeleted),
			text: snapshotName,
		})
	} catch (error) {
		handleError(error)
	} finally {
		deleting.value = false
		deleteModal.value?.hide()
		selectedSnapshot.value = null
	}
}

function confirmDeleteAll() {
	deleteAllModal.value?.show()
}

async function deleteAllSelected() {
	deletingAll.value = true
	try {
		await delete_all_snapshots(props.instance.path)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.deleteAllDone),
		})
	} catch (error) {
		handleError(error)
	} finally {
		deletingAll.value = false
		deleteAllModal.value?.hide()
	}
}

function revealSnapshot(snapshot: InstanceSnapshot) {
	highlightInFolder(snapshot.path).catch(handleError)
}

function confirmPrune() {
	pruneModal.value?.show()
}

async function pruneSelected() {
	pruning.value = true
	try {
		const result = await prune_snapshots(props.instance.path, SNAPSHOT_RETENTION)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotsPruned, { count: result.deleted }),
		})
	} catch (error) {
		handleError(error)
	} finally {
		pruning.value = false
		pruneModal.value?.hide()
	}
}

function issueColor(level: HealthIssueLevel) {
	if (level === 'error') return 'text-brand-red'
	if (level === 'warning') return 'text-orange'
	return 'text-secondary'
}

function issueIcon(level: HealthIssueLevel) {
	if (level === 'error') return IssuesIcon
	if (level === 'warning') return TriangleAlertIcon
	return InfoIcon
}

const HEALTH_ACTION_TABS: Record<string, string> = {
	installation: 'instance.settings.tabs.installation',
	java: 'instance.settings.tabs.java',
}

function issueActionLabel(action?: string) {
	if (action === 'installation') return formatMessage(messages.openInstallation)
	if (action === 'java') return formatMessage(messages.openJava)
	return formatMessage(messages.openSettings)
}

function goToIssueAction(action?: string) {
	if (!action) return
	props.switchTab?.(HEALTH_ACTION_TABS[action] ?? action)
}

await Promise.all([refreshSnapshots(), runHealthCheck(), refreshRunning()])

const unlistenProcesses = await process_listener(() => {
	refreshRunning()
})
onUnmounted(() => unlistenProcesses())
</script>

<template>
	<ConfirmModalWrapper
		ref="restoreModal"
		:title="formatMessage(messages.restoreConfirmTitle)"
		:description="restoreConfirmDescription"
		:proceed-icon="RotateCounterClockwiseIcon"
		:proceed-label="formatMessage(messages.restore)"
		:show-ad-on-close="false"
		@proceed="restoreSelected"
	/>
	<ConfirmModalWrapper
		ref="deleteModal"
		:title="formatMessage(messages.deleteConfirmTitle)"
		:description="deleteConfirmDescription"
		:proceed-icon="TrashIcon"
		:proceed-label="formatMessage(messages.delete)"
		:show-ad-on-close="false"
		@proceed="deleteSelected"
	/>
	<ConfirmModalWrapper
		ref="deleteAllModal"
		:title="formatMessage(messages.deleteAllConfirmTitle)"
		:description="deleteAllConfirmDescription"
		:proceed-icon="TrashIcon"
		:proceed-label="formatMessage(messages.deleteAll)"
		:show-ad-on-close="false"
		@proceed="deleteAllSelected"
	/>
	<ConfirmModalWrapper
		ref="pruneModal"
		:title="formatMessage(messages.pruneConfirmTitle)"
		:description="pruneConfirmDescription"
		:proceed-icon="TrashIcon"
		:proceed-label="formatMessage(messages.deleteOlder)"
		:show-ad-on-close="false"
		@proceed="pruneSelected"
	/>

	<div>
		<h2 class="m-0 mb-1 text-lg font-extrabold text-contrast">
			{{ formatMessage(messages.healthTitle) }}
		</h2>
		<p class="m-0">
			{{ formatMessage(messages.healthDescription) }}
		</p>

		<div class="mt-3 rounded-2xl bg-bg p-4">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="flex items-center gap-2">
					<SpinnerIcon v-if="checking" class="h-5 w-5 animate-spin text-secondary" />
					<CheckIcon v-else-if="health && health.issues.length === 0" class="h-5 w-5 text-green" />
					<TriangleAlertIcon v-else-if="health" class="h-5 w-5 text-orange" />
					<IssuesIcon v-else class="h-5 w-5 text-brand-red" />
					<div>
						<div class="font-semibold">{{ healthSummary }}</div>
						<div v-if="health" class="text-sm text-secondary">
							{{ formatMessage(messages.enabledMods, { count: health.mod_count }) }}
							<template v-if="health.disabled_mod_count > 0">
								· {{ formatMessage(messages.disabledMods, { count: health.disabled_mod_count }) }}
							</template>
						</div>
					</div>
				</div>
				<div class="flex items-center gap-2">
					<ButtonStyled type="outlined">
						<button :disabled="exportingDiagnostics" @click="exportDiagnostics">
							<SpinnerIcon v-if="exportingDiagnostics" class="animate-spin" />
							<DownloadIcon v-else />
							{{ formatMessage(messages.exportDiagnostics) }}
						</button>
					</ButtonStyled>
					<ButtonStyled color="brand" type="outlined">
						<button :disabled="checking" @click="runHealthCheck">
							<SpinnerIcon v-if="checking" class="animate-spin" />
							<RotateCounterClockwiseIcon v-else />
							{{ checking ? formatMessage(messages.checking) : formatMessage(messages.runCheck) }}
						</button>
					</ButtonStyled>
				</div>
			</div>

			<p v-if="healthError" class="m-0 mt-3 text-sm text-brand-red">
				{{ formatMessage(messages.healthFailed) }} {{ healthError }}
			</p>

			<div v-if="health && health.issues.length > 0" class="mt-3 flex flex-col gap-2">
				<div
					v-for="issue in health.issues"
					:key="issue.code"
					class="rounded-xl border border-solid border-button-border bg-bg-raised p-3"
				>
					<div class="flex items-center gap-2 font-semibold">
						<component
							:is="issueIcon(issue.level)"
							class="h-4 w-4"
							:class="issueColor(issue.level)"
						/>
						{{ issue.title }}
					</div>
					<p class="m-0 mt-1 text-sm text-secondary">{{ issue.description }}</p>
					<ButtonStyled v-if="issue.action && props.switchTab" type="outlined" class="mt-2">
						<button @click="goToIssueAction(issue.action)">
							{{ issueActionLabel(issue.action) }}
						</button>
					</ButtonStyled>
				</div>
			</div>

			<p v-else-if="health && !checking" class="m-0 mt-3 text-sm text-secondary">
				{{ formatMessage(messages.healthOkDescription) }}
			</p>
		</div>

		<div class="mt-6 flex flex-wrap items-end justify-between gap-3">
			<div>
				<h2 class="m-0 text-lg font-extrabold text-contrast">
					{{ formatMessage(messages.snapshotsTitle) }}
				</h2>
				<p class="m-0">
					{{ formatMessage(messages.snapshotsDescription) }}
				</p>
			</div>
			<div v-if="snapshots.length > 0" class="flex items-center gap-2">
				<span class="text-sm text-secondary">{{ snapshotsSummary }}</span>
				<ButtonStyled v-if="pruneCount > 0" type="outlined">
					<button :disabled="pruning || deletingAll || restoring || deleting" @click="confirmPrune">
						<SpinnerIcon v-if="pruning" class="animate-spin" />
						<HistoryIcon v-else />
						{{ formatMessage(messages.keepLatest, { count: SNAPSHOT_RETENTION }) }}
					</button>
				</ButtonStyled>
				<ButtonStyled color="red" type="outlined">
					<button :disabled="deletingAll || restoring || deleting" @click="confirmDeleteAll">
						<SpinnerIcon v-if="deletingAll" class="animate-spin" />
						<TrashIcon v-else />
						{{ formatMessage(messages.deleteAll) }}
					</button>
				</ButtonStyled>
			</div>
		</div>

		<div class="mt-3 flex gap-2">
			<input
				v-model="newSnapshotName"
				type="text"
				class="min-w-0 flex-1"
				:placeholder="formatMessage(messages.snapshotNamePlaceholder)"
				:disabled="creating"
				@keydown.enter="createSnapshot"
			/>
			<ButtonStyled color="brand">
				<button :disabled="creating" @click="createSnapshot">
					<SpinnerIcon v-if="creating" class="animate-spin" />
					<PlusIcon v-else />
					{{
						creating
							? formatMessage(messages.creatingSnapshot)
							: formatMessage(messages.createSnapshot)
					}}
				</button>
			</ButtonStyled>
			<ButtonStyled type="outlined">
				<button :disabled="importingSnapshot" @click="importSnapshot">
					<SpinnerIcon v-if="importingSnapshot" class="animate-spin" />
					<UploadIcon v-else />
					{{ formatMessage(messages.importSnapshot) }}
				</button>
			</ButtonStyled>
		</div>

		<Checkbox v-model="safetyBackup" :label="formatMessage(messages.safetyBackup)" class="mt-3" />

		<p v-if="instanceRunning" class="m-0 mt-3 text-sm text-orange">
			{{ formatMessage(messages.instanceRunningHint) }}
		</p>

		<div v-if="restoring" class="mt-3 flex items-center gap-2 text-sm text-secondary">
			<SpinnerIcon class="h-4 w-4 animate-spin" />
			{{ formatMessage(messages.restoring) }}
		</div>

		<div v-if="loadingSnapshots" class="mt-3 flex items-center gap-2 text-sm text-secondary">
			<SpinnerIcon class="h-4 w-4 animate-spin" />
			{{ formatMessage(messages.loadingSnapshots) }}
		</div>

		<div v-else-if="snapshots.length === 0" class="mt-3 rounded-2xl bg-bg p-4">
			<p class="m-0 font-semibold">{{ formatMessage(messages.noSnapshots) }}</p>
			<p class="m-0 mt-1 text-sm text-secondary">
				{{ formatMessage(messages.noSnapshotsDescription) }}
			</p>
		</div>

		<div v-else class="mt-3 flex flex-col gap-2">
			<div
				v-for="snapshot in snapshots"
				:key="snapshot.id"
				class="flex items-center justify-between gap-3 rounded-2xl bg-bg p-3"
			>
				<div class="min-w-0">
					<div class="truncate font-semibold">{{ snapshot.name }}</div>
					<div class="text-sm text-secondary">
						{{ dayjs(snapshot.created).format('MMM D, YYYY [at] h:mm A') }} ·
						{{ formatBytes(snapshot.size) }}
					</div>
				</div>
				<div class="flex shrink-0 gap-1">
					<ButtonStyled type="transparent">
						<button
							:aria-label="formatMessage(messages.exportSnapshot)"
							:disabled="restoring || deleting"
							@click="exportSnapshot(snapshot)"
						>
							<DownloadIcon />
						</button>
					</ButtonStyled>
					<ButtonStyled type="transparent">
						<button
							:aria-label="formatMessage(messages.revealInFolder)"
							:disabled="restoring || deleting"
							@click="revealSnapshot(snapshot)"
						>
							<FolderOpenIcon />
						</button>
					</ButtonStyled>
					<ButtonStyled color="brand" type="transparent">
						<button
							:disabled="restoring || deleting || instanceRunning"
							@click="confirmRestore(snapshot)"
						>
							<SpinnerIcon
								v-if="restoring && selectedSnapshot?.id === snapshot.id"
								class="animate-spin"
							/>
							<RotateCounterClockwiseIcon v-else />
							{{ formatMessage(messages.restore) }}
						</button>
					</ButtonStyled>
					<ButtonStyled color="red" type="transparent">
						<button
							:aria-label="formatMessage(messages.delete)"
							:disabled="restoring || deleting"
							@click="confirmDelete(snapshot)"
						>
							<SpinnerIcon
								v-if="deleting && selectedSnapshot?.id === snapshot.id"
								class="animate-spin"
							/>
							<TrashIcon v-else />
						</button>
					</ButtonStyled>
				</div>
			</div>
		</div>
	</div>
</template>
