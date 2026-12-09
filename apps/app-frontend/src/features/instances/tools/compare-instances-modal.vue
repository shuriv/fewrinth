<script setup lang="ts">
import { ArrowLeftRightIcon, CheckIcon, ChevronRightIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Button,
	Checkbox,
	Combobox,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'

import { list as listInstances } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	diffInstances,
	type InstanceDiff,
	transferInstanceItems,
} from '@/platform/app-lib/instances/tools-commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()
const queryClient = useQueryClient()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const instances = ref<GameInstance[]>([])
const leftId = ref<string>('')
const rightId = ref<string>('')
const loading = ref(false)
const transferring = ref(false)
const diff = ref<InstanceDiff | null>(null)
const activeTab = ref<'content' | 'configs'>('content')

const selectedLeftContent = ref<Set<string>>(new Set())
const selectedRightContent = ref<Set<string>>(new Set())
const selectedLeftConfigs = ref<Set<string>>(new Set())
const selectedRightConfigs = ref<Set<string>>(new Set())

const instanceOptions = computed(() =>
	instances.value.map((inst) => ({
		value: inst.id,
		label: `${inst.name} (${inst.game_version} · ${inst.loader})`,
	})),
)

const canCompare = computed(
	() => !!leftId.value && !!rightId.value && leftId.value !== rightId.value,
)

function clearSelections() {
	selectedLeftContent.value = new Set()
	selectedRightContent.value = new Set()
	selectedLeftConfigs.value = new Set()
	selectedRightConfigs.value = new Set()
}

function toggleSet(target: { value: Set<string> }, value: string, checked: boolean) {
	const next = new Set(target.value)
	if (checked) next.add(value)
	else next.delete(value)
	target.value = next
}

async function runDiff() {
	if (!canCompare.value) {
		diff.value = null
		return
	}
	loading.value = true
	clearSelections()
	try {
		diff.value = await diffInstances(leftId.value, rightId.value)
	} catch (error) {
		handleError(error as Error)
		diff.value = null
	} finally {
		loading.value = false
	}
}

watch([leftId, rightId], () => {
	if (canCompare.value) {
		void runDiff()
	} else {
		diff.value = null
	}
})

async function copyLeftToRight() {
	if (!diff.value || transferring.value) return
	const contentPaths = [...selectedLeftContent.value]
	const configPaths = [...selectedLeftConfigs.value]
	if (contentPaths.length === 0 && configPaths.length === 0) return

	transferring.value = true
	try {
		const report = await transferInstanceItems(
			diff.value.leftId,
			diff.value.rightId,
			contentPaths,
			configPaths,
			true,
		)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.transferSuccessTitle),
			text: formatMessage(messages.transferSuccessText, {
				count: report.contentCopied + report.configsCopied,
				target: diff.value.rightName,
			}),
		})
		await runDiff()
	} catch (error) {
		handleError(error as Error)
	} finally {
		transferring.value = false
	}
}

async function copyRightToLeft() {
	if (!diff.value || transferring.value) return
	const contentPaths = [...selectedRightContent.value]
	const configPaths = [...selectedRightConfigs.value]
	if (contentPaths.length === 0 && configPaths.length === 0) return

	transferring.value = true
	try {
		const report = await transferInstanceItems(
			diff.value.rightId,
			diff.value.leftId,
			contentPaths,
			configPaths,
			true,
		)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.transferSuccessTitle),
			text: formatMessage(messages.transferSuccessText, {
				count: report.contentCopied + report.configsCopied,
				target: diff.value.leftName,
			}),
		})
		await runDiff()
	} catch (error) {
		handleError(error as Error)
	} finally {
		transferring.value = false
	}
}

