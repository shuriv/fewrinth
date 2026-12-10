<script setup lang="ts">
import {
	BugIcon,
	CheckIcon,
	ClipboardCopyIcon,
	CoffeeIcon,
	InfoIcon,
	IssuesIcon,
	SpinnerIcon,
	TerminalSquareIcon,
	TriangleAlertIcon,
	WrenchIcon,
} from '@modrinth/assets'
import { Button, defineMessages, injectNotificationManager, NewModal, useVIntl } from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { ref } from 'vue'
import { useRouter } from 'vue-router'

import ModBisectModal from '@/features/bisect/mod-bisect-modal.vue'
import { edit as editInstance, toggle_disable_project } from '@/helpers/instance'
import { analyze_latest_crash, type CrashAnalysis, type SuspectedMod } from '@/helpers/snapshots'
import { instanceKeys } from '@/pages/instance/query-options'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()
const router = useRouter()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const bisectModal = ref<InstanceType<typeof ModBisectModal> | null>(null)
const loading = ref(false)
const analysis = ref<CrashAnalysis | null>(null)
const instanceName = ref('')
const instanceId = ref('')
const disabledModPaths = ref<Set<string>>(new Set())
const busyAction = ref<string | null>(null)
const copiedReport = ref(false)

async function openForInstance(id: string, name?: string, exitCode?: number | null) {
	instanceId.value = id
	instanceName.value = name || id
	analysis.value = null
	disabledModPaths.value = new Set()
	copiedReport.value = false
	loading.value = true
	modal.value?.show()

	try {
		analysis.value = await analyze_latest_crash(id, exitCode ?? null)
	} catch (error) {
		handleError(error as Error)
	} finally {
		loading.value = false
	}
}

