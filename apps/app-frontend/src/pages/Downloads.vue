<script setup lang="ts">
import {
	CheckIcon,
	DownloadIcon,
	GaugeIcon,
	PauseIcon,
	PlayIcon,
	SettingsIcon,
	TrashIcon,
	TriangleAlertIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	Checkbox,
	defineMessages,
	IconButton,
	injectNotificationManager,
	Slider,
	Toggle,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { computed, onMounted, onUnmounted, ref } from 'vue'

import DownloadManagerJobRow from '@/components/ui/download-manager/download-manager-job.vue'
import { useDownloadManager } from '@/components/ui/download-manager/use-download-manager'
import { get as getSettings, set as setSettings } from '@/helpers/settings'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()

const messages = defineMessages({
	title: { id: 'app.downloads.title', defaultMessage: 'Downloads' },
	subtitle: {
		id: 'app.downloads.subtitle',
		defaultMessage: 'Live network throughput, queue controls, and bandwidth configuration',
	},
	currentSpeed: { id: 'app.downloads.stat.current', defaultMessage: 'Current speed' },
	peakSpeed: { id: 'app.downloads.stat.peak', defaultMessage: 'Peak speed' },
	avgSpeed: { id: 'app.downloads.stat.avg', defaultMessage: 'Average speed' },
	totalSession: { id: 'app.downloads.stat.session-total', defaultMessage: 'Session downloaded' },
	limitLabel: { id: 'app.downloads.limit.label', defaultMessage: 'Bandwidth limit' },
	customLimitLabel: { id: 'app.downloads.limit.custom', defaultMessage: 'Custom limit' },
	mbpsUnit: { id: 'app.downloads.unit.mbps', defaultMessage: 'MB/s' },
	zeroRate: { id: 'app.downloads.unit.zero-rate', defaultMessage: '0 B/s' },
	ratePerSecond: { id: 'app.downloads.unit.per-second', defaultMessage: '{value}/s' },
	unlimited: { id: 'app.downloads.limit.unlimited', defaultMessage: 'Unlimited' },
	speedSectionTitle: {
		id: 'app.downloads.settings.speed-section',
		defaultMessage: 'Speed & queue',
	},
	behaviorSectionTitle: {
		id: 'app.downloads.settings.behavior-section',
		defaultMessage: 'Behavior & display',
	},
	concurrentLabel: {
		id: 'app.downloads.concurrent.label',
		defaultMessage: 'Max concurrent downloads',
	},
	pauseWhilePlaying: {
		id: 'app.downloads.pause-while-playing',
		defaultMessage: 'Pause downloads while playing Minecraft',
	},
	autoClearCompleted: {
		id: 'app.downloads.auto-clear',
		defaultMessage: 'Auto-clear completed downloads',
	},
	displayOptionsTitle: {
		id: 'app.downloads.display-options',
		defaultMessage: 'Displayed metrics',
	},
	showGraph: { id: 'app.downloads.show-graph', defaultMessage: 'Throughput graph' },
	showEta: { id: 'app.downloads.show-eta', defaultMessage: 'Remaining time (ETA)' },
	showBytes: { id: 'app.downloads.show-bytes', defaultMessage: 'Downloaded / total size' },
	showTitlebarSpeed: {
		id: 'app.downloads.show-titlebar-speed',
		defaultMessage: 'Show speed in top bar',
	},
	settingsButton: { id: 'app.downloads.settings', defaultMessage: 'Download settings' },
	closeSettings: { id: 'app.downloads.settings.close', defaultMessage: 'Hide settings' },
	pauseAll: { id: 'app.downloads.pause-all', defaultMessage: 'Pause all' },
	resumeAll: { id: 'app.downloads.resume-all', defaultMessage: 'Resume all' },
	clearCompleted: { id: 'app.downloads.clear-completed', defaultMessage: 'Clear completed' },
	activeHeading: { id: 'app.downloads.section.active', defaultMessage: 'Active queue' },
	attentionHeading: { id: 'app.downloads.section.attention', defaultMessage: 'Needs attention' },
	completedHeading: { id: 'app.downloads.section.completed', defaultMessage: 'Completed' },
	emptyQueueTitle: { id: 'app.downloads.empty.title', defaultMessage: 'No active downloads' },
	emptyQueueDesc: {
		id: 'app.downloads.empty.description',
		defaultMessage:
			'When you install modpacks, mods, updates, or Minecraft versions, live transfer progress and speed charts will appear here.',
	},
	savedSettings: { id: 'app.downloads.settings.saved', defaultMessage: 'Download settings saved' },
})

useRootBreadcrumb({
	id: 'downloads',
	label: () => formatMessage(messages.title),
	to: '/downloads',
	visual: { type: 'icon', component: DownloadIcon },
})

const {
	activeJobs,
	attentionJobs,
	completedJobs,
	rate,
	peakRate,
	avgRate,
	sessionTotalBytes,
	speedHistory,
	preferences,
	updatePreferences,
	retry,
	cancel,
	togglePause,
	pauseAll,
	resumeAll,
	dismiss,
	clearCompleted,
	copyDetails,
} = useDownloadManager()

const showSettings = ref(false)
const customLimitInput = ref<number>(0)
const maxConcurrent = ref<number>(10)
let concurrentSaveTimer: ReturnType<typeof setTimeout> | undefined

const PRESET_LIMITS = [0, 5, 10, 25, 50]

const hasPausableActive = computed(() => activeJobs.value.some((j) => j.canPause && !j.paused))
const hasPausedActive = computed(() => activeJobs.value.some((j) => j.canPause && j.paused))

const chartMax = computed(() => {
	const peak = Math.max(...speedHistory.value, 1024 * 256)
	return peak * 1.15
})

const chartPolyline = computed(() => {
	const samples = speedHistory.value
	const max = chartMax.value
	return samples
		.map((val, i) => {
			const x = (i / Math.max(1, samples.length - 1)) * 600
			const y = 112 - Math.min(1, val / max) * 100
			return `${x.toFixed(1)},${y.toFixed(1)}`
		})
		.join(' ')
})

const chartArea = computed(() => `0,116 ${chartPolyline.value} 600,116`)

const limitBadgeText = computed(() =>
	preferences.value.bandwidthLimitMbps > 0
		? `${preferences.value.bandwidthLimitMbps} ${formatMessage(messages.mbpsUnit)}`
		: formatMessage(messages.unlimited),
)

async function applyBandwidthLimit(mbps: number) {
	const clean = Number.isFinite(mbps) && mbps > 0 ? Math.min(1000, Math.round(mbps * 10) / 10) : 0
	customLimitInput.value = clean
	await updatePreferences({ bandwidthLimitMbps: clean })
}

function scheduleConcurrentLimitSave(nextValue: number) {
	const clamped = Math.max(1, Math.min(32, Math.round(nextValue || 10)))
	maxConcurrent.value = clamped
	if (concurrentSaveTimer) clearTimeout(concurrentSaveTimer)
	concurrentSaveTimer = setTimeout(() => {
		void persistConcurrentLimit(clamped)
	}, 350)
}

async function persistConcurrentLimit(clamped: number) {
	try {
		const settings = await getSettings()
		settings.max_concurrent_downloads = clamped
		await setSettings(settings)
		addNotification({
			type: 'success',
			title: formatMessage(messages.savedSettings),
		})
	} catch (error) {
		handleError(error as Error)
	}
}

onMounted(async () => {
	customLimitInput.value = preferences.value.bandwidthLimitMbps
	try {
		const settings = await getSettings()
		maxConcurrent.value = settings.max_concurrent_downloads ?? 10
	} catch {
		// keep default
	}
})

onUnmounted(() => {
	if (concurrentSaveTimer) clearTimeout(concurrentSaveTimer)
})
</script>

<template>
	<div class="flex flex-col gap-5 p-6">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div class="flex flex-col gap-1">
				<h1 class="m-0 flex items-center gap-2.5 text-2xl font-bold text-contrast">
					<DownloadIcon class="size-6 text-brand" aria-hidden="true" />
					{{ formatMessage(messages.title) }}
				</h1>
				<p class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.subtitle) }}
				</p>
			</div>
			<div class="flex flex-wrap items-center gap-2">
				<Button v-if="hasPausableActive" type="outlined" size="sm" @click="pauseAll">
					<PauseIcon aria-hidden="true" />
					{{ formatMessage(messages.pauseAll) }}
				</Button>
				<Button v-if="hasPausedActive" type="colored" color="brand" size="sm" @click="resumeAll">
					<PlayIcon aria-hidden="true" />
					{{ formatMessage(messages.resumeAll) }}
				</Button>
				<Button v-if="completedJobs.length > 0" type="outlined" size="sm" @click="clearCompleted">
					<TrashIcon aria-hidden="true" />
					{{ formatMessage(messages.clearCompleted) }}
				</Button>
				<Button
					:type="showSettings ? 'colored' : 'outlined'"
					:color="showSettings ? 'brand' : undefined"
					size="sm"
					@click="showSettings = !showSettings"
				>
					<SettingsIcon aria-hidden="true" />
					{{ formatMessage(messages.settingsButton) }}
				</Button>
			</div>
		</div>

		<div
			class="flex flex-col gap-4 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-5"
		>
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
				<div class="flex flex-col gap-0.5 rounded-xl bg-surface-2 px-3.5 py-2.5">
					<span class="text-xs text-secondary">{{ formatMessage(messages.currentSpeed) }}</span>
					<span class="text-lg font-bold text-brand tabular-nums">
						{{ rate || formatMessage(messages.zeroRate) }}
					</span>
				</div>
				<div class="flex flex-col gap-0.5 rounded-xl bg-surface-2 px-3.5 py-2.5">
					<span class="text-xs text-secondary">{{ formatMessage(messages.peakSpeed) }}</span>
					<span class="text-lg font-bold text-contrast tabular-nums">
						{{ peakRate || formatMessage(messages.zeroRate) }}
					</span>
				</div>
				<div class="flex flex-col gap-0.5 rounded-xl bg-surface-2 px-3.5 py-2.5">
					<span class="text-xs text-secondary">{{ formatMessage(messages.avgSpeed) }}</span>
					<span class="text-lg font-bold text-contrast tabular-nums">
						{{ avgRate || formatMessage(messages.zeroRate) }}
					</span>
				</div>
				<div class="flex flex-col gap-0.5 rounded-xl bg-surface-2 px-3.5 py-2.5">
					<span class="text-xs text-secondary">{{ formatMessage(messages.totalSession) }}</span>
					<span class="text-lg font-bold text-contrast tabular-nums">
						{{ formatBytes(sessionTotalBytes) }}
					</span>
				</div>
			</div>

			<div
				v-if="preferences.showSpeedGraph"
				class="relative overflow-hidden rounded-xl border border-solid border-surface-5 bg-surface-2 p-3"
			>
				<div class="mb-1.5 flex items-center justify-between text-xs text-secondary tabular-nums">
					<span class="inline-flex items-center gap-1.5 font-medium text-primary">
						<GaugeIcon class="size-3.5 text-brand" aria-hidden="true" />
						{{ formatMessage(messages.limitLabel) }}:
						<strong class="text-contrast">{{ limitBadgeText }}</strong>
					</span>
					<span>{{ formatMessage(messages.ratePerSecond, { value: formatBytes(chartMax) }) }}</span>
				</div>
				<svg
					viewBox="0 0 600 120"
					preserveAspectRatio="none"
					class="h-28 w-full"
					aria-hidden="true"
				>
					<defs>
						<linearGradient id="fewrinth-dl-grad" x1="0" y1="0" x2="0" y2="1">
							<stop offset="0%" stop-color="var(--color-brand)" stop-opacity="0.35" />
							<stop offset="100%" stop-color="var(--color-brand)" stop-opacity="0.02" />
						</linearGradient>
					</defs>
					<line x1="0" y1="28" x2="600" y2="28" stroke="var(--surface-5)" stroke-dasharray="4 4" />
					<line x1="0" y1="72" x2="600" y2="72" stroke="var(--surface-5)" stroke-dasharray="4 4" />
					<polygon :points="chartArea" fill="url(#fewrinth-dl-grad)" />
					<polyline
						:points="chartPolyline"
						fill="none"
						stroke="var(--color-brand)"
						stroke-width="2.5"
						stroke-linecap="round"
						stroke-linejoin="round"
					/>
				</svg>
			</div>
		</div>

		<section
			v-if="showSettings"
			class="flex flex-col gap-4 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-5"
		>
			<div class="flex items-center justify-between gap-3">
				<div class="flex items-center gap-2">
					<SettingsIcon class="size-4 text-brand" aria-hidden="true" />
					<h2 class="m-0 text-sm font-semibold text-contrast">
						{{ formatMessage(messages.settingsButton) }}
					</h2>
				</div>
				<IconButton
					type="quiet"
					size="sm"
					:label="formatMessage(messages.closeSettings)"
					@click="showSettings = false"
				>
					<XIcon />
				</IconButton>
			</div>

			<div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
				<div
					class="flex flex-col gap-4 rounded-xl border border-solid border-surface-5 bg-surface-2 p-4"
				>
					<span class="text-xs font-semibold uppercase tracking-wide text-secondary">
						{{ formatMessage(messages.speedSectionTitle) }}
					</span>

					<div class="flex flex-col gap-2.5">
						<div class="flex items-center justify-between gap-2">
							<span class="text-sm font-medium text-contrast">
								{{ formatMessage(messages.limitLabel) }}
							</span>
							<span
								class="rounded-full bg-brand-highlight px-2.5 py-0.5 text-xs font-semibold text-brand tabular-nums"
							>
								{{ limitBadgeText }}
							</span>
						</div>

						<div class="flex flex-wrap items-center gap-1.5">
							<button
								v-for="preset in PRESET_LIMITS"
								:key="preset"
								type="button"
								class="cursor-pointer rounded-lg border border-solid px-2.5 py-1.5 text-xs font-semibold transition-colors"
								:class="
									preferences.bandwidthLimitMbps === preset
										? 'border-brand bg-brand-highlight text-brand'
										: 'border-surface-5 bg-surface-3 text-secondary hover:border-surface-4 hover:text-contrast'
								"
								@click="applyBandwidthLimit(preset)"
							>
								{{
									preset === 0
										? formatMessage(messages.unlimited)
										: `${preset} ${formatMessage(messages.mbpsUnit)}`
								}}
							</button>
						</div>

						<div class="flex items-center justify-between gap-3 pt-0.5">
							<span class="text-xs text-secondary">
								{{ formatMessage(messages.customLimitLabel) }}
							</span>
							<div
								class="flex items-center overflow-hidden rounded-lg border border-solid border-surface-5 bg-surface-3 focus-within:border-brand"
							>
								<input
									v-model.number="customLimitInput"
									type="number"
									min="0"
									max="1000"
									step="1"
									class="w-20 border-0 bg-transparent px-2.5 py-1.5 text-right text-xs font-semibold text-contrast outline-none tabular-nums"
									@change="applyBandwidthLimit(customLimitInput)"
								/>
								<span
									class="border-0 border-l border-solid border-surface-5 bg-surface-2/60 px-2.5 py-1.5 text-xs font-medium text-secondary select-none"
								>
									{{ formatMessage(messages.mbpsUnit) }}
								</span>
							</div>
						</div>
					</div>

					<div class="h-px w-full bg-surface-5" />

					<div class="flex flex-col gap-2">
						<div class="flex items-center justify-between gap-2">
							<span class="text-sm font-medium text-contrast">
								{{ formatMessage(messages.concurrentLabel) }}
							</span>
							<span class="text-xs font-semibold text-secondary tabular-nums">
								{{ maxConcurrent }} / 32
							</span>
						</div>
						<Slider
							size="small"
							:model-value="maxConcurrent"
							:min="1"
							:max="32"
							:step="1"
							:snap-points="[1, 4, 8, 16, 32]"
							:snap-range="1"
							:aria-label="formatMessage(messages.concurrentLabel)"
							@update:model-value="scheduleConcurrentLimitSave"
						/>
					</div>
				</div>

				<div
					class="flex flex-col gap-4 rounded-xl border border-solid border-surface-5 bg-surface-2 p-4"
				>
					<span class="text-xs font-semibold uppercase tracking-wide text-secondary">
						{{ formatMessage(messages.behaviorSectionTitle) }}
					</span>

					<div class="flex flex-col gap-2">
						<div
							class="flex items-center justify-between gap-3 rounded-lg border border-solid border-surface-5 bg-surface-3 px-3 py-2.5"
						>
							<span class="text-sm text-primary">
								{{ formatMessage(messages.pauseWhilePlaying) }}
							</span>
							<Toggle
								:model-value="preferences.pauseWhilePlaying"
								@update:model-value="
									(val: boolean) => updatePreferences({ pauseWhilePlaying: val })
								"
							/>
						</div>

						<div
							class="flex items-center justify-between gap-3 rounded-lg border border-solid border-surface-5 bg-surface-3 px-3 py-2.5"
						>
							<span class="text-sm text-primary">
								{{ formatMessage(messages.autoClearCompleted) }}
							</span>
							<Toggle
								:model-value="preferences.autoClearCompleted"
								@update:model-value="
									(val: boolean) => updatePreferences({ autoClearCompleted: val })
								"
							/>
						</div>
					</div>

					<div class="flex flex-col gap-2">
						<span class="text-xs font-semibold uppercase tracking-wide text-secondary">
							{{ formatMessage(messages.displayOptionsTitle) }}
						</span>
						<div class="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
							<label
								class="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-sm text-primary transition-colors hover:bg-surface-3"
							>
								<Checkbox
									:model-value="preferences.showSpeedGraph"
									@update:model-value="(val: boolean) => updatePreferences({ showSpeedGraph: val })"
								/>
								<span>{{ formatMessage(messages.showGraph) }}</span>
							</label>
							<label
								class="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-sm text-primary transition-colors hover:bg-surface-3"
							>
								<Checkbox
									:model-value="preferences.showEta"
									@update:model-value="(val: boolean) => updatePreferences({ showEta: val })"
								/>
								<span>{{ formatMessage(messages.showEta) }}</span>
							</label>
							<label
								class="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-sm text-primary transition-colors hover:bg-surface-3"
							>
								<Checkbox
									:model-value="preferences.showBytes"
									@update:model-value="(val: boolean) => updatePreferences({ showBytes: val })"
								/>
								<span>{{ formatMessage(messages.showBytes) }}</span>
							</label>
							<label
								class="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-sm text-primary transition-colors hover:bg-surface-3"
							>
								<Checkbox
									:model-value="preferences.showSpeedInTitlebar"
									@update:model-value="
										(val: boolean) => updatePreferences({ showSpeedInTitlebar: val })
									"
								/>
								<span>{{ formatMessage(messages.showTitlebarSpeed) }}</span>
							</label>
						</div>
					</div>
				</div>
			</div>
		</section>

		<section v-if="activeJobs.length > 0" class="flex flex-col gap-2.5">
			<h2 class="m-0 flex items-center gap-2 text-sm font-semibold text-contrast">
				<DownloadIcon class="size-4 text-brand" aria-hidden="true" />
				{{ formatMessage(messages.activeHeading) }} ({{ activeJobs.length }})
			</h2>
			<div
				class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3"
			>
				<DownloadManagerJobRow
					v-for="job in activeJobs"
					:key="job.id"
					:job="job"
					@retry="retry"
					@cancel="cancel"
					@toggle-pause="togglePause"
					@dismiss="dismiss"
					@copy-details="copyDetails"
				/>
			</div>
		</section>

		<section v-if="attentionJobs.length > 0" class="flex flex-col gap-2.5">
			<h2 class="m-0 flex items-center gap-2 text-sm font-semibold text-brand-red">
				<TriangleAlertIcon class="size-4" aria-hidden="true" />
				{{ formatMessage(messages.attentionHeading) }} ({{ attentionJobs.length }})
			</h2>
			<div
				class="flex flex-col gap-2 rounded-2xl border border-solid border-red/30 bg-surface-3 p-3"
			>
				<DownloadManagerJobRow
					v-for="job in attentionJobs"
					:key="job.id"
					:job="job"
					@retry="retry"
					@cancel="cancel"
					@toggle-pause="togglePause"
					@dismiss="dismiss"
					@copy-details="copyDetails"
				/>
			</div>
		</section>

		<section v-if="completedJobs.length > 0" class="flex flex-col gap-2.5">
			<h2 class="m-0 flex items-center gap-2 text-sm font-semibold text-contrast">
				<CheckIcon class="size-4 text-green" aria-hidden="true" />
				{{ formatMessage(messages.completedHeading) }} ({{ completedJobs.length }})
			</h2>
			<div
				class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3"
			>
				<DownloadManagerJobRow
					v-for="job in completedJobs"
					:key="job.id"
					:job="job"
					@retry="retry"
					@cancel="cancel"
					@toggle-pause="togglePause"
					@dismiss="dismiss"
					@copy-details="copyDetails"
				/>
			</div>
		</section>

		<div
			v-if="activeJobs.length === 0 && attentionJobs.length === 0 && completedJobs.length === 0"
			class="flex flex-col items-center gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-10 text-center"
		>
			<DownloadIcon class="size-9 text-secondary opacity-60" aria-hidden="true" />
			<span class="text-base font-semibold text-contrast">
				{{ formatMessage(messages.emptyQueueTitle) }}
			</span>
			<p class="m-0 max-w-md text-sm text-secondary">
				{{ formatMessage(messages.emptyQueueDesc) }}
			</p>
		</div>
	</div>
</template>
