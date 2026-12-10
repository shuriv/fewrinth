<script setup lang="ts">
import { CheckIcon, DownloadIcon, RefreshCwIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Button,
	Checkbox,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { install_bulk_update_content } from '@/helpers/install'
import { instanceKeys } from '@/pages/instance/query-options'
import { updateCurseForgeMod } from '@/platform/app-lib/fewrinth/commands'
import {
	checkAllInstancesUpdates,
	type InstanceOutdatedSummary,
} from '@/platform/app-lib/instances/tools-commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const checking = ref(false)
const updating = ref(false)
const summaries = ref<InstanceOutdatedSummary[]>([])
const selectedIds = ref<Set<string>>(new Set())
const updatedIds = ref<Set<string>>(new Set())

const selectedCount = computed(() => selectedIds.value.size)
const totalModsToUpdate = computed(() =>
	summaries.value
		.filter((item) => selectedIds.value.has(item.instanceId))
		.reduce((sum, item) => sum + item.items.length, 0),
)

function toggleInstance(id: string, checked: boolean) {
	const next = new Set(selectedIds.value)
	if (checked) next.add(id)
	else next.delete(id)
	selectedIds.value = next
}

async function scanAll() {
	checking.value = true
	updatedIds.value = new Set()
	try {
		const results = await checkAllInstancesUpdates()
		summaries.value = results
		selectedIds.value = new Set(results.map((item) => item.instanceId))
	} catch (error) {
		handleError(error as Error)
	} finally {
		checking.value = false
	}
}

async function updateSelected() {
	if (updating.value || selectedIds.value.size === 0) return
	updating.value = true
	let queuedCount = 0

	try {
		for (const summary of summaries.value) {
			if (!selectedIds.value.has(summary.instanceId)) continue
			if (summary.updates.length > 0) {
				await install_bulk_update_content(summary.instanceId, summary.updates)
			}
			const cfItems = summary.items.filter(
				(item) => item.source === 'curseforge' && item.cfProjectId && item.cfFileId,
			)
			for (const cf of cfItems) {
				await updateCurseForgeMod(
					summary.instanceId,
					cf.filePath,
					cf.cfProjectId!,
					cf.cfFileId!,
					cf.projectType === 'resourcepack'
						? 'resourcepack'
						: cf.projectType === 'shaderpack'
							? 'shader'
							: cf.projectType === 'datapack'
								? 'datapack'
								: 'mod',
				)
			}
			const nextUpdated = new Set(updatedIds.value)
			nextUpdated.add(summary.instanceId)
			updatedIds.value = nextUpdated
			queuedCount++
		}
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.queuedTitle),
			text: formatMessage(messages.queuedText, { count: queuedCount }),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		updating.value = false
	}
}

function show() {
	summaries.value = []
	selectedIds.value = new Set()
	updatedIds.value = new Set()
	modal.value?.show()
	void scanAll()
}

defineExpose({ show })

