<template>
	<PageHeader :title="instance.name">
		<template #leading>
			<Avatar
				:src="iconSrc"
				:alt="instance.name"
				size="64px"
				:tint-by="instance.id"
				pad-transparent-corners
			/>
		</template>

		<template
			v-if="instance.launch_blocked || (instance.shared_instance && !instance.quarantined)"
			#badges
		>
			<PageHeaderBadgeItem
				v-if="instance.launch_blocked"
				:icon="LockIcon"
				:aria-label="formatMessage(messages.lockedAria)"
				class="!border-orange !bg-highlight-orange !text-orange"
			>
				{{ formatMessage(messages.lockedBadge) }}
			</PageHeaderBadgeItem>
			<PageHeaderBadgeItem
				v-else
				:tooltip="sharedInstanceTooltip"
				:aria-label="formatMessage(messages.sharedAria)"
				class="!border-blue !bg-highlight-blue !text-blue"
			>
				{{ formatMessage(messages.sharedBadge) }}
				<UnknownIcon class="block size-4 shrink-0 text-current" aria-hidden="true" />
			</PageHeaderBadgeItem>
		</template>

		<template #metadata>
			<InstanceHeaderServerMetadata
				v-if="isServerInstance"
				:loading-server-ping="loadingServerPing"
				:players-online="playersOnline"
				:status-online="statusOnline"
				:hosting-status="hostingStatus"
				:ping="ping"
				:minecraft-server="minecraftServer"
				:show-instance-play-time="showInstancePlayTime"
				:playtime-label="playtimeLabel ?? formatMessage(messages.neverPlayed)"
			/>
			<PageHeaderMetadata v-else>
				<PageHeaderMetadataItem
					:icon="TagIcon"
					:icon-props="{ tag: loaderDisplayName, enforceType: 'loader' }"
					:tooltip="formatMessage(messages.loaderAndVersionTooltip)"
				>
					{{ loaderLabel }}
				</PageHeaderMetadataItem>
				<PageHeaderMetadataItem
					v-if="showInstancePlayTime && playtimeLabel"
					:icon="TimerIcon"
					:tooltip="formatMessage(messages.totalPlaytimeTooltip)"
				>
					{{ playtimeLabel }}
				</PageHeaderMetadataItem>
				<PageHeaderMetadataTimeItem
					v-if="instance.last_played"
					:icon="ClockIcon"
					:date="instance.last_played"
					:label="formatMessage(messages.lastPlayed)"
				/>
				<PageHeaderMetadataItem
					v-else
					:icon="ClockIcon"
					:tooltip="formatMessage(messages.lastPlayed)"
				>
					{{ formatMessage(messages.neverPlayed) }}
				</PageHeaderMetadataItem>
			</PageHeaderMetadata>
		</template>

		<template #actions>
			<PageHeaderActions>
				<Button
					v-if="playing"
					type="colored"
					color="red"
					size="xl"
					native-type="button"
					:disabled="stopping"
					@click="emit('stop')"
				>
					<StopCircleIcon />
					{{
						stopping ? formatMessage(messages.stopping) : formatMessage(commonMessages.stopButton)
					}}
				</Button>
				<Button
					v-else-if="isInstalling"
					type="colored"
					color="brand"
					size="xl"
					native-type="button"
					disabled
				>
					{{ formatMessage(commonMessages.installingLabel) }}
				</Button>
				<Button
					v-else-if="instance.launch_blocked"
					v-tooltip="formatMessage(messages.lockedPlayTooltip)"
					type="colored"
					color="brand"
					size="xl"
					native-type="button"
					disabled
				>
					<PlayIcon />
					{{ formatMessage(commonMessages.playButton) }}
				</Button>
				<Button
					v-else-if="instance.install_stage !== 'installed'"
					type="colored"
					color="brand"
					size="xl"
					native-type="button"
					@click="emit('repair')"
				>
					<DownloadIcon />
					{{ formatMessage(messages.repair) }}
				</Button>
				<SplitButton
					v-else-if="!loading && isServerInstance"
					type="colored"
					color="brand"
					size="xl"
					:options="serverPlayOptions"
					:menu-label="formatMessage(messages.launchInstance)"
					@click="emit('playServer')"
				>
					<PlayIcon />
					{{ formatMessage(commonMessages.playButton) }}
				</SplitButton>
				<Button
					v-else-if="!loading"
					type="colored"
					color="brand"
					size="xl"
					native-type="button"
					@click="emit('play')"
				>
					<PlayIcon />
					{{ formatMessage(commonMessages.playButton) }}
				</Button>
				<Button v-else type="colored" color="brand" size="xl" native-type="button" disabled>{{
					formatMessage(messages.starting)
				}}</Button>

				<IconButton
					v-tooltip="formatMessage(messages.instanceSettings)"
					size="xl"
					:label="formatMessage(messages.instanceSettings)"
					native-type="button"
					@click="emit('settings')"
				>
					<SettingsIcon />
				</IconButton>
				<TeleportOverflowMenu
					type="quiet"
					size="xl"
					:label="formatMessage(messages.moreActions)"
					:tooltip="formatMessage(messages.moreActions)"
					:options="moreActions"
				>
					<MoreVerticalIcon />
				</TeleportOverflowMenu>
			</PageHeaderActions>
		</template>
	</PageHeader>
