<script setup lang="ts">
import { DatabaseIcon, LoaderCircleIcon, SparklesIcon, TrashIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'

import {
	getCasUsageSummary,
	indexAllInstancesIntoCas,
	runCasGc,
} from '@/platform/app-lib/fewrinth/commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()
const queryClient = useQueryClient()

const casQueryKey = ['fewrinth', 'cas-usage'] as const

const { data: casUsage, isPending: loading } = useQuery({
	queryKey: casQueryKey,
	networkMode: 'always',
	queryFn: () => getCasUsageSummary(),
})

const indexMutation = useMutation({
	networkMode: 'always',
	mutationFn: () => indexAllInstancesIntoCas(),
	onSuccess: (report) => {
		queryClient.setQueryData(casQueryKey, report.summary)
		addNotification({
			type: 'success',
			title: formatMessage(messages.indexSuccessTitle),
			text: formatMessage(messages.indexSuccessText, {
				instances: report.instancesIndexed,
				linked: report.hardLinked,
			}),
		})
	},
	onError: handleError,
})

const gcMutation = useMutation({
	networkMode: 'always',
	mutationFn: () => runCasGc(0),
	onSuccess: (report) => {
		void queryClient.invalidateQueries({ queryKey: casQueryKey })
		const totalFreed = report.freedBytes + report.tmpFreedBytes
		addNotification({
			type: 'success',
			title: formatMessage(messages.gcSuccessTitle),
			text:
				totalFreed > 0
					? formatMessage(messages.gcSuccessFreed, {
							count: report.removed,
							size: formatBytes(totalFreed, 1),
						})
					: formatMessage(messages.gcNothing),
		})
	},
	onError: handleError,
})

const busy = computed(
	() => loading.value || indexMutation.isPending.value || gcMutation.isPending.value,
)

const messages = defineMessages({
	title: {
		id: 'app.settings.cas.title',
		defaultMessage: 'Fewrinth CAS deduplication',
	},
	description: {
		id: 'app.settings.cas.description',
		defaultMessage:
			'Store shared mods, resource packs, and shaders once and hard-link them across instances using fewrinth.json manifests.',
	},
	storedObjects: {
		id: 'app.settings.cas.stored-objects',
		defaultMessage: 'Stored objects',
	},
	savedSpace: {
		id: 'app.settings.cas.saved-space',
		defaultMessage: 'Saved by deduplication',
	},
	unreferenced: {
		id: 'app.settings.cas.unreferenced',
		defaultMessage: 'Unused in CAS',
	},
	objectsCount: {
		id: 'app.settings.cas.objects-count',
		defaultMessage: '{count, number} objects',
	},
	linksAcross: {
		id: 'app.settings.cas.links-across',
		defaultMessage: '{links, number} links · {instances, number} instances',
	},
	optimizeButton: {
		id: 'app.settings.cas.optimize',
		defaultMessage: 'Deduplicate instances',
	},
	optimizingButton: {
		id: 'app.settings.cas.optimizing',
		defaultMessage: 'Indexing...',
	},
	gcButton: {
		id: 'app.settings.cas.gc',
		defaultMessage: 'Run CAS GC',
	},
	gcRunningButton: {
		id: 'app.settings.cas.gc-running',
		defaultMessage: 'Cleaning...',
	},
	indexSuccessTitle: {
		id: 'app.settings.cas.index-success.title',
		defaultMessage: 'Instances indexed into CAS',
	},
	indexSuccessText: {
		id: 'app.settings.cas.index-success.text',
		defaultMessage: 'Indexed {instances} instance(s) and hard-linked {linked} asset(s).',
	},
	gcSuccessTitle: {
		id: 'app.settings.cas.gc-success.title',
		defaultMessage: 'CAS garbage collection finished',
	},
	gcSuccessFreed: {
		id: 'app.settings.cas.gc-success.freed',
		defaultMessage: 'Removed {count} unused object(s) and freed {size}.',
	},
	gcNothing: {
		id: 'app.settings.cas.gc-success.nothing',
		defaultMessage: 'No unused CAS objects to remove.',
	},
})
</script>

<template>
	<section class="flex flex-col gap-4" aria-labelledby="fewrinth-cas-title">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-2">
				<DatabaseIcon class="size-5 text-brand" aria-hidden="true" />
				<h2 id="fewrinth-cas-title" class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.title) }}
				</h2>
			</div>
			<p class="m-0 text-secondary">
				{{ formatMessage(messages.description) }}
			</p>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
			<div
				class="flex flex-col gap-1 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<span class="text-xs font-medium text-secondary">
					{{ formatMessage(messages.storedObjects) }}
				</span>
				<span class="text-xl font-bold text-contrast tabular-nums">
					{{ casUsage ? formatBytes(casUsage.totalBytes, 1) : '—' }}
				</span>
				<span class="text-xs text-secondary tabular-nums">
					{{ casUsage ? formatMessage(messages.objectsCount, { count: casUsage.objects }) : '' }}
				</span>
			</div>

			<div
				class="flex flex-col gap-1 rounded-2xl border border-solid border-brand/30 bg-brand-highlight p-4"
			>
				<span class="text-xs font-medium text-brand">
					{{ formatMessage(messages.savedSpace) }}
				</span>
				<span class="text-xl font-bold text-contrast tabular-nums">
					{{ casUsage ? formatBytes(casUsage.dedupSavedBytes, 1) : '—' }}
				</span>
				<span class="text-xs text-secondary tabular-nums">
					{{
						casUsage
							? formatMessage(messages.linksAcross, {
									links: casUsage.totalLinks,
									instances: casUsage.manifestInstances,
								})
							: ''
					}}
				</span>
			</div>

			<div
				class="flex flex-col gap-1 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<span class="text-xs font-medium text-secondary">
					{{ formatMessage(messages.unreferenced) }}
				</span>
				<span class="text-xl font-bold text-contrast tabular-nums">
					{{ casUsage ? formatBytes(casUsage.unreferencedBytes, 1) : '—' }}
				</span>
				<span class="text-xs text-secondary tabular-nums">
					{{
						casUsage
							? formatMessage(messages.objectsCount, { count: casUsage.unreferencedObjects })
							: ''
					}}
				</span>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<Button type="colored" color="brand" :disabled="busy" @click="indexMutation.mutate()">
				<LoaderCircleIcon
					v-if="indexMutation.isPending.value"
					class="motion-safe:animate-spin"
					aria-hidden="true"
				/>
				<SparklesIcon v-else aria-hidden="true" />
				{{
					formatMessage(
						indexMutation.isPending.value ? messages.optimizingButton : messages.optimizeButton,
					)
				}}
			</Button>

			<Button
				type="outlined"
				color="red"
				:disabled="busy || !casUsage || casUsage.unreferencedObjects === 0"
				@click="gcMutation.mutate()"
			>
				<LoaderCircleIcon
					v-if="gcMutation.isPending.value"
					class="motion-safe:animate-spin"
					aria-hidden="true"
				/>
				<TrashIcon v-else aria-hidden="true" />
				{{
					formatMessage(gcMutation.isPending.value ? messages.gcRunningButton : messages.gcButton)
				}}
			</Button>
		</div>

		<hr class="m-0 w-full border-0 border-t border-solid border-surface-5" />
	</section>
</template>
