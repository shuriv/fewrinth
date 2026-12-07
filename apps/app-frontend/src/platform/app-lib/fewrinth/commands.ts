import { Channel, invoke } from '@tauri-apps/api/core'

export interface CasUsageSummary {
	objects: number
	totalBytes: number
	referencedObjects: number
	referencedBytes: number
	unreferencedObjects: number
	unreferencedBytes: number
	dedupSavedBytes: number
	totalLinks: number
	manifestInstances: number
}

export interface CasGcReport {
	removed: number
	freedBytes: number
	tmpFreedBytes: number
}

export interface CasIndexReport {
	instancesIndexed: number
	filesIndexed: number
	hardLinked: number
	summary: CasUsageSummary
}

export interface FewrinthManifest {
	formatVersion: number
	name?: string | null
	gameVersion?: string | null
	loader?: string | null
	loaderVersion?: string | null
	shared?: {
		config?: boolean
		saves?: boolean
	}
	files: Array<{
		path: string
		sha512?: string | null
		sha1?: string | null
		fileSize: number
		side?: 'both' | 'client' | 'server'
		cas?: boolean
	}>
}

export interface BlockedFileInfo {
	path: string
	name: string
	curseforgeUrl?: string | null
}

export type ManifestApplyEvent =
	| { type: 'waitingForDownloads'; files: BlockedFileInfo[] }
	| { type: 'downloadMatched'; path: string; name: string }
	| { type: 'fetched'; path: string; hash: string; sourceIndex: number }
	| { type: 'linked'; path: string }
	| { type: 'copied'; path: string }
	| { type: 'skipped'; path: string; reason: string }
	| { type: 'failed'; path: string; error: string }

export interface ManifestApplyReport {
	fetched: number
	linked: number
	copied: number
	skipped: number
	failed: string[]
}

export interface ManifestImportResult {
	instanceId: string
	instanceName: string
	report: ManifestApplyReport
	overridesCopied: number
}

export function getCasUsageSummary(): Promise<CasUsageSummary> {
	return invoke('plugin:fewrinth|cas_usage_summary')
}

export function runCasGc(minAgeSecs = 0): Promise<CasGcReport> {
	return invoke('plugin:fewrinth|cas_gc', { minAgeSecs })
}

export function indexAllInstancesIntoCas(): Promise<CasIndexReport> {
	return invoke('plugin:fewrinth|cas_index_all_instances')
}

export function loadInstanceManifest(instanceId: string): Promise<FewrinthManifest | null> {
	return invoke('plugin:fewrinth|manifest_load_for_instance', { instanceId })
}

export function generateInstanceManifest(
	instanceId: string,
	linkIntoCas = true,
): Promise<FewrinthManifest> {
	return invoke('plugin:fewrinth|manifest_generate_for_instance', { instanceId, linkIntoCas })
}

export function exportInstanceManifestJson(
	instanceId: string,
	outputPath: string,
): Promise<FewrinthManifest> {
	return invoke('plugin:fewrinth|manifest_export_json', { instanceId, outputPath })
}

export function exportInstanceManifestMrpack(
	instanceId: string,
	outputPath: string,
): Promise<void> {
	return invoke('plugin:fewrinth|manifest_export_mrpack_for_instance', { instanceId, outputPath })
}

export function syncInstanceManifest(
	instanceId: string,
	opId: string,
	onEvent: (event: ManifestApplyEvent) => void,
	options?: {
		side?: 'both' | 'client' | 'server'
		overwriteNonCas?: boolean
		dryRun?: boolean
		verify?: boolean
	},
): Promise<ManifestApplyReport> {
	const channel = new Channel<ManifestApplyEvent>()
	channel.onmessage = onEvent
	return invoke('plugin:fewrinth|manifest_sync_for_instance', {
		instanceId,
		options: options ?? null,
		opId,
		onEvent: channel,
	})
}

export function importPackWithManifest(
	inputPath: string,
	opId: string,
	onEvent: (event: ManifestApplyEvent) => void,
	instanceName?: string,
): Promise<ManifestImportResult> {
	const channel = new Channel<ManifestApplyEvent>()
	channel.onmessage = onEvent
	return invoke('plugin:fewrinth|manifest_import_pack', {
		inputPath,
		instanceName: instanceName?.trim() || null,
		opId,
		onEvent: channel,
	})
}

export function cancelManifestOperation(opId: string): Promise<boolean> {
	return invoke('plugin:fewrinth|manifest_cancel_operation', { opId })
}