</template>

<script setup lang="ts">
import type { Labrinth, SharedInstances } from '@modrinth/api-client'
import {
	BugIcon,
	ClockIcon,
	DownloadIcon,
	ExternalIcon,
	EyeIcon,
	EyeOffIcon,
	FileCodeIcon,
	FolderOpenIcon,
	HistoryIcon,
	LockIcon,
	MoreVerticalIcon,
	PackageIcon,
	PlayIcon,
	ReportIcon,
	ServerIcon,
	SettingsIcon,
	SparklesIcon,
	StopCircleIcon,
	TimerIcon,
	UnknownIcon,
} from '@modrinth/assets'
import { Button, IconButton, SplitButton, TeleportOverflowMenu } from '@modrinth/ui'
import {
	Avatar,
	type ButtonMenuOption,
	commonMessages,
	defineMessages,
	formatLoaderLabel,
	PageHeader,
	PageHeaderActions,
	PageHeaderBadgeItem,
	PageHeaderMetadata,
	PageHeaderMetadataItem,
	PageHeaderMetadataTimeItem,
	type ServerLoader,
	TagIcon,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

import { libraryInstanceMessages } from '@/features/library/messages'
import type { GameInstance } from '@/helpers/types'

import InstanceHeaderServerMetadata from './instance-page-header-server-metadata.vue'

const messages = defineMessages({
	createShortcut: {
		id: 'instance.action.create-shortcut',
		defaultMessage: 'Create shortcut',
	},
	exportModpack: {
		id: 'instance.action.export-modpack',
		defaultMessage: 'Export modpack',
	},
	configEditor: {
		id: 'instance.action.config-editor',
		defaultMessage: 'Config editor',
	},
	optimizationPresets: {
		id: 'instance.action.optimization',
		defaultMessage: 'Optimization & JVM presets',
	},
	exportServerPack: {
		id: 'instance.action.export-server',
		defaultMessage: 'Export server pack',
	},
	modBisect: {
		id: 'instance.action.mod-bisect',
		defaultMessage: 'Mod Bisect (find crashing mod)',
	},
	backupNow: {
		id: 'instance.action.backup-now',
		defaultMessage: 'Back up now',
	},
	instanceSettings: {
		id: 'instance.action.settings',
		defaultMessage: 'Instance settings',
	},
	launchInstance: {
		id: 'instance.action.launch-instance',
		defaultMessage: 'Launch instance',
	},
	moreActions: {
		id: 'instance.action.more-actions',
		defaultMessage: 'More actions',
	},
	neverPlayed: {
		id: 'instance.playtime.never-played',
		defaultMessage: 'Never played',
	},
	lastPlayed: {
		id: 'instance.last-played',
		defaultMessage: 'Last played',
	},
	openFolder: {
		id: 'instance.action.open-folder',
		defaultMessage: 'Open folder',
	},
	repair: {
		id: 'instance.action.repair',
		defaultMessage: 'Repair',
	},
	lockedPlayTooltip: {
		id: 'instance.locked.play-tooltip',
		defaultMessage: 'This instance has been locked',
	},
	starting: {
		id: 'instance.action.starting',
		defaultMessage: 'Starting...',
	},
	stopping: {
		id: 'instance.action.stopping',
		defaultMessage: 'Stopping...',
	},
	sharedInstanceTooltip: {
		id: 'instance.shared-instance.tooltip',
		defaultMessage: "This instance's content is being managed by someone else.",
	},
	sharedInstanceOwnerTooltip: {
		id: 'instance.shared-instance.owner-tooltip',
		defaultMessage: "This instance's content is being shared to other users.",
	},
	lockedBadge: { id: 'instance.badge.locked', defaultMessage: 'Locked' },
	lockedAria: {
		id: 'instance.badge.locked.aria',
		defaultMessage: 'Locked instance information',
	},
	sharedBadge: { id: 'instance.badge.shared', defaultMessage: 'Shared' },
	sharedAria: {
		id: 'instance.badge.shared.aria',
		defaultMessage: 'Shared instance information',
	},
	loaderAndVersionTooltip: {
		id: 'instance.metadata.loader-and-version',
		defaultMessage: 'Mod loader and Minecraft version',
	},
	totalPlaytimeTooltip: {
		id: 'instance.metadata.total-playtime',
		defaultMessage: 'Total playtime',
	},
	playtimeHours: {
		id: 'instance.playtime.hours',
		defaultMessage: '{count, plural, one {# hour} other {# hours}}',
	},
	playtimeMinutes: {
		id: 'instance.playtime.minutes',
		defaultMessage: '{count, plural, one {# minute} other {# minutes}}',
	},
	playtimeSeconds: {
		id: 'instance.playtime.seconds',
		defaultMessage: '{count, plural, one {# second} other {# seconds}}',
	},
})

const props = withDefaults(
	defineProps<{
		instance: GameInstance
		iconSrc?: string | null
		isServerInstance?: boolean
		showInstancePlayTime?: boolean
		timePlayed?: number
		playing?: boolean
		loading?: boolean
		stopping?: boolean
		loadingServerPing?: boolean
		playersOnline?: number
		hostingStatus?: SharedInstances.Instances.v1.OnlineStatus
		statusOnline?: boolean
		ping?: number
		minecraftServer?: Labrinth.Projects.v3.Project['minecraft_server']
		canHideFromLibrary?: boolean
		hiddenFromLibrary?: boolean
	}>(),
	{
		iconSrc: null,
		isServerInstance: false,
		showInstancePlayTime: false,
		timePlayed: 0,
		playing: false,
		loading: false,
		stopping: false,
		loadingServerPing: false,
		playersOnline: undefined,
		statusOnline: false,
		hostingStatus: undefined,
		ping: undefined,
		minecraftServer: undefined,
		canHideFromLibrary: false,
		hiddenFromLibrary: false,
	},
)

const emit = defineEmits<{
	repair: []
	stop: []
	play: []
	playServer: []
	settings: []
	openFolder: []
	backup: []
	export: []
	configEditor: []
	optimize: []
	exportServer: []
	bisect: []
	createShortcut: []
	toggleHidden: []
	report: [event?: MouseEvent]
}>()

const installingStages = ['installing', 'pack_installing', 'minecraft_installing']

const { formatMessage } = useVIntl()

const isInstalling = computed(() => installingStages.includes(props.instance.install_stage))

const loaderDisplayName = computed(() => formatLoaderLabel(props.instance.loader) as ServerLoader)
const loaderLabel = computed(() =>
	[loaderDisplayName.value, props.instance.game_version].filter(Boolean).join(' '),
)
const sharedInstanceTooltip = computed(() =>
	formatMessage(
		props.instance.shared_instance?.role === 'owner'
			? messages.sharedInstanceOwnerTooltip
			: messages.sharedInstanceTooltip,
	),
)
const playtimeLabel = computed(() => {
	const seconds = Math.floor(props.timePlayed)
	if (seconds <= 0) {
		return undefined
	}

	const hours = Math.floor(seconds / 3600)
	if (hours >= 1) {
		return formatMessage(messages.playtimeHours, { count: hours })
	}

	const minutes = Math.floor(seconds / 60)
	if (minutes >= 1) {
		return formatMessage(messages.playtimeMinutes, { count: minutes })
	}

	return formatMessage(messages.playtimeSeconds, { count: seconds })
})
const serverPlayOptions = computed<ButtonMenuOption[]>(() => [
	{
		id: 'launch_instance',
		label: formatMessage(messages.launchInstance),
		icon: PlayIcon,
		action: () => emit('play'),
	},
])
const moreActions = computed<ButtonMenuOption[]>(() => {
	const actions: ButtonMenuOption[] = [
		{
			id: 'open-folder',
			label: formatMessage(messages.openFolder),
			icon: FolderOpenIcon,
			action: () => emit('openFolder'),
		},
	]

	if (!props.instance.quarantined) {
		actions.push(
			{
				id: 'backup-now',
				label: formatMessage(messages.backupNow),
				icon: HistoryIcon,
				action: () => emit('backup'),
			},
			{
				id: 'export-mrpack',
				label: formatMessage(messages.exportModpack),
				icon: PackageIcon,
				action: () => emit('export'),
			},
			{ type: 'divider' },
			{
				id: 'config-editor',
				label: formatMessage(messages.configEditor),
				icon: FileCodeIcon,
				action: () => emit('configEditor'),
			},
			{
				id: 'optimization-presets',
				label: formatMessage(messages.optimizationPresets),
				icon: SparklesIcon,
				action: () => emit('optimize'),
			},
			{
				id: 'export-server-pack',
				label: formatMessage(messages.exportServerPack),
				icon: ServerIcon,
				action: () => emit('exportServer'),
			},
			{
				id: 'mod-bisect',
				label: formatMessage(messages.modBisect),
				icon: BugIcon,
				action: () => emit('bisect'),
			},
			{ type: 'divider' },
		)
	}

	if (!props.instance.launch_blocked) {
		actions.push({
			id: 'create-shortcut',
			label: formatMessage(messages.createShortcut),
			icon: ExternalIcon,
			action: () => emit('createShortcut'),
		})
	}

	if (props.canHideFromLibrary) {
		actions.push(
			props.hiddenFromLibrary
				? {
						id: 'show-in-library',
						label: formatMessage(libraryInstanceMessages.showInLibrary),
						icon: EyeIcon,
						action: () => emit('toggleHidden'),
					}
				: {
						id: 'hide-from-library',
						label: formatMessage(libraryInstanceMessages.hideFromLibrary),
						icon: EyeOffIcon,
						action: () => emit('toggleHidden'),
					},
		)
	}

	if (props.instance.shared_instance?.role === 'member') {
		actions.push(
			{ type: 'divider' },
			{
				id: 'report-shared-instance',
				label: formatMessage(commonMessages.reportButton),
				icon: ReportIcon,
				tone: 'red',
				action: (event) => emit('report', event),
			},
		)
	}

	return actions
})
</script>
