<script setup lang="ts">
import {
	BugIcon,
	CheckIcon,
	CloudIcon,
	DownloadIcon,
	FolderOpenIcon,
	HistoryIcon,
	InfoIcon,
	IssuesIcon,
	PlusIcon,
	RefreshCwIcon,
	RotateCounterClockwiseIcon,
	SparklesIcon,
	SpinnerIcon,
	TrashIcon,
	TriangleAlertIcon,
	UploadIcon,
	WrenchIcon,
} from '@modrinth/assets'
import {
	Button,
	Checkbox,
	ConfirmModal,
	defineMessages,
	IconButton,
	injectNotificationManager,
	Input,
	Toggle,
	useFormatBytes,
	useFormatDateTime,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { open, save } from '@tauri-apps/plugin-dialog'
import { computed, onMounted, ref } from 'vue'

import { useAppEvent } from '@/composables/use-app-event'
import ModBisectModal from '@/features/bisect/mod-bisect-modal.vue'
import CrashDiagnosticsModal from '@/features/crash-diagnostics/crash-diagnostics-modal.vue'
import PackImportModal from '@/features/fewrinth-packs/pack-import-modal.vue'
import { get_by_instance_id } from '@/helpers/process'
import {
	check_instance_health,
	create_snapshot,
	delete_all_snapshots,
	delete_snapshot,
	export_instance_diagnostics,
	export_snapshot,
	get_snapshot_policy,
	import_snapshot,
	list_snapshots,
	prune_snapshots,
	restore_snapshot,
	set_global_snapshot_policy,
	set_instance_snapshot_policy,
	type SnapshotPolicy,
	type SnapshotPolicyView,
} from '@/helpers/snapshots'
import type { HealthIssueLevel, InstanceHealth, InstanceSnapshot } from '@/helpers/types'
import { highlightInFolder } from '@/helpers/utils'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	checkRemoteManifestUpdate,
	exportInstanceManifestJson,
	generateInstanceManifest,
	getRemoteManifestConfig,
	loadInstanceManifest,
	pullRemoteManifest,
	type RemoteManifestDiff,
	setRemoteManifestConfig,
} from '@/platform/app-lib/fewrinth/commands'

import { injectInstanceSettings } from './instance-settings-context'

const { instance, switchTab } = injectInstanceSettings()
const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()
const formatDateTime = useFormatDateTime({
	dateStyle: 'medium',
	timeStyle: 'short',
})
const queryClient = useQueryClient()

const restoreModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const deleteModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const deleteAllModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const pruneModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const packSyncModal = ref<InstanceType<typeof PackImportModal> | null>(null)
const crashModal = ref<InstanceType<typeof CrashDiagnosticsModal> | null>(null)
const bisectModal = ref<InstanceType<typeof ModBisectModal> | null>(null)

const manifestFilesCount = ref<number | null>(null)
const exportingManifest = ref(false)
const indexingManifest = ref(false)
const remoteManifestUrl = ref('')
const savingRemoteUrl = ref(false)
const checkingRemote = ref(false)
const pullingRemote = ref(false)
const remoteDiff = ref<RemoteManifestDiff | null>(null)

const policyView = ref<SnapshotPolicyView | null>(null)
const policyDraft = ref<SnapshotPolicy>({
	enabled: false,
	beforeLaunch: false,
	intervalDays: 0,
	maxKeep: 5,
})
const savingPolicy = ref(false)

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

