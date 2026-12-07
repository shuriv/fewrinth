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

export async function export_instance_diagnostics(instanceId: string): Promise<string> {
	return await invoke('plugin:snapshots|export_instance_diagnostics', { instanceId })
}
