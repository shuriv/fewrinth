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

export interface DownloadPreferences {
	bandwidthLimitMbps: number
	pauseWhilePlaying: boolean
	autoClearCompleted: boolean
	showSpeedInTitlebar: boolean
	showSpeedGraph: boolean
	showEta: boolean
	showBytes: boolean
}

export function getDownloadPreferences(): Promise<DownloadPreferences> {
	return invoke('plugin:fewrinth|download_get_preferences')
}

export function setDownloadPreferences(prefs: DownloadPreferences): Promise<DownloadPreferences> {
	return invoke('plugin:fewrinth|download_set_preferences', { prefs })
}

export function translateTexts(texts: string[], targetLang: string): Promise<string[]> {
	return invoke('plugin:fewrinth|translate_texts', { texts, targetLang })
}

export interface CurseForgeOutdatedItem {
	name: string
	fileName: string
	filePath: string
	projectType: string
	projectId: number
	currentFileId: number
	currentVersion?: string | null
	latestFileId: number
	latestVersion: string
	latestFileName: string
}

export function checkCurseForgeInstanceUpdates(
	instanceId: string,
): Promise<CurseForgeOutdatedItem[]> {
	return invoke('plugin:fewrinth|curseforge_check_instance_updates', { instanceId })
}

export function updateCurseForgeMod(
	instanceId: string,
	oldFilePath: string,
	projectId: number,
	newFileId: number,
	projectType: string,
): Promise<CurseForgeInstallResult> {
	return invoke('plugin:fewrinth|curseforge_update_mod', {
		instanceId,
		oldFilePath,
		projectId,
		newFileId,
		projectType,
	})
}

export interface CurseForgeMigrationCandidate {
	filePath: string
	fileName: string
	projectType: string
	cfProjectId: string
	cfTitle: string
	modrinthProjectId: string
	modrinthSlug: string
	modrinthTitle: string
	modrinthIconUrl?: string | null
	modrinthVersionId: string
	modrinthVersionNumber: string
	confidence: 'high' | 'medium'
}

export function findCurseForgeMigrations(
	instanceId: string,
): Promise<CurseForgeMigrationCandidate[]> {
	return invoke('plugin:fewrinth|curseforge_find_modrinth_migrations', { instanceId })
}

export function migrateCurseForgeToModrinth(
	instanceId: string,
	oldFilePath: string,
	modrinthVersionId: string,
): Promise<string> {
	return invoke('plugin:fewrinth|curseforge_migrate_to_modrinth', {
		instanceId,
		oldFilePath,
		modrinthVersionId,
	})
}

export interface BisectStepRecord {
	step: number
	testedCount: number
	outcome: 'crashed' | 'good'
	remainingSuspects: number
}

export interface BisectState {
	active: boolean
	instanceId: string
	totalMods: number
	step: number
	estimatedStepsRemaining: number
	originallyEnabled: string[]
	suspects: string[]
	testingGroup: string[]
	confirmedGood: string[]
	excluded: string[]
	culprit?: string | null
	history: BisectStepRecord[]
}

export function getBisectStatus(instanceId: string): Promise<BisectState | null> {
	return invoke('plugin:fewrinth|bisect_status', { instanceId })
}

export function startBisect(instanceId: string): Promise<BisectState> {
	return invoke('plugin:fewrinth|bisect_start', { instanceId })
}

export function stepBisect(instanceId: string, outcome: 'crashed' | 'good'): Promise<BisectState> {
	return invoke('plugin:fewrinth|bisect_step', { instanceId, outcome })
}

export function finishBisect(instanceId: string, keepCulpritDisabled: boolean): Promise<void> {
	return invoke('plugin:fewrinth|bisect_finish', { instanceId, keepCulpritDisabled })
}

export function cancelBisect(instanceId: string): Promise<void> {
	return invoke('plugin:fewrinth|bisect_cancel', { instanceId })
}

export interface ConfigFileEntry {
	path: string
	name: string
	size: number
	modified?: number | null
	hasBackup: boolean
}

export interface ConfigFileContent {
	path: string
	content: string
	size: number
	hasBackup: boolean
}

export function listConfigFiles(instanceId: string): Promise<ConfigFileEntry[]> {
	return invoke('plugin:fewrinth|config_list_files', { instanceId })
}

export function readConfigFile(instanceId: string, relPath: string): Promise<ConfigFileContent> {
	return invoke('plugin:fewrinth|config_read_file', { instanceId, relPath })
}

export function saveConfigFile(
	instanceId: string,
	relPath: string,
	content: string,
): Promise<ConfigFileContent> {
	return invoke('plugin:fewrinth|config_save_file', { instanceId, relPath, content })
}

export function revertConfigFile(instanceId: string, relPath: string): Promise<ConfigFileContent> {
	return invoke('plugin:fewrinth|config_revert_file', { instanceId, relPath })
}

export interface ServerExportModItem {
	fileName: string
	filePath: string
	title: string
	side: 'server' | 'both' | 'client_only' | 'unknown'
	reason: string
	includedByDefault: boolean
	size: number
}

