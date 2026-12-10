<script setup lang="ts">
import { defineMessages, useScrollIndicator, useVIntl } from '@modrinth/ui'
import { OverlayScrollbars } from 'overlayscrollbars'
import { computed, onMounted, onScopeDispose, ref } from 'vue'

import { useTheme } from '@/composables/use-theme'
import FriendsList from '@/features/friends/friends-list/index.vue'
import AccountsCard from '@/features/minecraft-accounts/accounts-card.vue'
import type {
	MinecraftAccountsActions,
	MinecraftAccountsState,
} from '@/features/minecraft-accounts/context'
import NewsSidebar from '@/features/news/news-sidebar.vue'
import type { ModrinthCredentials } from '@/helpers/mr_auth'

const MIN_WIDTH = 220
const MAX_WIDTH = 440
const COLLAPSE_THRESHOLD = 140

const props = withDefaults(
	defineProps<{
		credentials: ModrinthCredentials | null | undefined
		hasPlus: boolean
		showAd: boolean
		visible: boolean
		width?: number
		requestSignIn: () => void
	}>(),
	{
		width: 300,
	},
)

const emit = defineEmits<{
	'resize-start': []
	resize: [width: number, willCollapse: boolean]
	'resize-end': [finalWidth: number, collapsed: boolean]
	'reset-width': []
}>()

const { formatMessage } = useVIntl()
const appTheme = useTheme()
const accounts = ref<InstanceType<typeof AccountsCard> | null>(null)
const friends = ref<InstanceType<typeof FriendsList> | null>(null)
const scrollContainer = ref<HTMLElement | null>(null)
const scrollViewport = ref<HTMLElement | null>(null)
const { showTopFade, showBottomFade, checkScrollState } = useScrollIndicator(scrollViewport)
const isResizing = ref(false)
const willCollapse = ref(false)
let lastDraggedWidth = props.width

let removeScrollbarListener: (() => void) | undefined

onMounted(() => {
	if (!scrollContainer.value) return
	const scrollbars = OverlayScrollbars(scrollContainer.value)
	if (!scrollbars) return
	scrollViewport.value = scrollbars.elements().viewport
	removeScrollbarListener = scrollbars.on('updated', checkScrollState)
})

onScopeDispose(() => {
	removeScrollbarListener?.()
	cleanupDragListeners()
})

function computeDragState(clientX: number) {
	const raw = window.innerWidth - clientX
	const maxAllowed = Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, window.innerWidth - 520))
	if (raw < COLLAPSE_THRESHOLD) {
		return { width: 0, collapse: true }
	}
	return {
		width: Math.round(Math.max(MIN_WIDTH, Math.min(maxAllowed, raw))),
		collapse: false,
	}
}

function onPointerMove(event: PointerEvent) {
	if (!isResizing.value) return
	const { width, collapse } = computeDragState(event.clientX)
	willCollapse.value = collapse
	if (!collapse) {
		lastDraggedWidth = width
	}
	emit('resize', width, collapse)
}

function onPointerUp(event: PointerEvent) {
	if (!isResizing.value) return
	const { width, collapse } = computeDragState(event.clientX)
	const finalWidth = collapse ? lastDraggedWidth : width
	isResizing.value = false
	willCollapse.value = false
	cleanupDragListeners()
	emit('resize-end', finalWidth, collapse)
}

function cleanupDragListeners() {
	window.removeEventListener('pointermove', onPointerMove)
	window.removeEventListener('pointerup', onPointerUp)
	window.removeEventListener('pointercancel', onPointerUp)
	document.body.classList.remove('select-none', 'cursor-col-resize')
}

function startResize(event: PointerEvent) {
	if (event.button !== 0) return
	event.preventDefault()
	lastDraggedWidth = Math.max(MIN_WIDTH, props.width || 300)
	isResizing.value = true
	willCollapse.value = false
	document.body.classList.add('select-none', 'cursor-col-resize')
	emit('resize-start')
	window.addEventListener('pointermove', onPointerMove)
	window.addEventListener('pointerup', onPointerUp)
	window.addEventListener('pointercancel', onPointerUp)
}

const minecraftAccounts = computed<MinecraftAccountsActions | null>(() => {
	const card = accounts.value
	if (!card) return null
	return {
		loginDisabled: card.loginDisabled,
		refreshValues: card.refreshValues,
		setEquippedSkin: card.setEquippedSkin,
		setLoginDisabled: card.setLoginDisabled,
		login: card.login,
	}
})