const messages = defineMessages({
	header: {
		id: 'app.bulk-update.header',
		defaultMessage: 'Update mods across all instances',
	},
	checking: {
		id: 'app.bulk-update.checking',
		defaultMessage: 'Checking all installed instances for updates...',
	},
	upToDateTitle: {
		id: 'app.bulk-update.up-to-date.title',
		defaultMessage: 'Everything is up to date',
	},
	upToDateDescription: {
		id: 'app.bulk-update.up-to-date.description',
		defaultMessage:
			'No Modrinth mod, resource pack, or shader updates were found across your instances.',
	},
	updatesAvailable: {
		id: 'app.bulk-update.available',
		defaultMessage: '{count} update(s)',
	},
	queuedBadge: {
		id: 'app.bulk-update.queued-badge',
		defaultMessage: 'Queued',
	},
	rescan: {
		id: 'app.bulk-update.rescan',
		defaultMessage: 'Re-check',
	},
	updateSelected: {
		id: 'app.bulk-update.update-selected',
		defaultMessage: 'Update {mods} item(s) in {instances} instance(s)',
	},
	queuedTitle: {
		id: 'app.bulk-update.queued.title',
		defaultMessage: 'Bulk updates started',
	},
	queuedText: {
		id: 'app.bulk-update.queued.text',
		defaultMessage: 'Started update jobs for {count} instance(s).',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		width="680px"
		max-width="min(740px, 94vw)"
	>
		<div class="flex flex-col gap-4">
			<div v-if="checking" class="flex items-center justify-center gap-3 py-12 text-secondary">
				<SpinnerIcon class="size-5 text-brand motion-safe:animate-spin" aria-hidden="true" />
				<span class="text-sm font-medium">{{ formatMessage(messages.checking) }}</span>
			</div>

			<div
				v-else-if="summaries.length === 0"
				class="flex flex-col items-center gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-8 text-center"
			>
				<div
					class="flex size-11 items-center justify-center rounded-xl bg-highlight-green text-green"
				>
					<CheckIcon class="size-5" aria-hidden="true" />
				</div>
				<span class="text-base font-semibold text-contrast">
					{{ formatMessage(messages.upToDateTitle) }}
				</span>
				<p class="m-0 max-w-md text-xs leading-relaxed text-secondary">
					{{ formatMessage(messages.upToDateDescription) }}
				</p>
			</div>

			<div v-else class="flex max-h-[52vh] flex-col gap-2.5 overflow-y-auto pr-1">
				<div
					v-for="summary in summaries"
					:key="summary.instanceId"
					class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
				>
					<div class="flex items-center justify-between gap-3">
						<label class="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5">
							<Checkbox
								:model-value="selectedIds.has(summary.instanceId)"
								:disabled="updating || updatedIds.has(summary.instanceId)"
								@update:model-value="(val) => toggleInstance(summary.instanceId, val)"
							/>
							<div class="flex min-w-0 flex-col">
								<span class="truncate text-sm font-semibold text-contrast">
									{{ summary.instanceName }}
								</span>
								<span class="text-xs text-secondary capitalize">
									{{ summary.gameVersion }} · {{ summary.loader }}
								</span>
							</div>
						</label>

						<span
							v-if="updatedIds.has(summary.instanceId)"
							class="shrink-0 rounded-full bg-highlight-green px-2.5 py-0.5 text-xs font-semibold text-green"
						>
							{{ formatMessage(messages.queuedBadge) }}
						</span>
						<span
							v-else
							class="shrink-0 rounded-full bg-brand-highlight px-2.5 py-0.5 text-xs font-semibold text-brand tabular-nums"
						>
							{{ formatMessage(messages.updatesAvailable, { count: summary.items.length }) }}
						</span>
					</div>

					<div class="flex flex-wrap gap-1.5 pl-7">
						<span
							v-for="item in summary.items.slice(0, 8)"
							:key="item.filePath"
							class="inline-flex items-center gap-1 rounded-lg bg-surface-2 px-2 py-0.5 text-[11px] text-primary"
						>
							<span
								class="size-1.5 rounded-full"
								:class="item.source === 'curseforge' ? 'bg-[#f16436]' : 'bg-[#1bd96a]'"
								aria-hidden="true"
							/>
							{{ item.name }}
						</span>
						<span
							v-if="summary.items.length > 8"
							class="rounded-lg bg-surface-2 px-2 py-0.5 text-[11px] font-medium text-secondary tabular-nums"
						>
							+{{ summary.items.length - 8 }}
						</span>
					</div>
				</div>
			</div>

			<div class="flex flex-wrap items-center justify-between gap-2 pt-1">
				<Button type="quiet" :disabled="checking || updating" @click="scanAll">
					<RefreshCwIcon aria-hidden="true" />
					{{ formatMessage(messages.rescan) }}
				</Button>
				<Button
					v-if="summaries.length > 0"
					type="colored"
					color="brand"
					:disabled="checking || updating || selectedCount === 0"
					@click="updateSelected"
				>
					<SpinnerIcon v-if="updating" class="motion-safe:animate-spin" aria-hidden="true" />
					<DownloadIcon v-else aria-hidden="true" />
					{{
						formatMessage(messages.updateSelected, {
							mods: totalModsToUpdate,
							instances: selectedCount,
						})
					}}
				</Button>
			</div>
		</div>
	</NewModal>
</template>