async function show(initialLeftId?: string) {
	diff.value = null
	activeTab.value = 'content'
	clearSelections()
	modal.value?.show()
	try {
		const list = await listInstances()
		instances.value = [...list].sort((a, b) => a.name.localeCompare(b.name))
		leftId.value = initialLeftId || instances.value[0]?.id || ''
		const other = instances.value.find((inst) => inst.id !== leftId.value)
		rightId.value = other?.id || ''
	} catch (error) {
		handleError(error as Error)
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: {
		id: 'app.instance-compare.header',
		defaultMessage: 'Compare & transfer between instances',
	},
	leftLabel: {
		id: 'app.instance-compare.left',
		defaultMessage: 'Instance A',
	},
	rightLabel: {
		id: 'app.instance-compare.right',
		defaultMessage: 'Instance B',
	},
	selectPlaceholder: {
		id: 'app.instance-compare.select',
		defaultMessage: 'Select an instance...',
	},
	tabContent: {
		id: 'app.instance-compare.tab.content',
		defaultMessage: 'Mods & packs',
	},
	tabConfigs: {
		id: 'app.instance-compare.tab.configs',
		defaultMessage: 'Configs',
	},
	onlyIn: {
		id: 'app.instance-compare.only-in',
		defaultMessage: 'Only in {name} ({count})',
	},
	differentVersions: {
		id: 'app.instance-compare.different-versions',
		defaultMessage: 'Different versions ({count})',
	},
	modifiedConfigs: {
		id: 'app.instance-compare.modified-configs',
		defaultMessage: 'Modified in both ({count})',
	},
	identicalSummary: {
		id: 'app.instance-compare.identical',
		defaultMessage: '{count} identical item(s)',
	},
	noDifferences: {
		id: 'app.instance-compare.no-differences',
		defaultMessage: 'No differences found in this category.',
	},
	copyAtoB: {
		id: 'app.instance-compare.copy-a-to-b',
		defaultMessage: 'Copy selected A → B ({count})',
	},
	copyBtoA: {
		id: 'app.instance-compare.copy-b-to-a',
		defaultMessage: 'Copy selected B → A ({count})',
	},
	transferSuccessTitle: {
		id: 'app.instance-compare.transfer.title',
		defaultMessage: 'Files transferred',
	},
	transferSuccessText: {
		id: 'app.instance-compare.transfer.text',
		defaultMessage: 'Copied {count} item(s) to {target}.',
	},
	needTwoInstances: {
		id: 'app.instance-compare.need-two',
		defaultMessage: 'Select two different instances to compare their mods and config files.',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		width="840px"
		max-width="min(880px, 94vw)"
	>
		<div class="flex flex-col gap-4">
			<div class="grid grid-cols-1 items-end gap-3 md:grid-cols-[1fr_auto_1fr]">
				<div class="flex flex-col gap-1">
					<span class="text-xs font-semibold text-secondary">
						{{ formatMessage(messages.leftLabel) }}
					</span>
					<Combobox
						v-model="leftId"
						:options="instanceOptions"
						:placeholder="formatMessage(messages.selectPlaceholder)"
					/>
				</div>
				<div class="hidden items-center justify-center pb-2 text-secondary md:flex">
					<ArrowLeftRightIcon class="size-5" aria-hidden="true" />
				</div>
				<div class="flex flex-col gap-1">
					<span class="text-xs font-semibold text-secondary">
						{{ formatMessage(messages.rightLabel) }}
					</span>
					<Combobox
						v-model="rightId"
						:options="instanceOptions"
						:placeholder="formatMessage(messages.selectPlaceholder)"
					/>
				</div>
			</div>

			<div v-if="loading" class="flex items-center justify-center gap-2 py-10 text-secondary">
				<SpinnerIcon class="size-5 text-brand motion-safe:animate-spin" aria-hidden="true" />
			</div>

			<p v-else-if="!diff" class="m-0 py-8 text-center text-sm text-secondary">
				{{ formatMessage(messages.needTwoInstances) }}
			</p>

			<template v-else>
				<div
					class="grid grid-cols-1 gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 px-4 py-2.5 text-xs md:grid-cols-[1fr_auto_1fr] md:items-center"
				>
					<div class="flex min-w-0 items-center justify-between gap-2">
						<span class="truncate font-semibold text-contrast">{{ diff.leftName }}</span>
						<span
							class="shrink-0 rounded-full bg-surface-4 px-2 py-0.5 font-medium text-primary tabular-nums"
						>
							{{ diff.leftLoader }} · {{ diff.leftGameVersion }}
						</span>
					</div>
					<span class="hidden text-secondary md:inline">vs</span>
					<div class="flex min-w-0 items-center justify-between gap-2">
						<span class="truncate font-semibold text-contrast">{{ diff.rightName }}</span>
						<span
							class="shrink-0 rounded-full bg-surface-4 px-2 py-0.5 font-medium text-primary tabular-nums"
						>
							{{ diff.rightLoader }} · {{ diff.rightGameVersion }}
						</span>
					</div>
				</div>

				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<Button
							size="sm"
							:type="activeTab === 'content' ? 'colored' : 'quiet'"
							:color="activeTab === 'content' ? 'brand' : undefined"
							@click="activeTab = 'content'"
						>
							{{ formatMessage(messages.tabContent) }}
						</Button>
						<Button
							size="sm"
							:type="activeTab === 'configs' ? 'colored' : 'quiet'"
							:color="activeTab === 'configs' ? 'brand' : undefined"
							@click="activeTab = 'configs'"
						>
							{{ formatMessage(messages.tabConfigs) }}
						</Button>
					</div>
					<span class="text-xs font-medium text-secondary tabular-nums">
						<CheckIcon class="mr-1 inline size-3.5 text-green" aria-hidden="true" />
						{{
							formatMessage(messages.identicalSummary, {
								count: activeTab === 'content' ? diff.sameCount : diff.configsSameCount,
							})
						}}
					</span>
				</div>

				<div
					v-if="activeTab === 'content'"
					class="flex max-h-[50vh] flex-col gap-4 overflow-y-auto pr-1"
				>
					<div class="grid grid-cols-1 gap-3 md:grid-cols-2">
						<div
							class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
						>
							<span class="text-xs font-semibold text-contrast tabular-nums">
								{{
									formatMessage(messages.onlyIn, {
										name: diff.leftName,
										count: diff.onlyInLeft.length,
									})
								}}
							</span>
							<p v-if="diff.onlyInLeft.length === 0" class="m-0 text-xs text-secondary">
								{{ formatMessage(messages.noDifferences) }}
							</p>
							<label
								v-for="item in diff.onlyInLeft"
								:key="item.filePath"
								class="flex cursor-pointer items-center gap-2 rounded-xl bg-surface-2 px-2.5 py-2 text-xs"
							>
								<Checkbox
									:model-value="selectedLeftContent.has(item.filePath)"
									@update:model-value="(val) => toggleSet(selectedLeftContent, item.filePath, val)"
								/>
								<div class="flex min-w-0 flex-1 flex-col">
									<span class="truncate font-semibold text-contrast">{{ item.name }}</span>
									<span class="truncate text-[11px] text-secondary">
										{{ item.versionNumber || item.fileName }}
									</span>
								</div>
							</label>
						</div>

						<div
							class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
						>
							<span class="text-xs font-semibold text-contrast tabular-nums">
								{{
									formatMessage(messages.onlyIn, {
										name: diff.rightName,
										count: diff.onlyInRight.length,
									})
								}}
							</span>
							<p v-if="diff.onlyInRight.length === 0" class="m-0 text-xs text-secondary">
								{{ formatMessage(messages.noDifferences) }}
							</p>
							<label
								v-for="item in diff.onlyInRight"
								:key="item.filePath"
								class="flex cursor-pointer items-center gap-2 rounded-xl bg-surface-2 px-2.5 py-2 text-xs"
							>
								<Checkbox
									:model-value="selectedRightContent.has(item.filePath)"
									@update:model-value="(val) => toggleSet(selectedRightContent, item.filePath, val)"
								/>
								<div class="flex min-w-0 flex-1 flex-col">
									<span class="truncate font-semibold text-contrast">{{ item.name }}</span>
									<span class="truncate text-[11px] text-secondary">
										{{ item.versionNumber || item.fileName }}
									</span>
								</div>
							</label>
						</div>
					</div>

					<div
						v-if="diff.differentVersion.length > 0"
						class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
					>
						<span class="text-xs font-semibold text-orange tabular-nums">
							{{
								formatMessage(messages.differentVersions, { count: diff.differentVersion.length })
							}}
						</span>
						<div
							v-for="pair in diff.differentVersion"
							:key="pair.key"
							class="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-surface-2 px-3 py-2 text-xs"
						>
							<label class="flex cursor-pointer items-center gap-2">
								<Checkbox
									:model-value="selectedLeftContent.has(pair.left.filePath)"
									@update:model-value="
										(val) => toggleSet(selectedLeftContent, pair.left.filePath, val)
									"
								/>
								<span class="font-semibold text-contrast">{{ pair.name }}</span>
							</label>
							<div class="flex items-center gap-2 text-[11px] text-secondary tabular-nums">
								<span>{{ pair.left.versionNumber || pair.left.fileName }}</span>
								<ChevronRightIcon class="size-3.5" aria-hidden="true" />
								<span>{{ pair.right.versionNumber || pair.right.fileName }}</span>
							</div>
						</div>
					</div>
				</div>

				<div v-else class="flex max-h-[50vh] flex-col gap-4 overflow-y-auto pr-1">
					<div class="grid grid-cols-1 gap-3 md:grid-cols-2">
						<div
							class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
						>
							<span class="text-xs font-semibold text-contrast tabular-nums">
								{{
									formatMessage(messages.onlyIn, {
										name: diff.leftName,
										count: diff.configsOnlyInLeft.length,
									})
								}}
							</span>
							<p v-if="diff.configsOnlyInLeft.length === 0" class="m-0 text-xs text-secondary">
								{{ formatMessage(messages.noDifferences) }}
							</p>
							<label
								v-for="cfg in diff.configsOnlyInLeft"
								:key="cfg.path"
								class="flex cursor-pointer items-center gap-2 rounded-xl bg-surface-2 px-2.5 py-2 text-xs"
							>
								<Checkbox
									:model-value="selectedLeftConfigs.has(cfg.path)"
									@update:model-value="(val) => toggleSet(selectedLeftConfigs, cfg.path, val)"
								/>
								<span class="min-w-0 flex-1 truncate font-mono text-[11px] text-contrast">
									{{ cfg.path }}
								</span>
								<span v-if="cfg.leftSize != null" class="text-[11px] text-secondary tabular-nums">
									{{ formatBytes(cfg.leftSize, 1) }}
								</span>
							</label>
						</div>

						<div
							class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
						>
							<span class="text-xs font-semibold text-contrast tabular-nums">
								{{
									formatMessage(messages.onlyIn, {
										name: diff.rightName,
										count: diff.configsOnlyInRight.length,
									})
								}}
							</span>
							<p v-if="diff.configsOnlyInRight.length === 0" class="m-0 text-xs text-secondary">
								{{ formatMessage(messages.noDifferences) }}
							</p>
							<label
								v-for="cfg in diff.configsOnlyInRight"
								:key="cfg.path"
								class="flex cursor-pointer items-center gap-2 rounded-xl bg-surface-2 px-2.5 py-2 text-xs"
							>
								<Checkbox
									:model-value="selectedRightConfigs.has(cfg.path)"
									@update:model-value="(val) => toggleSet(selectedRightConfigs, cfg.path, val)"
								/>
								<span class="min-w-0 flex-1 truncate font-mono text-[11px] text-contrast">
									{{ cfg.path }}
								</span>
								<span v-if="cfg.rightSize != null" class="text-[11px] text-secondary tabular-nums">
									{{ formatBytes(cfg.rightSize, 1) }}
								</span>
							</label>
						</div>
					</div>

					<div
						v-if="diff.configsDifferent.length > 0"
						class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
					>
						<span class="text-xs font-semibold text-orange tabular-nums">
							{{ formatMessage(messages.modifiedConfigs, { count: diff.configsDifferent.length }) }}
						</span>
						<label
							v-for="cfg in diff.configsDifferent"
							:key="cfg.path"
							class="flex cursor-pointer items-center gap-2 rounded-xl bg-surface-2 px-2.5 py-2 text-xs"
						>
							<Checkbox
								:model-value="selectedLeftConfigs.has(cfg.path)"
								@update:model-value="(val) => toggleSet(selectedLeftConfigs, cfg.path, val)"
							/>
							<span class="min-w-0 flex-1 truncate font-mono text-[11px] text-contrast">
								{{ cfg.path }}
							</span>
							<span class="text-[11px] text-secondary tabular-nums">
								{{ cfg.leftSize != null ? formatBytes(cfg.leftSize, 1) : '—' }} →
								{{ cfg.rightSize != null ? formatBytes(cfg.rightSize, 1) : '—' }}
							</span>
						</label>
					</div>
				</div>

				<div
					class="flex flex-wrap items-center justify-end gap-2 border-0 border-t border-solid border-surface-5 pt-3"
				>
					<Button
						type="outlined"
						:disabled="transferring || selectedRightContent.size + selectedRightConfigs.size === 0"
						@click="copyRightToLeft"
					>
						<SpinnerIcon v-if="transferring" class="motion-safe:animate-spin" aria-hidden="true" />
						{{
							formatMessage(messages.copyBtoA, {
								count: selectedRightContent.size + selectedRightConfigs.size,
							})
						}}
					</Button>
					<Button
						type="colored"
						color="brand"
						:disabled="transferring || selectedLeftContent.size + selectedLeftConfigs.size === 0"
						@click="copyLeftToRight"
					>
						<SpinnerIcon v-if="transferring" class="motion-safe:animate-spin" aria-hidden="true" />
						{{
							formatMessage(messages.copyAtoB, {
								count: selectedLeftContent.size + selectedLeftConfigs.size,
							})
						}}
					</Button>
				</div>
			</template>
		</div>
	</NewModal>
</template>