const minecraftAccountsState = computed<MinecraftAccountsState | null>(() => {
	const card = accounts.value
	if (!card) return null
	return {
		accounts: card.accounts,
		selectedAccount: card.selectedAccount,
		selectedAccountLabel: card.selectedAccountLabel,
		avatarUrl: card.avatarUrl,
		getAccountAvatarUrl: card.getAccountAvatarUrl,
		setAccount: card.setAccount,
		logout: card.logout,
		loginDisabled: card.loginDisabled,
		refreshValues: card.refreshValues,
		setEquippedSkin: card.setEquippedSkin,
		setLoginDisabled: card.setLoginDisabled,
		login: card.login,
	}
})

function showAddFriendModal() {
	friends.value?.showAddFriendModal()
}

defineExpose({ minecraftAccounts, minecraftAccountsState, showAddFriendModal })

const scrollbarOptions = Object.freeze({
	overflow: {
		x: 'hidden',
		y: 'scroll',
	},
})

const messages = defineMessages({
	playingAs: {
		id: 'app.sidebar.playing-as',
		defaultMessage: 'Playing as',
	},
	resizeTooltip: {
		id: 'app.sidebar.resize-hint',
		defaultMessage: 'Drag to resize or hide sidebar (double-click to reset)',
	},
})
</script>

<template>
	<div
		class="app-sidebar mt-px relative flex h-[calc(100vh-var(--top-bar-height))] shrink-0 flex-col border-0 border-solid border-[--brand-gradient-border] before:pointer-events-none before:absolute before:inset-y-0 before:-left-8 before:w-8 before:content-['']"
		:class="[
			visible && width > 0
				? 'overflow-visible border-l-[1px]'
				: 'overflow-hidden border-l-0 pointer-events-none opacity-0',
			{
				'before:shadow-[-15px_0_15px_-15px_rgba(0,0,0,0.1)_inset]':
					appTheme.advancedRendering && visible && width > 0,
			},
		]"
		:style="{ width: visible ? `${width}px` : '0px' }"
	>
		<div
			v-if="visible && width > 0"
			v-tooltip.left="formatMessage(messages.resizeTooltip)"
			class="group absolute inset-y-0 -left-1.5 z-30 flex w-3 cursor-col-resize items-center justify-center"
			@pointerdown="startResize"
			@dblclick.stop="emit('reset-width')"
		>
			<div
				class="h-full w-0.5 rounded-full transition-colors duration-150"
				:class="
					isResizing
						? willCollapse
							? 'bg-red'
							: 'bg-brand'
						: 'bg-transparent group-hover:bg-brand/70'
				"
			/>
		</div>
		<div class="relative flex min-h-0 grow shrink flex-col">
			<div
				ref="scrollContainer"
				v-overlay-scrollbars="scrollbarOptions"
				class="app-sidebar-scrollable relative min-h-0 grow shrink"
				data-overlayscrollbars-initialize
			>
				<div id="sidebar-teleport-target" class="sidebar-teleport-content empty:hidden"></div>
				<div class="sidebar-default-content hidden" :class="{ 'sidebar-enabled': visible }">
					<div class="p-4 border-0 border-b-[1px] border-[--brand-gradient-border] border-solid">
						<h3 class="text-base text-primary font-medium m-0">
							{{ formatMessage(messages.playingAs) }}
						</h3>
						<Suspense>
							<AccountsCard ref="accounts" />
						</Suspense>
					</div>
					<div class="p-4 border-0 border-b-[1px] border-[--brand-gradient-border] border-solid">
						<Suspense>
							<FriendsList
								ref="friends"
								:credentials="credentials ?? null"
								:sign-in="requestSignIn"
							/>
						</Suspense>
					</div>
					<NewsSidebar />
				</div>
			</div>
			<div
				class="sidebar-scroll-fade pointer-events-none absolute inset-x-0 top-0 z-10 h-8 rotate-180 transition-opacity duration-200 motion-reduce:transition-none"
				:class="showTopFade ? 'opacity-100' : 'opacity-0'"
				aria-hidden="true"
			/>
			<div
				class="sidebar-scroll-fade pointer-events-none absolute inset-x-0 bottom-0 z-10 h-8 transition-opacity duration-200 motion-reduce:transition-none"
				:class="showBottomFade ? 'opacity-100' : 'opacity-0'"
				aria-hidden="true"
			/>
		</div>
	</div>
</template>

<style scoped>
.app-sidebar {
	background: var(--brand-gradient-bg);
	--color-button-bg: var(--brand-gradient-button);
	--surface-4: var(--brand-gradient-button);
	--color-button-bg-hover: var(--brand-gradient-border);
	--surface-5: var(--brand-gradient-border);
	--color-divider: var(--brand-gradient-border);
	--color-divider-dark: var(--brand-gradient-border);
}

.sidebar-teleport-content:empty + .sidebar-default-content.sidebar-enabled {
	display: contents;
}

.sidebar-scroll-fade {
	background: var(--brand-gradient-fade-out-color);
}
</style>
