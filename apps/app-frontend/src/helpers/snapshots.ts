import { invoke } from '@tauri-apps/api/core'

import type {
	InstanceHealth,
	InstanceSnapshot,
	SnapshotPruneResult,
	SnapshotRestoreResult,
} from './types'

export async function list_snapshots(path: string): Promise<InstanceSnapshot[]> {
	return await invoke('plugin:snapshots|snapshot_list', { path })
}

export async function create_snapshot(path: string, name?: string): Promise<InstanceSnapshot> {
	return await invoke('plugin:snapshots|snapshot_create', {
		path,
		name: name || null,
	})
}

export async function restore_snapshot(
	path: string,
	id: string,
	safetyBackup = true,
): Promise<SnapshotRestoreResult> {
	return await invoke('plugin:snapshots|snapshot_restore', {
		path,
		id,
		safetyBackup,
	})
}

export async function delete_snapshot(path: string, id: string): Promise<void> {
	return await invoke('plugin:snapshots|snapshot_delete', { path, id })
}

export async function delete_all_snapshots(path: string): Promise<void> {
	return await invoke('plugin:snapshots|snapshot_delete_all', { path })
}

export async function prune_snapshots(path: string, keep: number): Promise<SnapshotPruneResult> {
	return await invoke('plugin:snapshots|snapshot_prune', { path, keep })
}

export async function export_snapshot(
	path: string,
	id: string,
	destination: string,
): Promise<void> {
	return await invoke('plugin:snapshots|snapshot_export', { path, id, destination })
}

export async function import_snapshot(path: string, source: string): Promise<InstanceSnapshot> {
	return await invoke('plugin:snapshots|snapshot_import', { path, source })
}

export async function check_instance_health(path: string): Promise<InstanceHealth> {
	return await invoke('plugin:snapshots|snapshot_health', { path })
}

export async function export_instance_diagnostics(path: string): Promise<string> {
	return await invoke('plugin:snapshots|export_instance_diagnostics', { path })
}
