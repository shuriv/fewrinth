import { ref } from 'vue'

import {
	type DownloadPreferences,
	getDownloadPreferences,
	setDownloadPreferences,
} from '@/platform/app-lib/fewrinth/commands'

const DEFAULT_PREFS: DownloadPreferences = {
	bandwidthLimitMbps: 0,
	pauseWhilePlaying: false,
	autoClearCompleted: false,
	showSpeedInTitlebar: true,
	showSpeedGraph: true,
	showEta: true,
	showBytes: true,
}

const HISTORY_POINTS = 60

export const downloadPreferences = ref<DownloadPreferences>({ ...DEFAULT_PREFS })
export const downloadSpeedHistory = ref<number[]>(Array(HISTORY_POINTS).fill(0))
export const downloadPeakBytesPerSec = ref(0)
export const downloadSessionTotalBytes = ref(0)
let loadedOnce = false

export async function ensureDownloadPreferencesLoaded(): Promise<DownloadPreferences> {
	if (loadedOnce) return downloadPreferences.value
	loadedOnce = true
	try {
		downloadPreferences.value = await getDownloadPreferences()
	} catch {
		downloadPreferences.value = { ...DEFAULT_PREFS }
	}
	return downloadPreferences.value
}

export async function saveDownloadPreferences(
	patch: Partial<DownloadPreferences>,
): Promise<DownloadPreferences> {
	const merged: DownloadPreferences = {
		...downloadPreferences.value,
		...patch,
	}
	downloadPreferences.value = merged
	try {
		const saved = await setDownloadPreferences(merged)
		downloadPreferences.value = saved
		return saved
	} catch {
		return merged
	}
}

export function recordDownloadSpeedSample(bytesPerSec: number) {
	const clean = Number.isFinite(bytesPerSec) && bytesPerSec > 0 ? bytesPerSec : 0
	const next = downloadSpeedHistory.value.slice(1)
	next.push(clean)
	downloadSpeedHistory.value = next
	if (clean > downloadPeakBytesPerSec.value) {
		downloadPeakBytesPerSec.value = clean
	}
	if (clean > 0) {
		downloadSessionTotalBytes.value += clean
	}
}