const isMutatingSnapshots = computed(
	() =>
		creating.value ||
		restoring.value ||
		deleting.value ||
		deletingAll.value ||
		pruning.value ||
		importingSnapshot.value,
)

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
	restoreConfirmDescriptionNoSafety: {
		id: 'instance.settings.tabs.maintenance.snapshots.restore.description-no-safety',
		defaultMessage:
			'This will permanently replace the current instance files with “{name}” (created {date}) without creating a safety snapshot first.',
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
	analyzeCrash: {
		id: 'instance.settings.tabs.maintenance.diagnostics.analyze-crash',
		defaultMessage: 'Analyze crash',
	},
	runBisect: {
		id: 'instance.settings.tabs.maintenance.bisect',
		defaultMessage: 'Mod Bisect',
	},
	cloudSyncTitle: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.title',
		defaultMessage: 'Cloud fewrinth.json Sync (URL)',
	},
	cloudSyncPlaceholder: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.placeholder',
		defaultMessage: 'https://raw.githubusercontent.com/.../fewrinth.json',
	},
	cloudSyncSave: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.save',
		defaultMessage: 'Save URL',
	},
	cloudSyncCheck: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.check',
		defaultMessage: 'Check remote',
	},
	cloudSyncPull: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.pull',
		defaultMessage: 'Pull update',
	},
	cloudSyncSaved: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.saved',
		defaultMessage: 'Remote sync URL saved',
	},
	cloudSyncPulled: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.pulled',
		defaultMessage: 'Synced with remote manifest',
	},
	cloudSyncDiffSummary: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.diff',
		defaultMessage: '+{added} added · ~{updated} updated · -{removed} removed',
	},
	cloudSyncUpToDate: {
		id: 'instance.settings.tabs.maintenance.cloud-sync.up-to-date',
		defaultMessage: 'Instance matches the remote manifest.',
	},
	manifestTitle: {
		id: 'instance.settings.tabs.maintenance.manifest.title',
		defaultMessage: 'Portable manifest (fewrinth.json) & CAS',
	},
	manifestDescription: {
		id: 'instance.settings.tabs.maintenance.manifest.description',
		defaultMessage:
			'Export a lightweight fewrinth.json without bundling gigabytes of mods, or verify and hard-link assets via CAS.',
	},
	manifestStatusTracked: {
		id: 'instance.settings.tabs.maintenance.manifest.tracked',
		defaultMessage: 'Manifest tracks {count} file(s)',
	},
	manifestStatusNone: {
		id: 'instance.settings.tabs.maintenance.manifest.none',
		defaultMessage: 'No fewrinth.json generated yet for this instance.',
	},
	manifestExportJson: {
		id: 'instance.settings.tabs.maintenance.manifest.export-json',
		defaultMessage: 'Export fewrinth.json',
	},
	manifestIndexCas: {
		id: 'instance.settings.tabs.maintenance.manifest.index-cas',
		defaultMessage: 'Index into CAS',
	},
	manifestSyncCas: {
		id: 'instance.settings.tabs.maintenance.manifest.sync-cas',
		defaultMessage: 'Sync from manifest',
	},
	manifestExportedTitle: {
		id: 'instance.settings.tabs.maintenance.manifest.exported',
		defaultMessage: 'fewrinth.json exported',
	},
	manifestIndexedTitle: {
		id: 'instance.settings.tabs.maintenance.manifest.indexed',
		defaultMessage: 'Instance indexed into CAS',
	},
	autoSnapshotsTitle: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.title',
		defaultMessage: 'Automatic snapshots & retention',
	},
	autoSnapshotsDescription: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.description',
		defaultMessage:
			'Automatically back up before launch or on a schedule. Only automatic snapshots are pruned — manual snapshots are always kept.',
	},
	autoSnapshotsEnable: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.enable',
		defaultMessage: 'Enable automatic snapshots',
	},
	autoSnapshotsBeforeLaunch: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.before-launch',
		defaultMessage: 'Create snapshot before every launch',
	},
	autoSnapshotsInterval: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.interval-days',
		defaultMessage: 'Or every N days (0 = off)',
	},
	autoSnapshotsMaxKeep: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.max-keep',
		defaultMessage: 'Keep latest auto-snapshots',
	},
	autoSnapshotsSaveInstance: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.save-instance',
		defaultMessage: 'Save for this instance',
	},
	autoSnapshotsSaveGlobal: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.save-global',
		defaultMessage: 'Set as global default',
	},
	autoSnapshotsResetGlobal: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.reset-global',
		defaultMessage: 'Use global defaults',
	},
	autoSnapshotsUsingOverride: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.using-override',
		defaultMessage: 'Custom policy for this instance',
	},
	autoSnapshotsUsingGlobal: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.using-global',
		defaultMessage: 'Using global defaults',
	},
	autoSnapshotsSaved: {
		id: 'instance.settings.tabs.maintenance.auto-snapshots.saved',
		defaultMessage: 'Auto-snapshot policy saved',
	},
	autoBadge: {
		id: 'instance.settings.tabs.maintenance.snapshots.auto-badge',
		defaultMessage: 'Auto',
	},
})

function sanitizeExportFilename(name: string): string {
	const cleaned = Array.from(name, (ch) =>
		ch.charCodeAt(0) < 0x20 || /[<>:"/\\|?*]/.test(ch) ? '_' : ch,
	)
		.join('')
		.replace(/[. ]+$/g, '')
		.trim()
	return cleaned || 'snapshot'
}

const deleteConfirmDescription = computed(() =>
	selectedSnapshot.value
		? formatMessage(messages.deleteConfirmDescription, { name: selectedSnapshot.value.name })
		: '',
)

const restoreConfirmDescription = computed(() => {
	if (!selectedSnapshot.value) {
		return formatMessage(messages.restoreConfirmDescription)
	}
	const date = formatDateTime(new Date(selectedSnapshot.value.created))
	return formatMessage(
		safetyBackup.value
			? messages.restoreConfirmDescriptionNamed
			: messages.restoreConfirmDescriptionNoSafety,
		{
			name: selectedSnapshot.value.name,
			date,
		},
	)
})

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
		snapshots.value = await list_snapshots(instance.value.id)
	} catch (error) {
		handleError(error as Error)
	} finally {
		loadingSnapshots.value = false
	}
}

