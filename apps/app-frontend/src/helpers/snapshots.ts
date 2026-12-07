import { invoke } from '@tauri-apps/api/core'

import type {
	InstanceHealth,
	InstanceSnapshot,
	SnapshotPruneResult,
	SnapshotRestoreResult,
} from './types'

export async function list_snapshots(instanceId: string): Promise<InstanceSnapshot[]> {
	return await invoke('plugin:snapshots|snapshot_list', { instanceId })
}

export async function create_snapshot(
	instanceId: string,
	name?: string,
): Promise<InstanceSnapshot> {
	return await invoke('plugin:snapshots|snapshot_create', {
		instanceId,
		name: name || null,
	})
}

export async function restore_snapshot(
	instanceId: string,
	id: string,
	safetyBackup = true,
): Promise<SnapshotRestoreResult> {
	return await invoke('plugin:snapshots|snapshot_restore', {
		instanceId,
		id,
		safetyBackup,
	})
}

export async function delete_snapshot(instanceId: string, id: string): Promise<void> {
	return await invoke('plugin:snapshots|snapshot_delete', { instanceId, id })
}

export async function delete_all_snapshots(instanceId: string): Promise<void> {
	return await invoke('plugin:snapshots|snapshot_delete_all', { instanceId })
}

export async function prune_snapshots(
	instanceId: string,
	keep: number,
): Promise<SnapshotPruneResult> {
	return await invoke('plugin:snapshots|snapshot_prune', { instanceId, keep })
}

export async function export_snapshot(
	instanceId: string,
	id: string,
	destination: string,
): Promise<void> {
	return await invoke('plugin:snapshots|snapshot_export', { instanceId, id, destination })
}

export async function import_snapshot(
	instanceId: string,
	source: string,
): Promise<InstanceSnapshot> {
	return await invoke('plugin:snapshots|snapshot_import', { instanceId, source })
}

export async function check_instance_health(instanceId: string): Promise<InstanceHealth> {
	return await invoke('plugin:snapshots|snapshot_health', { instanceId })
}

export interface SnapshotPolicy {
	enabled: boolean
	beforeLaunch: boolean
	intervalDays: number
	maxKeep: number
}

export interface SnapshotPolicyView {
	effective: SnapshotPolicy
	hasOverride: boolean
	global: SnapshotPolicy
}

export interface CrashCause {
	code: string
	severity: 'error' | 'warning' | 'info'
	title: string
	description: string
	action?: string | null
	suggestedMemoryMb?: number | null
	details: string[]
}

export interface SuspectedMod {
	name: string
	modId?: string | null
	filePath?: string | null
	canDisable: boolean
}

export interface CrashAnalysis {
	instanceId: string
	crashFile?: string | null
	exitCode?: number | null
	currentMemoryMb: number
	summary: string
	causes: CrashCause[]
	suspectedMods: SuspectedMod[]
	redactedExcerpt: string
}

export async function export_instance_diagnostics(instanceId: string): Promise<string> {
	return await invoke('plugin:snapshots|export_instance_diagnostics', { instanceId })
}

export async function get_snapshot_policy(instanceId?: string): Promise<SnapshotPolicyView> {
	return await invoke('plugin:snapshots|snapshot_get_policy', {
		instanceId: instanceId ?? null,
	})
}

export async function set_global_snapshot_policy(policy: SnapshotPolicy): Promise<SnapshotPolicy> {
	return await invoke('plugin:snapshots|snapshot_set_global_policy', { policy })
}

export async function set_instance_snapshot_policy(
	instanceId: string,
	policy: SnapshotPolicy | null,
): Promise<SnapshotPolicyView> {
	return await invoke('plugin:snapshots|snapshot_set_instance_policy', { instanceId, policy })
}

export async function analyze_latest_crash(
	instanceId: string,
	exitCode?: number | null,
): Promise<CrashAnalysis> {
	return await invoke('plugin:snapshots|analyze_latest_crash', {
		instanceId,
		exitCode: exitCode ?? null,
	})
}
