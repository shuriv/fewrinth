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

export type ContentOriginPlatform = 'modrinth' | 'curseforge' | 'local'

export interface ContentOriginRecord {
	source: ContentOriginPlatform
	projectId: string
	fileId?: string | null
	title?: string | null
	author?: string | null
	iconUrl?: string | null
	webUrl?: string | null
	versionName?: string | null
}

export interface CurseForgeSearchParams {
	projectType: string
	query?: string | null
	gameVersion?: string | null
	loader?: string | null
	sort?: string | null
	index?: number | null
	pageSize?: number | null
}

export interface CurseForgeModSummary {
	id: number
	slug: string
	name: string
	summary: string
	authors: string[]
	iconUrl?: string | null
	downloadCount: number
	dateModified: string
	websiteUrl?: string | null
	categories: string[]
	classId?: number | null
}

export interface CurseForgeSearchResponse {
	hits: CurseForgeModSummary[]
	index: number
	pageSize: number
	totalCount: number
}

export interface CurseForgeDependency {
	modId: number
	relationType: number
}

export interface CurseForgeFileSummary {
	id: number
	modId: number
	displayName: string
	fileName: string
	fileLength: number
	fileDate: string
	releaseType: number
	downloadUrl?: string | null
	gameVersions: string[]
	sha1?: string | null
	dependencies: CurseForgeDependency[]
}

export interface CurseForgeManualFile {
	projectId: number
	fileId: number
	title: string
	fileName: string
	downloadPageUrl: string
}

export interface CurseForgeInstallResult {
	status: 'installed' | 'manual_required'
	installedPath?: string | null
	fileName: string
	projectId: number
	fileId: number
	manualUrl?: string | null
	dependenciesInstalled: string[]
	manualDependencies: CurseForgeManualFile[]
}

export interface CurseForgeModpackInstallResult {
	status: 'installed' | 'manual_required'
	manualUrl?: string | null
	importResult?: ManifestImportResult | null
}

export function searchCurseForge(
	params: CurseForgeSearchParams,
): Promise<CurseForgeSearchResponse> {
	return invoke('plugin:fewrinth|curseforge_search', { params })
}

export function getCurseForgeFiles(
	projectId: number,
	gameVersion?: string | null,
	loader?: string | null,
	pageSize = 25,
): Promise<CurseForgeFileSummary[]> {
	return invoke('plugin:fewrinth|curseforge_get_files', {
		projectId,
		gameVersion: gameVersion || null,
		loader: loader || null,
		pageSize,
	})
}

export function installCurseForgeFile(
	instanceId: string,
	projectId: number,
	projectType: string,
	fileId?: number | null,
	installDependencies = true,
): Promise<CurseForgeInstallResult> {
	return invoke('plugin:fewrinth|curseforge_install_file', {
		instanceId,
		projectId,
		fileId: fileId ?? null,
		projectType,
		installDependencies,
	})
}

export function installCurseForgeModpack(
	projectId: number,
	opId: string,
	onEvent: (event: ManifestApplyEvent) => void,
	fileId?: number | null,
	instanceName?: string | null,
): Promise<CurseForgeModpackInstallResult> {
	const channel = new Channel<ManifestApplyEvent>()
	channel.onmessage = onEvent
	return invoke('plugin:fewrinth|curseforge_install_modpack', {
		projectId,
		fileId: fileId ?? null,
		instanceName: instanceName?.trim() || null,
		opId,
		onEvent: channel,
	})
}

export function getInstanceContentSources(
	instanceId: string,
): Promise<Record<string, ContentOriginRecord>> {
	return invoke('plugin:fewrinth|instance_content_sources', { instanceId })
}

export function getCurseForgeApiKeyStatus(): Promise<boolean> {
	return invoke('plugin:fewrinth|curseforge_get_api_key_status')
}

export function setCurseForgeApiKey(key?: string | null): Promise<boolean> {
	return invoke('plugin:fewrinth|curseforge_set_api_key', { key: key?.trim() || null })
}