async function runHealthCheck() {
	if (checking.value) return
	checking.value = true
	healthError.value = null
	try {
		health.value = await check_instance_health(instance.value.id)
	} catch (error) {
		health.value = null
		healthError.value = error instanceof Error ? error.message : String(error)
	} finally {
		checking.value = false
	}
}

async function refreshRunning() {
	const processes = await get_by_instance_id(instance.value.id).catch(() => [])
	instanceRunning.value = processes.length > 0
}

async function exportDiagnostics() {
	if (exportingDiagnostics.value) return
	exportingDiagnostics.value = true
	try {
		const path = await export_instance_diagnostics(instance.value.id)
		addNotification({
			type: 'success',
			title: formatMessage(messages.diagnosticsExported),
			text: path,
		})
		highlightInFolder(path).catch(handleError)
	} catch (error) {
		handleError(error as Error)
	} finally {
		exportingDiagnostics.value = false
	}
}

async function createSnapshot() {
	if (isMutatingSnapshots.value) return
	creating.value = true
	try {
		const snapshot = await create_snapshot(
			instance.value.id,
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
		handleError(error as Error)
	} finally {
		creating.value = false
	}
}

async function importSnapshot() {
	if (isMutatingSnapshots.value) return
	const source = await open({
		multiple: false,
		directory: false,
		filters: [{ name: 'Fewrinth snapshot', extensions: ['zip'] }],
	}).catch(handleError)

	if (!source || Array.isArray(source)) return

	importingSnapshot.value = true
	try {
		const snapshot = await import_snapshot(instance.value.id, source)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotImported),
			text: snapshot.name,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		importingSnapshot.value = false
	}
}

async function exportSnapshot(snapshot: InstanceSnapshot) {
	const destination = await save({
		defaultPath: `${sanitizeExportFilename(snapshot.name)}.zip`,
		filters: [{ name: 'Fewrinth snapshot', extensions: ['zip'] }],
	}).catch(handleError)

	if (!destination) return

	try {
		await export_snapshot(instance.value.id, snapshot.id, destination)
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotExported),
			text: destination,
		})
	} catch (error) {
		handleError(error as Error)
	}
}

function confirmRestore(snapshot: InstanceSnapshot) {
	if (instanceRunning.value || isMutatingSnapshots.value) return
	selectedSnapshot.value = snapshot
	restoreModal.value?.show()
}

function confirmDelete(snapshot: InstanceSnapshot) {
	if (isMutatingSnapshots.value) return
	selectedSnapshot.value = snapshot
	deleteModal.value?.show()
}

async function restoreSelected() {
	if (!selectedSnapshot.value || isMutatingSnapshots.value) return

	restoring.value = true
	const snapshotName = selectedSnapshot.value.name
	try {
		const result = await restore_snapshot(
			instance.value.id,
			selectedSnapshot.value.id,
			safetyBackup.value,
		)
		await Promise.all([
			refreshSnapshots(),
			runHealthCheck(),
			queryClient.invalidateQueries({ queryKey: instanceKeys.all }),
			queryClient.invalidateQueries({ queryKey: ['linkedModpackInfo', instance.value.id] }),
		])
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotRestored),
			text: result.safety_backup
				? formatMessage(messages.safetyBackupCreated)
				: `${formatMessage(messages.snapshotRestored)}: ${snapshotName}`,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		restoring.value = false
		restoreModal.value?.hide()
		selectedSnapshot.value = null
	}
}

async function deleteSelected() {
	if (!selectedSnapshot.value || isMutatingSnapshots.value) return

	deleting.value = true
	const snapshotName = selectedSnapshot.value.name
	try {
		await delete_snapshot(instance.value.id, selectedSnapshot.value.id)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotDeleted),
			text: snapshotName,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		deleting.value = false
		deleteModal.value?.hide()
		selectedSnapshot.value = null
	}
}

function confirmDeleteAll() {
	if (isMutatingSnapshots.value) return
	deleteAllModal.value?.show()
}

async function deleteAllSelected() {
	if (isMutatingSnapshots.value) return
	deletingAll.value = true
	try {
		await delete_all_snapshots(instance.value.id)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.deleteAllDone),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		deletingAll.value = false
		deleteAllModal.value?.hide()
	}
}

function revealSnapshot(snapshot: InstanceSnapshot) {
	highlightInFolder(snapshot.path).catch(handleError)
}

function confirmPrune() {
	if (isMutatingSnapshots.value) return
	pruneModal.value?.show()
}