export interface ServerExportPreview {
	instanceId: string
	instanceName: string
	gameVersion: string
	loader: string
	loaderVersion?: string | null
	mods: ServerExportModItem[]
	hasConfigDir: boolean
	worlds: string[]
}

export interface ServerExportOptions {
	outputPath: string
	asZip: boolean
	includedModPaths: string[]
	includeConfigs: boolean
	includeWorld?: string | null
	ramGb: number
	acceptEula: boolean
	serverPort: number
	motd: string
}

export interface ServerExportResult {
	outputPath: string
	modsExported: number
	configsExported: number
	worldExported: boolean
}

export function previewServerExport(instanceId: string): Promise<ServerExportPreview> {
	return invoke('plugin:fewrinth|server_export_preview', { instanceId })
}

export function exportServerPack(
	instanceId: string,
	options: ServerExportOptions,
): Promise<ServerExportResult> {
	return invoke('plugin:fewrinth|server_export_pack', { instanceId, options })
}

export interface RemoteManifestConfig {
	url: string
	autoCheck: boolean
	lastChecked?: number | null
	lastSynced?: number | null
}

export interface RemoteManifestDiff {
	url: string
	remoteName?: string | null
	gameVersion?: string | null
	loader?: string | null
	added: string[]
	removed: string[]
	updated: string[]
	unchangedCount: number
	totalRemoteFiles: number
}

export function getRemoteManifestConfig(instanceId: string): Promise<RemoteManifestConfig | null> {
	return invoke('plugin:fewrinth|manifest_get_remote', { instanceId })
}

export function setRemoteManifestConfig(
	instanceId: string,
	url?: string | null,
	autoCheck = false,
): Promise<RemoteManifestConfig | null> {
	return invoke('plugin:fewrinth|manifest_set_remote', {
		instanceId,
		url: url?.trim() || null,
		autoCheck,
	})
}

export function checkRemoteManifestUpdate(
	instanceId: string,
	urlOverride?: string | null,
): Promise<RemoteManifestDiff> {
	return invoke('plugin:fewrinth|manifest_check_remote_update', {
		instanceId,
		urlOverride: urlOverride?.trim() || null,
	})
}

export function pullRemoteManifest(
	instanceId: string,
	opId: string,
	onEvent: (event: ManifestApplyEvent) => void,
	options?: {
		urlOverride?: string | null
		overwriteNonCas?: boolean
	},
): Promise<ManifestApplyReport> {
	const channel = new Channel<ManifestApplyEvent>()
	channel.onmessage = onEvent
	return invoke('plugin:fewrinth|manifest_pull_remote', {
		instanceId,
		urlOverride: options?.urlOverride?.trim() || null,
		overwriteNonCas: options?.overwriteNonCas ?? false,
		opId,
		onEvent: channel,
	})
}

export function importPackFromUrl(
	url: string,
	opId: string,
	onEvent: (event: ManifestApplyEvent) => void,
	instanceName?: string | null,
): Promise<ManifestImportResult> {
	const channel = new Channel<ManifestApplyEvent>()
	channel.onmessage = onEvent
	return invoke('plugin:fewrinth|manifest_import_from_url', {
		url: url.trim(),
		instanceName: instanceName?.trim() || null,
		opId,
		onEvent: channel,
	})
}

export interface WorldDetailedInfo {
	folderName: string
	levelName: string
	seed?: string | null
	gameMode: string
	hardcore: boolean
	timeTicks?: number | null
	dayCount?: number | null
	lastPlayed?: number | null
	sizeBytes: number
	versionName?: string | null
}

export function getInstanceWorldsDetails(instanceId: string): Promise<WorldDetailedInfo[]> {
	return invoke('plugin:fewrinth|worlds_get_details', { instanceId })
}

export function exportWorldZip(
	instanceId: string,
	worldFolder: string,
	outputZipPath: string,
): Promise<number> {
	return invoke('plugin:fewrinth|worlds_export_zip', {
		instanceId,
		worldFolder,
		outputZipPath,
	})
}

export function importWorldZip(
	instanceId: string,
	zipPath: string,
	targetName?: string | null,
): Promise<string> {
	return invoke('plugin:fewrinth|worlds_import_zip', {
		instanceId,
		zipPath,
		targetName: targetName?.trim() || null,
	})
}

export function copyWorldToInstance(
	sourceInstanceId: string,
	worldFolder: string,
	targetInstanceId: string,
): Promise<string> {
	return invoke('plugin:fewrinth|worlds_copy_to_instance', {
		sourceInstanceId,
		worldFolder,
		targetInstanceId,
	})
}

export interface ProcessResourceMetric {
	uuid: string
	instanceId: string
	instanceName: string
	pid?: number | null
	memoryMb: number
	allocatedMaxMb: number
	cpuPercent: number
	uptimeSecs: number
}

export function getRunningProcessesMetrics(): Promise<ProcessResourceMetric[]> {
	return invoke('plugin:fewrinth|process_get_metrics')
}