async function increaseMemory(suggestedMb: number) {
	if (!instanceId.value || busyAction.value) return
	busyAction.value = 'increase_ram'
	try {
		await editInstance(instanceId.value, { memory: { maximum: suggestedMb } })
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		if (analysis.value) {
			analysis.value = { ...analysis.value, currentMemoryMb: suggestedMb }
		}
		addNotification({
			type: 'success',
			title: formatMessage(messages.ramUpdatedTitle),
			text: formatMessage(messages.ramUpdatedText, { mb: suggestedMb }),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		busyAction.value = null
	}
}

async function disableSuspectedMod(mod: SuspectedMod) {
	if (!instanceId.value || !mod.filePath || busyAction.value) return
	busyAction.value = mod.filePath
	try {
		await toggle_disable_project(instanceId.value, mod.filePath)
		const next = new Set(disabledModPaths.value)
		next.add(mod.filePath)
		disabledModPaths.value = next
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.modDisabledTitle),
			text: mod.name,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		busyAction.value = null
	}
}

async function copyRedactedReport() {
	if (!analysis.value) return
	const headerLines = [
		`Instance: ${instanceName.value}`,
		analysis.value.exitCode != null ? `Exit code: ${analysis.value.exitCode}` : null,
		analysis.value.crashFile ? `Crash file: ${analysis.value.crashFile}` : null,
		`Summary: ${analysis.value.summary}`,
		'',
		analysis.value.redactedExcerpt,
	].filter((line): line is string => line !== null)

	await navigator.clipboard.writeText(headerLines.join('\n'))
	copiedReport.value = true
	addNotification({
		type: 'success',
		title: formatMessage(messages.reportCopied),
	})
}

function openLogs() {
	if (!instanceId.value) return
	modal.value?.hide()
	void router.push(`/instance/${encodeURIComponent(instanceId.value)}/logs`)
}

function openBisect() {
	if (!instanceId.value) return
	modal.value?.hide()
	void bisectModal.value?.show(instanceId.value, instanceName.value)
}

function severityIcon(severity: 'error' | 'warning' | 'info') {
	if (severity === 'error') return IssuesIcon
	if (severity === 'warning') return TriangleAlertIcon
	return InfoIcon
}

function severityClass(severity: 'error' | 'warning' | 'info') {
	if (severity === 'error') return 'text-brand-red'
	if (severity === 'warning') return 'text-orange'
	return 'text-secondary'
}

defineExpose({ openForInstance })

const messages = defineMessages({
	header: {
		id: 'app.crash-diagnostics.header',
		defaultMessage: 'Crash diagnostics — {name}',
	},
	analyzing: {
		id: 'app.crash-diagnostics.analyzing',
		defaultMessage: 'Analyzing latest crash report and logs...',
	},
	exitCodeLabel: {
		id: 'app.crash-diagnostics.exit-code',
		defaultMessage: 'Exit code {code}',
	},
	causesHeading: {
		id: 'app.crash-diagnostics.causes',
		defaultMessage: 'Likely causes',
	},
	suspectedModsHeading: {
		id: 'app.crash-diagnostics.suspected-mods',
		defaultMessage: 'Suspected mods',
	},
	disableMod: {
		id: 'app.crash-diagnostics.disable-mod',
		defaultMessage: 'Disable mod',
	},
	modDisabled: {
		id: 'app.crash-diagnostics.mod-disabled',
		defaultMessage: 'Disabled',
	},
	increaseRam: {
		id: 'app.crash-diagnostics.increase-ram',
		defaultMessage: 'Set RAM to {mb} MB',
	},
	openJavaHint: {
		id: 'app.crash-diagnostics.open-java-hint',
		defaultMessage: 'Check Java version in instance settings',
	},
	excerptHeading: {
		id: 'app.crash-diagnostics.excerpt',
		defaultMessage: 'Redacted crash excerpt',
	},
	copyReport: {
		id: 'app.crash-diagnostics.copy-report',
		defaultMessage: 'Copy redacted report',
	},
	copied: {
		id: 'app.crash-diagnostics.copied',
		defaultMessage: 'Copied',
	},
	openLogs: {
		id: 'app.crash-diagnostics.open-logs',
		defaultMessage: 'Open full logs',
	},
	runBisect: {
		id: 'app.crash-diagnostics.run-bisect',
		defaultMessage: 'Find crashing mod (Bisect)',
	},
	ramUpdatedTitle: {
		id: 'app.crash-diagnostics.ram-updated.title',
		defaultMessage: 'Allocated memory updated',
	},
	ramUpdatedText: {
		id: 'app.crash-diagnostics.ram-updated.text',
		defaultMessage: 'Instance max memory set to {mb} MB.',
	},
	modDisabledTitle: {
		id: 'app.crash-diagnostics.mod-disabled.title',
		defaultMessage: 'Mod disabled',
	},
	reportCopied: {
		id: 'app.crash-diagnostics.report-copied',
		defaultMessage: 'Redacted crash report copied to clipboard',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { name: instanceName })"
		width="720px"
		max-width="min(780px, 94vw)"
	>
		<div class="flex flex-col gap-4">
			<div v-if="loading" class="flex items-center justify-center gap-3 py-12">
				<SpinnerIcon class="size-6 text-brand motion-safe:animate-spin" aria-hidden="true" />
				<span class="text-sm font-medium text-secondary">
					{{ formatMessage(messages.analyzing) }}
				</span>
			</div>

			<template v-else-if="analysis">
				<div class="flex flex-wrap items-center gap-2 text-xs text-secondary tabular-nums">
					<span
						v-if="analysis.exitCode !== null && analysis.exitCode !== undefined"
						class="rounded-full bg-highlight-red px-2.5 py-0.5 font-semibold text-brand-red"
					>
						{{ formatMessage(messages.exitCodeLabel, { code: analysis.exitCode }) }}
					</span>
					<span
						v-if="analysis.crashFile"
						class="rounded-full bg-surface-4 px-2.5 py-0.5 font-medium text-contrast"
					>
						{{ analysis.crashFile }}
					</span>
					<span class="rounded-full bg-surface-4 px-2.5 py-0.5">
						RAM: {{ analysis.currentMemoryMb }} MB
					</span>
				</div>

				<div class="flex flex-col gap-2">
					<h3 class="m-0 text-sm font-semibold text-contrast">
						{{ formatMessage(messages.causesHeading) }}
					</h3>
					<div
						v-for="cause in analysis.causes"
						:key="cause.code"
						class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
					>
						<div class="flex flex-wrap items-start justify-between gap-3">
							<div class="flex min-w-0 flex-1 items-start gap-2.5">
								<component
									:is="severityIcon(cause.severity)"
									:class="['mt-0.5 size-4 shrink-0', severityClass(cause.severity)]"
									aria-hidden="true"
								/>
								<div class="flex min-w-0 flex-col gap-0.5">
									<span class="text-sm font-semibold text-contrast">{{ cause.title }}</span>
									<span class="text-xs leading-relaxed text-secondary">
										{{ cause.description }}
									</span>
								</div>
							</div>

							<Button
								v-if="cause.action === 'increase_ram' && cause.suggestedMemoryMb"
								type="colored"
								color="brand"
								size="sm"
								:disabled="busyAction !== null"
								@click="increaseMemory(cause.suggestedMemoryMb)"
							>
								<WrenchIcon aria-hidden="true" />
								{{ formatMessage(messages.increaseRam, { mb: cause.suggestedMemoryMb }) }}
							</Button>
							<span
								v-else-if="cause.action === 'open_java'"
								class="inline-flex items-center gap-1 text-xs font-medium text-brand"
							>
								<CoffeeIcon class="size-3.5" aria-hidden="true" />
								{{ formatMessage(messages.openJavaHint) }}
							</span>
						</div>

						<ul
							v-if="cause.details.length > 0"
							class="m-0 flex list-none flex-col gap-1 rounded-xl bg-surface-2 p-2.5 font-mono text-[11px] text-primary"
						>
							<li v-for="(line, index) in cause.details" :key="index" class="break-all">
								{{ line }}
							</li>
						</ul>
					</div>
				</div>

				<div v-if="analysis.suspectedMods.length > 0" class="flex flex-col gap-2">
					<h3 class="m-0 text-sm font-semibold text-contrast">
						{{ formatMessage(messages.suspectedModsHeading) }}
					</h3>
					<div class="flex flex-col gap-1.5">
						<div
							v-for="mod in analysis.suspectedMods"
							:key="mod.filePath || mod.name"
							class="flex items-center justify-between gap-3 rounded-xl border border-solid border-surface-5 bg-surface-3 px-3.5 py-2.5"
						>
							<div class="flex min-w-0 flex-col">
								<span class="truncate text-sm font-semibold text-contrast">{{ mod.name }}</span>
								<span v-if="mod.filePath" class="truncate font-mono text-[11px] text-secondary">
									{{ mod.filePath }}
								</span>
							</div>
							<Button
								v-if="mod.canDisable && mod.filePath"
								size="sm"
								:type="disabledModPaths.has(mod.filePath) ? 'quiet' : 'outlined'"
								:color="disabledModPaths.has(mod.filePath) ? undefined : 'red'"
								:disabled="disabledModPaths.has(mod.filePath) || busyAction !== null"
								@click="disableSuspectedMod(mod)"
							>
								<CheckIcon v-if="disabledModPaths.has(mod.filePath)" aria-hidden="true" />
								{{
									formatMessage(
										disabledModPaths.has(mod.filePath) ? messages.modDisabled : messages.disableMod,
									)
								}}
							</Button>
						</div>
					</div>
				</div>

				<div v-if="analysis.redactedExcerpt" class="flex flex-col gap-1.5">
					<span class="text-xs font-semibold text-secondary">
						{{ formatMessage(messages.excerptHeading) }}
					</span>
					<pre
						class="m-0 max-h-48 overflow-auto rounded-xl border border-solid border-surface-5 bg-surface-2 p-3 font-mono text-[11px] leading-relaxed text-primary"
						>{{ analysis.redactedExcerpt }}</pre
					>
				</div>

				<div class="flex flex-wrap items-center justify-end gap-2 pt-1">
					<Button type="outlined" @click="openBisect">
						<BugIcon aria-hidden="true" />
						{{ formatMessage(messages.runBisect) }}
					</Button>
					<Button type="outlined" @click="copyRedactedReport">
						<CheckIcon v-if="copiedReport" aria-hidden="true" />
						<ClipboardCopyIcon v-else aria-hidden="true" />
						{{ formatMessage(copiedReport ? messages.copied : messages.copyReport) }}
					</Button>
					<Button type="colored" color="brand" @click="openLogs">
						<TerminalSquareIcon aria-hidden="true" />
						{{ formatMessage(messages.openLogs) }}
					</Button>
				</div>
			</template>
		</div>
	</NewModal>
	<ModBisectModal ref="bisectModal" />
</template>
