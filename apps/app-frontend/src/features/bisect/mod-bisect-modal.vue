<script setup lang="ts">
import {
	BugIcon,
	CheckIcon,
	PlayIcon,
	SpinnerIcon,
	TriangleAlertIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	NewModal,
	ProgressBar,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { run as runInstance } from '@/helpers/instance'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	type BisectState,
	cancelBisect,
	finishBisect,
	getBisectStatus,
	startBisect,
	stepBisect,
} from '@/platform/app-lib/fewrinth/commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const instanceId = ref('')
const instanceName = ref('')
const state = ref<BisectState | null>(null)
const loading = ref(false)
const busy = ref(false)

const progressRatio = computed(() => {
	if (!state.value || state.value.totalMods <= 1) return 0
	if (!state.value.active) return 1
	const eliminated = state.value.totalMods - state.value.suspects.length
	return Math.max(0.05, Math.min(0.95, eliminated / (state.value.totalMods - 1)))
})

async function show(id: string, name?: string) {
	instanceId.value = id
	instanceName.value = name || id
	loading.value = true
	modal.value?.show()
	try {
		state.value = await getBisectStatus(id)
	} catch (error) {
		handleError(error as Error)
	} finally {
		loading.value = false
	}
}

async function beginBisect() {
	if (!instanceId.value || busy.value) return
	busy.value = true
	try {
		state.value = await startBisect(instanceId.value)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function launchForTest() {
	if (!instanceId.value || busy.value) return
	busy.value = true
	try {
		await runInstance(instanceId.value)
		addNotification({
			type: 'info',
			title: formatMessage(messages.launchedTitle),
			text: formatMessage(messages.launchedText),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function submitOutcome(outcome: 'crashed' | 'good') {
	if (!instanceId.value || busy.value) return
	busy.value = true
	try {
		state.value = await stepBisect(instanceId.value, outcome)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function completeBisect(keepCulpritDisabled: boolean) {
	if (!instanceId.value || busy.value) return
	busy.value = true
	try {
		await finishBisect(instanceId.value, keepCulpritDisabled)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.finishedTitle),
			text: keepCulpritDisabled
				? formatMessage(messages.finishedKeepDisabledText, {
						mod: state.value?.culprit ?? '',
					})
				: formatMessage(messages.finishedRestoredText),
		})
		state.value = null
		modal.value?.hide()
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function abortBisect() {
	if (!instanceId.value || busy.value) return
	busy.value = true
	try {
		await cancelBisect(instanceId.value)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'info',
			title: formatMessage(messages.cancelledTitle),
		})
		state.value = null
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: { id: 'app.bisect.header', defaultMessage: 'Mod Bisect — {name}' },
	introTitle: {
		id: 'app.bisect.intro.title',
		defaultMessage: 'Find the crashing mod automatically',
	},
	introDesc: {
		id: 'app.bisect.intro.description',
		defaultMessage:
			'Binary search splits your enabled mods in half, lets you launch Minecraft, and narrows down the exact culprit in ~log2(N) steps. All other mods are safely restored when finished.',
	},
	startButton: { id: 'app.bisect.start', defaultMessage: 'Start Mod Bisect' },
	stepLabel: {
		id: 'app.bisect.step-label',
		defaultMessage: 'Step {step} · {suspects} suspect(s) left (~{remaining} step(s) remaining)',
	},
	testingHeading: {
		id: 'app.bisect.testing-heading',
		defaultMessage: 'Currently enabled for this test ({count}):',
	},
	launchButton: { id: 'app.bisect.launch', defaultMessage: 'Launch Minecraft to test' },
	crashedButton: { id: 'app.bisect.crashed', defaultMessage: 'Still crashed / bugged' },
	goodButton: { id: 'app.bisect.good', defaultMessage: 'Worked fine' },
	cancelButton: { id: 'app.bisect.cancel', defaultMessage: 'Cancel & restore all mods' },
	culpritFoundTitle: { id: 'app.bisect.culprit-title', defaultMessage: 'Culprit mod identified!' },
	culpritFoundDesc: {
		id: 'app.bisect.culprit-desc',
		defaultMessage: 'All other mods have been restored. Choose how to finish:',
	},
	finishKeepDisabled: {
		id: 'app.bisect.finish-keep-disabled',
		defaultMessage: 'Keep culprit disabled & finish',
	},
	finishRestoreAll: {
		id: 'app.bisect.finish-restore-all',
		defaultMessage: 'Re-enable all mods & finish',
	},
	launchedTitle: { id: 'app.bisect.launched.title', defaultMessage: 'Minecraft launched' },
	launchedText: {
		id: 'app.bisect.launched.text',
		defaultMessage: 'Test whether the crash happens, then click Crashed or Worked fine.',
	},
	finishedTitle: { id: 'app.bisect.finished.title', defaultMessage: 'Bisect completed' },
	finishedKeepDisabledText: {
		id: 'app.bisect.finished.keep-disabled',
		defaultMessage: 'Restored all mods and kept {mod} disabled.',
	},
	finishedRestoredText: {
		id: 'app.bisect.finished.restored',
		defaultMessage: 'All originally enabled mods were restored.',
	},
	cancelledTitle: {
		id: 'app.bisect.cancelled.title',
		defaultMessage: 'Bisect cancelled — all mods restored',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { name: instanceName })"
		width="640px"
		max-width="min(700px, 94vw)"
	>
		<div class="flex flex-col gap-4">
			<div v-if="loading" class="flex items-center justify-center py-10">
				<SpinnerIcon class="size-6 text-brand motion-safe:animate-spin" aria-hidden="true" />
			</div>

			<template v-else-if="!state">
				<div
					class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
				>
					<div class="flex items-center gap-2 font-semibold text-contrast">
						<BugIcon class="size-5 text-brand" aria-hidden="true" />
						<span>{{ formatMessage(messages.introTitle) }}</span>
					</div>
					<p class="m-0 text-sm leading-relaxed text-secondary">
						{{ formatMessage(messages.introDesc) }}
					</p>
				</div>
				<div class="flex justify-end">
					<Button type="colored" color="brand" :disabled="busy" @click="beginBisect">
						<SpinnerIcon v-if="busy" class="motion-safe:animate-spin" />
						<BugIcon v-else />
						{{ formatMessage(messages.startButton) }}
					</Button>
				</div>
			</template>

			<template v-else-if="state.active">
				<div class="flex flex-col gap-2">
					<div class="text-sm font-semibold text-contrast tabular-nums">
						{{
							formatMessage(messages.stepLabel, {
								step: state.step,
								suspects: state.suspects.length,
								remaining: state.estimatedStepsRemaining,
							})
						}}
					</div>
					<ProgressBar :progress="progressRatio" full-width />
				</div>

				<div
					class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
				>
					<span class="text-xs font-semibold text-secondary">
						{{ formatMessage(messages.testingHeading, { count: state.testingGroup.length }) }}
					</span>
					<div class="flex max-h-40 flex-wrap gap-1.5 overflow-y-auto">
						<span
							v-for="mod in state.testingGroup"
							:key="mod"
							class="rounded-lg bg-surface-2 px-2 py-0.5 font-mono text-[11px] text-primary"
						>
							{{ mod }}
						</span>
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-2">
					<Button type="colored" color="brand" :disabled="busy" @click="launchForTest">
						<PlayIcon aria-hidden="true" />
						{{ formatMessage(messages.launchButton) }}
					</Button>
					<Button type="outlined" color="red" :disabled="busy" @click="submitOutcome('crashed')">
						<TriangleAlertIcon aria-hidden="true" />
						{{ formatMessage(messages.crashedButton) }}
					</Button>
					<Button type="outlined" color="green" :disabled="busy" @click="submitOutcome('good')">
						<CheckIcon aria-hidden="true" />
						{{ formatMessage(messages.goodButton) }}
					</Button>
				</div>

				<div class="flex justify-end border-0 border-t border-solid border-surface-5 pt-3">
					<Button type="quiet" :disabled="busy" @click="abortBisect">
						<XIcon aria-hidden="true" />
						{{ formatMessage(messages.cancelButton) }}
					</Button>
				</div>
			</template>

			<template v-else>
				<div
					class="flex flex-col gap-2 rounded-2xl border border-solid border-orange/40 bg-orange/10 p-4"
				>
					<div class="flex items-center gap-2 text-base font-bold text-contrast">
						<BugIcon class="size-5 text-orange" aria-hidden="true" />
						<span>{{ formatMessage(messages.culpritFoundTitle) }}</span>
					</div>
					<code
						class="rounded-xl bg-surface-2 px-3 py-2 font-mono text-sm font-semibold text-brand"
					>
						{{ state.culprit || 'Unknown' }}
					</code>
					<p class="m-0 text-xs text-secondary">
						{{ formatMessage(messages.culpritFoundDesc) }}
					</p>
				</div>

				<div class="flex flex-wrap justify-end gap-2">
					<Button type="outlined" :disabled="busy" @click="completeBisect(false)">
						{{ formatMessage(messages.finishRestoreAll) }}
					</Button>
					<Button type="colored" color="brand" :disabled="busy" @click="completeBisect(true)">
						<CheckIcon aria-hidden="true" />
						{{ formatMessage(messages.finishKeepDisabled) }}
					</Button>
				</div>
			</template>
		</div>
	</NewModal>
</template>