async function pruneSelected() {
	if (isMutatingSnapshots.value) return
	pruning.value = true
	try {
		const result = await prune_snapshots(instance.value.id, SNAPSHOT_RETENTION)
		await refreshSnapshots()
		addNotification({
			type: 'success',
			title: formatMessage(messages.snapshotsPruned, { count: result.deleted }),
		})
	} catch (error) {
		handleError(error as Error)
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
	java: 'instance.settings.tabs.java.label',
}

function issueActionLabel(action?: string) {
	if (action === 'installation') return formatMessage(messages.openInstallation)
	if (action === 'java') return formatMessage(messages.openJava)
	return formatMessage(messages.openSettings)
}

function goToIssueAction(action?: string) {
	if (!action) return
	switchTab?.(HEALTH_ACTION_TABS[action] ?? action)
}

useAppEvent('process', (event) => {
	if (event.instance_id === instance.value.id) {
		void refreshRunning()
	}
})

async function refreshManifestInfo() {
	try {
		const [manifest, remoteCfg] = await Promise.all([
			loadInstanceManifest(instance.value.id),
			getRemoteManifestConfig(instance.value.id),
		])
		manifestFilesCount.value = manifest ? manifest.files.length : null
		remoteManifestUrl.value = remoteCfg?.url ?? ''
	} catch {
		manifestFilesCount.value = null
	}
}

async function saveRemoteUrl() {
	if (savingRemoteUrl.value) return
	savingRemoteUrl.value = true
	try {
		await setRemoteManifestConfig(instance.value.id, remoteManifestUrl.value.trim() || null, true)
		remoteDiff.value = null
		addNotification({
			type: 'success',
			title: formatMessage(messages.cloudSyncSaved),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		savingRemoteUrl.value = false
	}
}

async function checkRemoteManifest() {
	if (checkingRemote.value || !remoteManifestUrl.value.trim()) return
	checkingRemote.value = true
	try {
		remoteDiff.value = await checkRemoteManifestUpdate(
			instance.value.id,
			remoteManifestUrl.value.trim(),
		)
	} catch (error) {
		handleError(error as Error)
	} finally {
		checkingRemote.value = false
	}
}

async function pullRemoteNow() {
	if (pullingRemote.value || !remoteManifestUrl.value.trim()) return
	pullingRemote.value = true
	try {
		const opId = `remote-pull-${Date.now()}`
		await pullRemoteManifest(instance.value.id, opId, () => {}, {
			urlOverride: remoteManifestUrl.value.trim(),
		})
		await refreshManifestInfo()
		remoteDiff.value = null
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.cloudSyncPulled),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		pullingRemote.value = false
	}
}

function openBisect() {
	void bisectModal.value?.show(instance.value.id, instance.value.name)
}

async function exportManifestJson() {
	if (exportingManifest.value) return
	const destination = await save({
		defaultPath: `${sanitizeExportFilename(instance.value.name)}.fewrinth.json`,
		filters: [{ name: 'Fewrinth manifest', extensions: ['json'] }],
	}).catch(handleError)

	if (!destination) return
	exportingManifest.value = true
	try {
		const manifest = await exportInstanceManifestJson(instance.value.id, destination)
		manifestFilesCount.value = manifest.files.length
		addNotification({
			type: 'success',
			title: formatMessage(messages.manifestExportedTitle),
			text: destination,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		exportingManifest.value = false
	}
}

async function indexIntoCas() {
	if (indexingManifest.value) return
	indexingManifest.value = true
	try {
		const manifest = await generateInstanceManifest(instance.value.id, true)
		manifestFilesCount.value = manifest.files.length
		addNotification({
			type: 'success',
			title: formatMessage(messages.manifestIndexedTitle),
			text: formatMessage(messages.manifestStatusTracked, { count: manifest.files.length }),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		indexingManifest.value = false
	}
}

function syncFromManifest() {
	void packSyncModal.value?.runSync(instance.value.id, instance.value.name)
}

async function refreshPolicy() {
	try {
		const view = await get_snapshot_policy(instance.value.id)
		policyView.value = view
		policyDraft.value = { ...view.effective }
	} catch {
		// Ignore policy fetch errors
	}
}

function normalizedPolicyDraft(): SnapshotPolicy {
	return {
		enabled: Boolean(policyDraft.value.enabled),
		beforeLaunch: Boolean(policyDraft.value.beforeLaunch),
		intervalDays: Math.max(
			0,
			Math.min(365, Math.round(Number(policyDraft.value.intervalDays) || 0)),
		),
		maxKeep: Math.max(1, Math.min(100, Math.round(Number(policyDraft.value.maxKeep) || 5))),
	}
}

async function saveInstancePolicy() {
	if (savingPolicy.value) return
	savingPolicy.value = true
	try {
		const view = await set_instance_snapshot_policy(instance.value.id, normalizedPolicyDraft())
		policyView.value = view
		policyDraft.value = { ...view.effective }
		addNotification({ type: 'success', title: formatMessage(messages.autoSnapshotsSaved) })
	} catch (error) {
		handleError(error as Error)
	} finally {
		savingPolicy.value = false
	}
}

async function saveGlobalPolicy() {
	if (savingPolicy.value) return
	savingPolicy.value = true
	try {
		await set_global_snapshot_policy(normalizedPolicyDraft())
		await refreshPolicy()
		addNotification({ type: 'success', title: formatMessage(messages.autoSnapshotsSaved) })
	} catch (error) {
		handleError(error as Error)
	} finally {
		savingPolicy.value = false
	}
}

async function resetInstancePolicy() {
	if (savingPolicy.value) return
	savingPolicy.value = true
	try {
		const view = await set_instance_snapshot_policy(instance.value.id, null)
		policyView.value = view
		policyDraft.value = { ...view.effective }
		addNotification({ type: 'success', title: formatMessage(messages.autoSnapshotsSaved) })
	} catch (error) {
		handleError(error as Error)
	} finally {
		savingPolicy.value = false
	}
}

function openCrashDiagnostics() {
	void crashModal.value?.openForInstance(instance.value.id, instance.value.name)
}

onMounted(() => {
	void Promise.all([
		refreshSnapshots(),
		runHealthCheck(),
		refreshRunning(),
		refreshManifestInfo(),
		refreshPolicy(),
	])
})
</script>

<template>
	<ConfirmModal
		ref="restoreModal"
		:title="formatMessage(messages.restoreConfirmTitle)"
		:description="restoreConfirmDescription"
		:proceed-label="formatMessage(messages.restore)"
		:proceed-icon="RotateCounterClockwiseIcon"
		:danger="true"
		:markdown="false"
		@proceed="restoreSelected"
	>
		<div class="mt-3">
			<Checkbox v-model="safetyBackup" :label="formatMessage(messages.safetyBackup)" />
		</div>
	</ConfirmModal>

	<ConfirmModal
		ref="deleteModal"
		:title="formatMessage(messages.deleteConfirmTitle)"
		:description="deleteConfirmDescription"
		:proceed-label="formatMessage(messages.delete)"
		:proceed-icon="TrashIcon"
		:danger="true"
		:markdown="false"
		@proceed="deleteSelected"
	/>

	<ConfirmModal
		ref="deleteAllModal"
		:title="formatMessage(messages.deleteAllConfirmTitle)"
		:description="deleteAllConfirmDescription"
		:proceed-label="formatMessage(messages.deleteAll)"
		:proceed-icon="TrashIcon"
		:danger="true"
		:markdown="false"
		@proceed="deleteAllSelected"
	/>

	<ConfirmModal
		ref="pruneModal"
		:title="formatMessage(messages.pruneConfirmTitle)"
		:description="pruneConfirmDescription"
		:proceed-label="formatMessage(messages.deleteOlder)"
		:proceed-icon="TrashIcon"
		:danger="true"
		:markdown="false"
		@proceed="pruneSelected"
	/>
	<PackImportModal ref="packSyncModal" />
	<CrashDiagnosticsModal ref="crashModal" />
	<ModBisectModal ref="bisectModal" />

	<div class="flex flex-col gap-6">
		<section class="flex flex-col gap-3">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="flex flex-col gap-0.5">
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.healthTitle) }}
					</h2>
					<p class="m-0 text-sm text-secondary">{{ healthSummary }}</p>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<Button size="md" native-type="button" @click="openCrashDiagnostics">
						<WrenchIcon aria-hidden="true" />
						{{ formatMessage(messages.analyzeCrash) }}
					</Button>
					<Button size="md" native-type="button" @click="openBisect">
						<BugIcon aria-hidden="true" />
						{{ formatMessage(messages.runBisect) }}
					</Button>
					<Button
						size="md"
						native-type="button"
						:disabled="exportingDiagnostics"
						@click="exportDiagnostics"
					>
						<SpinnerIcon v-if="exportingDiagnostics" class="animate-spin" aria-hidden="true" />
						<DownloadIcon v-else aria-hidden="true" />
						{{ formatMessage(messages.exportDiagnostics) }}
					</Button>
					<Button size="md" native-type="button" :disabled="checking" @click="runHealthCheck">
						<SpinnerIcon v-if="checking" class="animate-spin" aria-hidden="true" />
						<CheckIcon v-else aria-hidden="true" />
						{{ checking ? formatMessage(messages.checking) : formatMessage(messages.runCheck) }}
					</Button>
				</div>
			</div>

			<div
				v-if="healthError"
				class="rounded-2xl border border-solid border-brand-red/30 bg-highlight-red p-3.5 text-sm text-brand-red"
			>
				{{ formatMessage(messages.healthFailed) }} {{ healthError }}
			</div>

			<div
				v-else-if="health"
				class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<div
					class="flex flex-wrap items-center gap-3 text-xs font-medium text-secondary tabular-nums"
				>
					<span>{{ formatMessage(messages.enabledMods, { count: health.mod_count }) }}</span>
					<span v-if="health.disabled_mod_count > 0">
						· {{ formatMessage(messages.disabledMods, { count: health.disabled_mod_count }) }}
					</span>
				</div>

				<div v-if="health.issues.length === 0" class="flex items-start gap-2.5 text-sm">
					<CheckIcon class="mt-0.5 size-4 shrink-0 text-green" aria-hidden="true" />
					<span class="text-primary">{{ formatMessage(messages.healthOkDescription) }}</span>
				</div>

				<div v-else class="flex flex-col gap-2">
					<div
						v-for="issue in health.issues"
						:key="issue.code + issue.title"
						class="flex items-start justify-between gap-3 rounded-xl border border-solid border-surface-5 bg-surface-2 p-3"
					>
						<div class="flex min-w-0 items-start gap-2.5">
							<component
								:is="issueIcon(issue.level)"
								:class="['mt-0.5 size-4 shrink-0', issueColor(issue.level)]"
								aria-hidden="true"
							/>
							<div class="flex min-w-0 flex-col gap-0.5">
								<span class="text-sm font-semibold text-contrast">{{ issue.title }}</span>
								<span class="text-xs leading-relaxed text-secondary">{{ issue.description }}</span>
							</div>
						</div>
						<Button
							v-if="issue.action && switchTab"
							size="sm"
							native-type="button"
							class="shrink-0"
							@click="goToIssueAction(issue.action)"
						>
							{{ issueActionLabel(issue.action) }}
						</Button>
					</div>
				</div>
			</div>
		</section>

		<section class="flex flex-col gap-3">
			<div class="flex flex-col gap-0.5">
				<h2 class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.manifestTitle) }}
				</h2>
				<p class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.manifestDescription) }}
				</p>
			</div>
			<div
				class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<div class="flex flex-wrap items-center justify-between gap-3">
					<span class="text-xs font-medium text-secondary tabular-nums">
						{{
							manifestFilesCount !== null
								? formatMessage(messages.manifestStatusTracked, { count: manifestFilesCount })
								: formatMessage(messages.manifestStatusNone)
						}}
					</span>
					<div class="flex flex-wrap items-center gap-2">
						<Button
							size="sm"
							native-type="button"
							:disabled="indexingManifest"
							@click="indexIntoCas"
						>
							<SpinnerIcon v-if="indexingManifest" class="animate-spin" aria-hidden="true" />
							<SparklesIcon v-else aria-hidden="true" />
							{{ formatMessage(messages.manifestIndexCas) }}
						</Button>
						<Button
							size="sm"
							native-type="button"
							:disabled="manifestFilesCount === null"
							@click="syncFromManifest"
						>
							<RefreshCwIcon aria-hidden="true" />
							{{ formatMessage(messages.manifestSyncCas) }}
						</Button>
						<Button
							size="sm"
							type="colored"
							color="brand"
							native-type="button"
							:disabled="exportingManifest"
							@click="exportManifestJson"
						>
							<SpinnerIcon v-if="exportingManifest" class="animate-spin" aria-hidden="true" />
							<DownloadIcon v-else aria-hidden="true" />
							{{ formatMessage(messages.manifestExportJson) }}
						</Button>
					</div>
				</div>

				<div class="flex flex-col gap-2 border-0 border-t border-solid border-surface-5 pt-3">
					<span class="flex items-center gap-1.5 text-xs font-semibold text-contrast">
						<CloudIcon class="size-3.5 text-brand" aria-hidden="true" />
						{{ formatMessage(messages.cloudSyncTitle) }}
					</span>
					<div class="flex flex-wrap items-center gap-2">
						<Input
							v-model="remoteManifestUrl"
							type="url"
							wrapper-class="flex-1 min-w-[220px]"
							:placeholder="formatMessage(messages.cloudSyncPlaceholder)"
						/>
						<Button size="sm" type="outlined" :disabled="savingRemoteUrl" @click="saveRemoteUrl">
							{{ formatMessage(messages.cloudSyncSave) }}
						</Button>
						<Button
							size="sm"
							type="outlined"
							:disabled="checkingRemote || !remoteManifestUrl.trim()"
							@click="checkRemoteManifest"
						>
							<SpinnerIcon v-if="checkingRemote" class="animate-spin" />
							{{ formatMessage(messages.cloudSyncCheck) }}
						</Button>
						<Button
							size="sm"
							type="colored"
							color="brand"
							:disabled="pullingRemote || !remoteManifestUrl.trim()"
							@click="pullRemoteNow"
						>
							<SpinnerIcon v-if="pullingRemote" class="animate-spin" />
							<DownloadIcon v-else />
							{{ formatMessage(messages.cloudSyncPull) }}
						</Button>
					</div>
					<div
						v-if="remoteDiff"
						class="rounded-xl bg-surface-2 px-3 py-2 text-xs text-primary tabular-nums"
					>
						<template
							v-if="
								remoteDiff.added.length === 0 &&
								remoteDiff.updated.length === 0 &&
								remoteDiff.removed.length === 0
							"
						>
							{{ formatMessage(messages.cloudSyncUpToDate) }}
						</template>
						<template v-else>
							{{
								formatMessage(messages.cloudSyncDiffSummary, {
									added: remoteDiff.added.length,
									updated: remoteDiff.updated.length,
									removed: remoteDiff.removed.length,
								})
							}}
						</template>
					</div>
				</div>
			</div>
		</section>

		<section class="flex flex-col gap-3">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<div class="flex flex-col gap-0.5">
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.autoSnapshotsTitle) }}
					</h2>
					<p class="m-0 text-sm text-secondary">
						{{ formatMessage(messages.autoSnapshotsDescription) }}
					</p>
				</div>
				<span
					v-if="policyView"
					class="rounded-full bg-surface-4 px-2.5 py-0.5 text-xs font-medium text-secondary"
				>
					{{
						formatMessage(
							policyView.hasOverride
								? messages.autoSnapshotsUsingOverride
								: messages.autoSnapshotsUsingGlobal,
						)
					}}
				</span>
			</div>

			<div
				class="flex flex-col gap-4 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<div class="flex items-center justify-between gap-4">
					<label for="auto-snap-enabled" class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.autoSnapshotsEnable) }}
					</label>
					<Toggle id="auto-snap-enabled" v-model="policyDraft.enabled" />
				</div>

				<div
					class="flex flex-col gap-3.5 transition-opacity"
					:class="{ 'opacity-60': !policyDraft.enabled }"
					:inert="!policyDraft.enabled"
				>
					<div class="flex items-center justify-between gap-4">
						<label for="auto-snap-launch" class="text-sm text-primary">
							{{ formatMessage(messages.autoSnapshotsBeforeLaunch) }}
						</label>
						<Toggle id="auto-snap-launch" v-model="policyDraft.beforeLaunch" />
					</div>

					<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
						<div class="flex flex-col gap-1">
							<label for="auto-snap-interval" class="text-xs font-semibold text-secondary">
								{{ formatMessage(messages.autoSnapshotsInterval) }}
							</label>
							<Input
								id="auto-snap-interval"
								v-model="policyDraft.intervalDays"
								type="number"
								:min="0"
								:max="365"
								:disabled="policyDraft.beforeLaunch"
							/>
						</div>
						<div class="flex flex-col gap-1">
							<label for="auto-snap-keep" class="text-xs font-semibold text-secondary">
								{{ formatMessage(messages.autoSnapshotsMaxKeep) }}
							</label>
							<Input
								id="auto-snap-keep"
								v-model="policyDraft.maxKeep"
								type="number"
								:min="1"
								:max="100"
							/>
						</div>
					</div>
				</div>

				<div class="flex flex-wrap items-center justify-end gap-2">
					<Button
						v-if="policyView?.hasOverride"
						size="sm"
						type="quiet"
						native-type="button"
						:disabled="savingPolicy"
						@click="resetInstancePolicy"
					>
						{{ formatMessage(messages.autoSnapshotsResetGlobal) }}
					</Button>
					<Button
						size="sm"
						type="outlined"
						native-type="button"
						:disabled="savingPolicy"
						@click="saveGlobalPolicy"
					>
						{{ formatMessage(messages.autoSnapshotsSaveGlobal) }}
					</Button>
					<Button
						size="sm"
						type="colored"
						color="brand"
						native-type="button"
						:disabled="savingPolicy"
						@click="saveInstancePolicy"
					>
						{{ formatMessage(messages.autoSnapshotsSaveInstance) }}
					</Button>
				</div>
			</div>
		</section>

		<section class="flex flex-col gap-3">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<div class="flex flex-col gap-0.5">
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.snapshotsTitle) }}
					</h2>
					<p class="m-0 text-sm text-secondary">
						{{ formatMessage(messages.snapshotsDescription) }}
					</p>
				</div>
				<div v-if="snapshots.length > 0" class="flex flex-wrap items-center gap-2">
					<span class="text-xs font-medium text-secondary tabular-nums">{{
						snapshotsSummary
					}}</span>
					<Button
						v-if="pruneCount > 0"
						size="sm"
						native-type="button"
						:disabled="isMutatingSnapshots"
						@click="confirmPrune"
					>
						{{ formatMessage(messages.keepLatest, { count: SNAPSHOT_RETENTION }) }}
					</Button>
					<Button
						size="sm"
						color="red"
						native-type="button"
						:disabled="isMutatingSnapshots"
						@click="confirmDeleteAll"
					>
						<TrashIcon aria-hidden="true" />
						{{ formatMessage(messages.deleteAll) }}
					</Button>
				</div>
			</div>

			<form class="flex flex-wrap items-center gap-2" @submit.prevent="createSnapshot">
				<Input
					v-model="newSnapshotName"
					type="text"
					:placeholder="formatMessage(messages.snapshotNamePlaceholder)"
					:disabled="isMutatingSnapshots"
					wrapper-class="min-w-[14rem] flex-1"
				/>
				<Button type="colored" color="brand" native-type="submit" :disabled="isMutatingSnapshots">
					<SpinnerIcon v-if="creating" class="animate-spin" aria-hidden="true" />
					<PlusIcon v-else aria-hidden="true" />
					{{
						creating
							? formatMessage(messages.creatingSnapshot)
							: formatMessage(messages.createSnapshot)
					}}
				</Button>
				<Button native-type="button" :disabled="isMutatingSnapshots" @click="importSnapshot">
					<SpinnerIcon v-if="importingSnapshot" class="animate-spin" aria-hidden="true" />
					<UploadIcon v-else aria-hidden="true" />
					{{ formatMessage(messages.importSnapshot) }}
				</Button>
			</form>

			<div
				v-if="instanceRunning"
				class="flex items-center gap-2 rounded-xl border border-solid border-orange/30 bg-highlight-orange px-3.5 py-2.5 text-xs font-medium text-orange"
			>
				<TriangleAlertIcon class="size-4 shrink-0" aria-hidden="true" />
				<span>{{ formatMessage(messages.instanceRunningHint) }}</span>
			</div>

			<div
				v-if="loadingSnapshots"
				class="flex items-center gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-sm text-secondary"
			>
				<SpinnerIcon class="size-4 animate-spin" aria-hidden="true" />
				<span>{{ formatMessage(messages.loadingSnapshots) }}</span>
			</div>

			<div
				v-else-if="restoring"
				class="flex items-center gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-sm text-secondary"
			>
				<SpinnerIcon class="size-4 animate-spin text-brand" aria-hidden="true" />
				<span>{{ formatMessage(messages.restoring) }}</span>
			</div>

			<div
				v-else-if="snapshots.length === 0"
				class="flex items-start gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<HistoryIcon class="mt-0.5 size-5 shrink-0 text-secondary" aria-hidden="true" />
				<div class="flex flex-col gap-0.5">
					<span class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.noSnapshots) }}
					</span>
					<span class="text-xs text-secondary">
						{{ formatMessage(messages.noSnapshotsDescription) }}
					</span>
				</div>
			</div>

			<div v-else class="flex flex-col gap-2">
				<div
					v-for="snapshot in snapshots"
					:key="snapshot.id"
					class="flex items-center justify-between gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5 transition-colors hover:border-surface-5 hover:bg-surface-4"
				>
					<div class="flex min-w-0 flex-col gap-0.5">
						<div class="flex items-center gap-2">
							<span class="truncate text-sm font-semibold text-contrast">{{ snapshot.name }}</span>
							<span
								v-if="snapshot.auto"
								class="shrink-0 rounded-full bg-brand-highlight px-2 py-0.5 text-[10px] font-semibold text-brand"
							>
								{{ formatMessage(messages.autoBadge) }}
							</span>
						</div>
						<span class="text-xs text-secondary tabular-nums">
							{{ formatDateTime(new Date(snapshot.created)) }} · {{ formatBytes(snapshot.size) }}
						</span>
					</div>
					<div class="flex shrink-0 items-center gap-1.5">
						<IconButton
							v-tooltip="formatMessage(messages.revealInFolder)"
							type="quiet"
							:label="formatMessage(messages.revealInFolder)"
							:disabled="isMutatingSnapshots"
							@click="revealSnapshot(snapshot)"
						>
							<FolderOpenIcon aria-hidden="true" />
						</IconButton>
						<IconButton
							v-tooltip="formatMessage(messages.exportSnapshot)"
							type="quiet"
							:label="formatMessage(messages.exportSnapshot)"
							:disabled="isMutatingSnapshots"
							@click="exportSnapshot(snapshot)"
						>
							<DownloadIcon aria-hidden="true" />
						</IconButton>
						<Button
							size="sm"
							native-type="button"
							:disabled="isMutatingSnapshots || instanceRunning"
							@click="confirmRestore(snapshot)"
						>
							<RotateCounterClockwiseIcon aria-hidden="true" />
							{{ formatMessage(messages.restore) }}
						</Button>
						<IconButton
							v-tooltip="formatMessage(messages.delete)"
							type="quiet"
							color="red"
							:label="formatMessage(messages.delete)"
							:disabled="isMutatingSnapshots"
							@click="confirmDelete(snapshot)"
						>
							<TrashIcon aria-hidden="true" />
						</IconButton>
					</div>
				</div>
			</div>
		</section>
	</div>
</template>
