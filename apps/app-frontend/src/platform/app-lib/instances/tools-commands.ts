import { invoke } from '@tauri-apps/api/core'

export interface DiffContentEntry {
	key: string
	name: string
	fileName: string
	filePath: string
	projectType: string
	projectId?: string | null
	versionId?: string | null
	versionNumber?: string | null
	iconUrl?: string | null
	enabled: boolean
	size: number
}

export interface DiffContentMismatch {
	key: string
	name: string
	projectType: string
	left: DiffContentEntry
	right: DiffContentEntry
}

export interface DiffConfigEntry {
	path: string
	leftSize?: number | null
	rightSize?: number | null
}

export interface InstanceDiff {
	leftId: string
	leftName: string
	leftGameVersion: string
	leftLoader: string
	rightId: string
	rightName: string
	rightGameVersion: string
	rightLoader: string
	onlyInLeft: DiffContentEntry[]
	onlyInRight: DiffContentEntry[]
	differentVersion: DiffContentMismatch[]
	sameCount: number
	configsOnlyInLeft: DiffConfigEntry[]
	configsOnlyInRight: DiffConfigEntry[]
	configsDifferent: DiffConfigEntry[]
	configsSameCount: number
}

export interface TransferReport {
	contentCopied: number
	configsCopied: number
	skipped: number
}

export interface InstanceOutdatedItem {
	name: string
	fileName: string
	filePath: string
	projectType: string
	currentVersion?: string | null
	updateVersionId: string
	source: 'modrinth' | 'curseforge'
	cfProjectId?: number | null
	cfFileId?: number | null
}

export interface InstanceOutdatedSummary {
	instanceId: string
	instanceName: string
	gameVersion: string
	loader: string
	updates: Array<{
		project_path: string
		version_id: string
	}>
	items: InstanceOutdatedItem[]
}

export function diffInstances(leftId: string, rightId: string): Promise<InstanceDiff> {
	return invoke('plugin:instance|instance_diff', { leftId, rightId })
}

export function transferInstanceItems(
	sourceId: string,
	targetId: string,
	contentPaths: string[],
	configPaths: string[],
	overwrite = true,
): Promise<TransferReport> {
	return invoke('plugin:instance|instance_transfer_items', {
		sourceId,
		targetId,
		contentPaths,
		configPaths,
		overwrite,
	})
}

export function checkAllInstancesUpdates(): Promise<InstanceOutdatedSummary[]> {
	return invoke('plugin:instance|instance_check_all_updates')
}
