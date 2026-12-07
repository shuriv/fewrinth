<template>
	<NewModal
		ref="modal"
		:header="modalHeader"
		:width="modalWidth"
		max-width="min(860px, 94vw)"
		:on-hide="handleModalHide"
	>
		<div class="flex flex-col gap-5">
			<div v-if="isLoading" class="flex flex-col items-center justify-center gap-3.5 py-14">
				<div
					class="flex size-14 items-center justify-center rounded-2xl bg-brand-highlight text-brand"
				>
					<SpinnerIcon class="size-7 motion-safe:animate-spin" aria-hidden="true" />
				</div>
				<div class="flex flex-col items-center gap-1 text-center">
					<p class="m-0 text-base font-semibold text-contrast">{{ loadingMessage }}</p>
					<p class="m-0 text-xs text-secondary">
						{{ formatMessage(messages.loadingHint) }}
					</p>
				</div>
			</div>

			<template v-else-if="step === 'choose'">
				<div class="flex flex-col gap-1">
					<p class="m-0 text-sm leading-relaxed text-secondary [text-wrap:pretty]">
						{{ formatMessage(messages.subtitle) }}
					</p>
				</div>

				<div class="login-method-grid grid grid-cols-1 gap-3.5 md:grid-cols-3">
					<button
						type="button"
						class="login-choice-card login-choice-microsoft group"
						@click="loginMicrosoft"
					>
						<div class="flex items-start justify-between gap-2">
							<div
								class="flex size-11 shrink-0 items-center justify-center rounded-xl bg-brand-highlight text-brand"
							>
								<LogInIcon class="size-5" aria-hidden="true" />
							</div>
							<span
								class="rounded-full bg-brand-highlight px-2.5 py-0.5 text-[11px] font-semibold text-brand"
							>
								{{ formatMessage(messages.microsoftBadge) }}
							</span>
						</div>

						<div class="flex flex-col gap-1">
							<span class="text-base font-semibold text-contrast [text-wrap:balance]">
								{{ formatMessage(messages.microsoftTitle) }}
							</span>
							<p class="m-0 text-xs leading-relaxed text-secondary [text-wrap:pretty]">
								{{ formatMessage(messages.microsoftDescription) }}
							</p>
						</div>

						<ul class="m-0 flex list-none flex-col gap-1.5 p-0 text-xs text-primary">
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.microsoftFeaturePremiumServers) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.microsoftFeatureRealms) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.microsoftFeatureSkins) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.microsoftFeatureCrossPlatform) }}</span>
							</li>
						</ul>

						<div
							class="mt-auto flex items-center justify-between gap-2 border-0 border-t border-solid border-surface-5 pt-3 text-xs font-semibold text-brand"
						>
							<span>{{ formatMessage(messages.microsoftCta) }}</span>
							<ChevronRightIcon
								class="size-4 shrink-0 transition-transform duration-150 group-hover:translate-x-0.5"
								aria-hidden="true"
							/>
						</div>
					</button>

					<button
						type="button"
						class="login-choice-card login-choice-elyby group"
						@click="openElyByStep"
					>
						<div class="flex items-start justify-between gap-2">
							<div
								class="flex size-11 shrink-0 items-center justify-center rounded-xl bg-highlight-blue text-blue"
							>
								<GlobeIcon class="size-5" aria-hidden="true" />
							</div>
							<span
								class="rounded-full bg-highlight-blue px-2.5 py-0.5 text-[11px] font-semibold text-blue"
							>
								{{ formatMessage(messages.elybyBadge) }}
							</span>
						</div>

						<div class="flex flex-col gap-1">
							<span class="text-base font-semibold text-contrast [text-wrap:balance]">
								{{ formatMessage(messages.elybyTitle) }}
							</span>
							<p class="m-0 text-xs leading-relaxed text-secondary [text-wrap:pretty]">
								{{ formatMessage(messages.elybyDescription) }}
							</p>
						</div>

						<ul class="m-0 flex list-none flex-col gap-1.5 p-0 text-xs text-primary">
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.elybyFeatureSkins) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.elybyFeatureElybyServers) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.elybyFeatureNoMicrosoft) }}</span>
							</li>
							<li class="flex items-start gap-2 text-orange">
								<IssuesIcon class="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
								<span>{{ formatMessage(messages.elybyFeatureSomePremium) }}</span>
							</li>
						</ul>

						<div
							class="mt-auto flex items-center justify-between gap-2 border-0 border-t border-solid border-surface-5 pt-3 text-xs font-semibold text-blue"
						>
							<span>{{ formatMessage(messages.elybyCta) }}</span>
							<ChevronRightIcon
								class="size-4 shrink-0 transition-transform duration-150 group-hover:translate-x-0.5"
								aria-hidden="true"
							/>
						</div>
					</button>

					<button
						type="button"
						class="login-choice-card login-choice-offline group"
						@click="openOfflineStep"
					>
						<div class="flex items-start justify-between gap-2">
							<div
								class="flex size-11 shrink-0 items-center justify-center rounded-xl bg-highlight-purple text-purple"
							>
								<UserIcon class="size-5" aria-hidden="true" />
							</div>
							<span
								class="rounded-full bg-highlight-purple px-2.5 py-0.5 text-[11px] font-semibold text-purple"
							>
								{{ formatMessage(messages.offlineBadge) }}
							</span>
						</div>

						<div class="flex flex-col gap-1">
							<span class="text-base font-semibold text-contrast [text-wrap:balance]">
								{{ formatMessage(messages.offlineTitle) }}
							</span>
							<p class="m-0 text-xs leading-relaxed text-secondary [text-wrap:pretty]">
								{{ formatMessage(messages.offlineDescription) }}
							</p>
						</div>

						<ul class="m-0 flex list-none flex-col gap-1.5 p-0 text-xs text-primary">
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.offlineFeatureSingleplayer) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.offlineFeatureLan) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.offlineFeatureCrackedServers) }}</span>
							</li>
							<li class="flex items-start gap-2">
								<CheckIcon class="mt-0.5 size-3.5 shrink-0 text-green" aria-hidden="true" />
								<span>{{ formatMessage(messages.offlineFeatureMods) }}</span>
							</li>
							<li class="flex items-start gap-2 text-orange">
								<IssuesIcon class="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
								<span>{{ formatMessage(messages.offlineFeatureNoPremium) }}</span>
							</li>
						</ul>

						<div
							class="mt-auto flex items-center justify-between gap-2 border-0 border-t border-solid border-surface-5 pt-3 text-xs font-semibold text-purple"
						>
							<span>{{ formatMessage(messages.offlineCta) }}</span>
							<ChevronRightIcon
								class="size-4 shrink-0 transition-transform duration-150 group-hover:translate-x-0.5"
								aria-hidden="true"
							/>
						</div>
					</button>
				</div>
			</template>

			<div v-else-if="step === 'offline'" class="grid grid-cols-1 gap-5 md:grid-cols-[230px_1fr]">
				<div
					class="flex flex-col items-center justify-center gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-5 text-center"
				>
					<div
						class="flex size-16 items-center justify-center overflow-hidden rounded-2xl bg-surface-4 outline outline-1 outline-black/10 dark:outline-white/10"
					>
						<img :src="defaultAvatar" alt="" class="size-full object-cover" aria-hidden="true" />
					</div>
					<div class="flex min-w-0 max-w-full flex-col items-center gap-1">
						<span class="max-w-full truncate text-base font-semibold text-contrast">
							{{ offlineUsername.trim() || formatMessage(messages.previewPlaceholderName) }}
						</span>
						<span
							class="rounded-full bg-highlight-purple px-2.5 py-0.5 text-[11px] font-semibold text-purple"
						>
							{{ formatMessage(messages.offlineBadge) }}
						</span>
					</div>
					<ul class="m-0 mt-1 flex w-full list-none flex-col gap-1.5 p-0 text-left text-xs">
						<li
							class="flex items-center gap-1.5"
							:class="usernameLengthOk ? 'text-green' : 'text-secondary'"
						>
							<CheckIcon class="size-3.5 shrink-0" aria-hidden="true" />
							<span>{{ formatMessage(messages.ruleLength) }}</span>
						</li>
						<li
							class="flex items-center gap-1.5"
							:class="usernameCharsOk ? 'text-green' : 'text-secondary'"
						>
							<CheckIcon class="size-3.5 shrink-0" aria-hidden="true" />
							<span>{{ formatMessage(messages.ruleCharacters) }}</span>
						</li>
					</ul>
				</div>

				<form
					class="flex flex-col justify-between gap-4"
					novalidate
					@submit.prevent="createOfflineAccount"
				>
					<div class="flex flex-col gap-2">
						<div class="flex items-baseline justify-between gap-2">
							<label for="offline-username" class="text-sm font-semibold text-contrast">
								{{ formatMessage(messages.usernameLabel) }}
							</label>
							<span class="text-xs text-secondary tabular-nums">
								{{ offlineUsername.trim().length }}/16
							</span>
						</div>
						<span id="offline-username-hint" class="text-xs text-secondary">
							{{ formatMessage(messages.offlineUsernameHint) }}
						</span>
						<Input
							id="offline-username"
							v-model="offlineUsername"
							type="text"
							maxlength="16"
							autofocus
							:placeholder="formatMessage(messages.usernamePlaceholder)"
							:icon="UserIcon"
							autocomplete="off"
							:aria-invalid="showOfflineError ? 'true' : 'false'"
							:aria-describedby="
								showOfflineError
									? 'offline-username-hint offline-username-error'
									: 'offline-username-hint'
							"
							@blur="offlineTouched = true"
						/>
						<p
							v-if="showOfflineError"
							id="offline-username-error"
							class="m-0 flex items-center gap-1.5 text-xs font-medium text-red"
						>
							<IssuesIcon class="size-3.5 shrink-0" aria-hidden="true" />
							<span>{{ usernameError }}</span>
						</p>
						<p class="m-0 mt-1 text-xs leading-relaxed text-secondary [text-wrap:pretty]">
							{{ formatMessage(messages.offlineSkinNote) }}
						</p>
					</div>

					<div class="flex items-center justify-between gap-2 pt-2">
						<Button type="quiet" native-type="button" @click="goBack">
							<ChevronLeftIcon aria-hidden="true" />
							{{ formatMessage(messages.back) }}
						</Button>
						<Button type="colored" color="brand" native-type="submit" :disabled="!isUsernameValid">
							<UserIcon aria-hidden="true" />
							{{ formatMessage(messages.createOffline) }}
						</Button>
					</div>
				</form>
			</div>

			<div v-else-if="step === 'elyby'" class="grid grid-cols-1 gap-5 md:grid-cols-[230px_1fr]">
				<div
					class="flex flex-col justify-between gap-4 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-5"
				>
					<div class="flex flex-col gap-2.5">
						<div
							class="flex size-11 items-center justify-center rounded-xl bg-highlight-blue text-blue"
						>
							<GlobeIcon class="size-5" aria-hidden="true" />
						</div>
						<span class="text-base font-semibold text-contrast">
							{{ formatMessage(messages.elybyTitle) }}
						</span>
						<p class="m-0 text-xs leading-relaxed text-secondary [text-wrap:pretty]">
							{{ formatMessage(messages.elybyPanelNote) }}
						</p>
					</div>

					<Button
						type="quiet"
						native-type="button"
						class="w-full !justify-between"
						@click="openExternalUrl('https://ely.by/skins')"
					>
						<span>{{ formatMessage(messages.elybyOpenSite) }}</span>
						<ExternalIcon class="size-4 shrink-0" aria-hidden="true" />
					</Button>
				</div>

				<form class="flex flex-col justify-between gap-4" @submit.prevent="submitElyBy">
					<div class="flex flex-col gap-3.5">
						<div class="flex flex-col gap-1.5">
							<label for="elyby-username" class="text-sm font-semibold text-contrast">
								{{ formatMessage(messages.elybyUsernameLabel) }}
							</label>
							<Input
								id="elyby-username"
								v-model="elyByUsername"
								type="text"
								autofocus
								:placeholder="formatMessage(messages.elybyUsernamePlaceholder)"
								:icon="GlobeIcon"
								autocomplete="username"
								:aria-invalid="elyByError ? 'true' : 'false'"
								:aria-describedby="elyByError ? 'elyby-form-error' : undefined"
							/>
						</div>

						<div class="flex flex-col gap-1.5">
							<label for="elyby-password" class="text-sm font-semibold text-contrast">
								{{ formatMessage(messages.elybyPasswordLabel) }}
							</label>
							<Input
								id="elyby-password"
								v-model="elyByPassword"
								type="password"
								:placeholder="formatMessage(messages.elybyPasswordPlaceholder)"
								autocomplete="current-password"
								:aria-invalid="elyByError ? 'true' : 'false'"
								:aria-describedby="elyByError ? 'elyby-form-error' : undefined"
							/>
						</div>

						<div v-if="showElyByToken" class="flex flex-col gap-1.5">
							<label for="elyby-token" class="text-sm font-semibold text-contrast">
								{{ formatMessage(messages.elybyTokenLabel) }}
							</label>
							<Input
								id="elyby-token"
								v-model="elyByToken"
								type="text"
								inputmode="numeric"
								maxlength="10"
								:placeholder="formatMessage(messages.elybyTokenPlaceholder)"
							/>
						</div>

						<p
							v-if="elyByError"
							id="elyby-form-error"
							class="m-0 flex items-center gap-1.5 text-xs font-medium text-red"
						>
							<IssuesIcon class="size-3.5 shrink-0" aria-hidden="true" />
							<span>{{ elyByError }}</span>
						</p>
					</div>

					<div class="flex items-center justify-between gap-2 pt-2">
						<Button type="quiet" native-type="button" @click="goBack">
							<ChevronLeftIcon aria-hidden="true" />
							{{ formatMessage(messages.back) }}
						</Button>
						<Button type="colored" color="brand" native-type="submit" :disabled="!elyByCanSubmit">
							<LogInIcon aria-hidden="true" />
							{{ formatMessage(messages.signIn) }}
						</Button>
					</div>
				</form>
			</div>
		</div>
	</NewModal>
</template>

<script setup lang="ts">
import {
	CheckIcon,
	ChevronLeftIcon,
	ChevronRightIcon,
	ExternalIcon,
	GlobeIcon,
	IssuesIcon,
	LogInIcon,
	SpinnerIcon,
	UserIcon,
} from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	injectPageContext,
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import defaultAvatar from '@/assets/default-avatar.svg?url'
import { handleSevereError } from '@/composables/use-error.js'
import { login as login_flow, login_ely_by, login_offline } from '@/helpers/auth'

type LoginStep = 'choose' | 'offline' | 'elyby'

const emit = defineEmits<{
	'login-success': [account: unknown]
	'login-cancelled': []
}>()

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const { openExternalUrl } = injectPageContext()

const messages = defineMessages({
	header: {
		id: 'accounts.login.header',
		defaultMessage: 'Sign in',
	},
	title: {
		id: 'accounts.login.title',
		defaultMessage: 'Choose your login method',
	},
	subtitle: {
		id: 'accounts.login.subtitle',
		defaultMessage: "Select how you'd like to authenticate with Minecraft",
	},
	loadingHint: {
		id: 'accounts.login.loading-hint',
		defaultMessage: 'Please complete authentication if a browser window opened.',
	},
	back: {
		id: 'accounts.login.back',
		defaultMessage: 'Back',
	},
	microsoftBadge: {
		id: 'accounts.login.microsoft.badge',
		defaultMessage: 'Official',
	},
	microsoftCta: {
		id: 'accounts.login.microsoft.cta',
		defaultMessage: 'Continue with Microsoft',
	},
	microsoftTitle: {
		id: 'accounts.login.microsoft.title',
		defaultMessage: 'Microsoft Account',
	},
	microsoftDescription: {
		id: 'accounts.login.microsoft.description',
		defaultMessage: 'Sign in with your Microsoft account to access premium features',
	},
	microsoftFeaturePremiumServers: {
		id: 'accounts.login.microsoft.feature.premium-servers',
		defaultMessage: 'Premium servers (official authentication)',
	},
	microsoftFeatureRealms: {
		id: 'accounts.login.microsoft.feature.realms',
		defaultMessage: 'Minecraft Realms',
	},
	microsoftFeatureSkins: {
		id: 'accounts.login.microsoft.feature.skins',
		defaultMessage: 'Official skins and capes',
	},
	microsoftFeatureCrossPlatform: {
		id: 'accounts.login.microsoft.feature.cross-platform',
		defaultMessage: 'Cross-platform play',
	},
	offlineBadge: {
		id: 'accounts.login.offline.badge',
		defaultMessage: 'Local',
	},
	offlineCta: {
		id: 'accounts.login.offline.cta',
		defaultMessage: 'Set up offline profile',
	},
	offlineTitle: {
		id: 'accounts.login.offline.title',
		defaultMessage: 'Offline Mode',
	},
	offlineDescription: {
		id: 'accounts.login.offline.description',
		defaultMessage: 'Play without a Microsoft account using offline authentication',
	},
	offlineFeatureSingleplayer: {
		id: 'accounts.login.offline.feature.singleplayer',
		defaultMessage: 'Single-player worlds',
	},
	offlineFeatureLan: {
		id: 'accounts.login.offline.feature.lan',
		defaultMessage: 'LAN multiplayer',
	},
	offlineFeatureCrackedServers: {
		id: 'accounts.login.offline.feature.cracked-servers',
		defaultMessage: 'Offline/cracked servers',
	},
	offlineFeatureMods: {
		id: 'accounts.login.offline.feature.mods',
		defaultMessage: 'Mod support',
	},
	offlineFeatureNoPremium: {
		id: 'accounts.login.offline.feature.no-premium',
		defaultMessage: 'Cannot access premium servers',
	},
	elybyBadge: {
		id: 'accounts.login.elyby.badge',
		defaultMessage: 'Skins & Auth',
	},
	elybyCta: {
		id: 'accounts.login.elyby.cta',
		defaultMessage: 'Continue with Ely.by',
	},
	elybyTitle: {
		id: 'accounts.login.elyby.title',
		defaultMessage: 'Ely.by Account',
	},
	elybyDescription: {
		id: 'accounts.login.elyby.description',
		defaultMessage: 'Sign in with an Ely.by account for skins, capes, and authentication',
	},
	elybyFeatureSkins: {
		id: 'accounts.login.elyby.feature.skins',
		defaultMessage: 'Ely.by skins and capes, in-game and in the launcher',
	},
	elybyFeatureElybyServers: {
		id: 'accounts.login.elyby.feature.elyby-servers',
		defaultMessage: 'Works on ely.by-enabled servers',
	},
	elybyFeatureNoMicrosoft: {
		id: 'accounts.login.elyby.feature.no-microsoft',
		defaultMessage: 'Play Minecraft without a Microsoft account',
	},
	elybyFeatureSomePremium: {
		id: 'accounts.login.elyby.feature.some-premium',
		defaultMessage: 'Some premium servers are unavailable',
	},
	elybyPanelNote: {
		id: 'accounts.login.elyby.panel-note',
		defaultMessage:
			'Fewrinth automatically configures authlib-injector on launch so your Ely.by skin and cape work in-game.',
	},
	elybyOpenSite: {
		id: 'accounts.login.elyby.open-site',
		defaultMessage: 'Open Ely.by',
	},
	offlineFormTitle: {
		id: 'accounts.login.offline-form.title',
		defaultMessage: 'Create Offline Profile',
	},
	previewPlaceholderName: {
		id: 'accounts.login.offline.preview-placeholder',
		defaultMessage: 'Player',
	},
	ruleLength: {
		id: 'accounts.login.offline.rule-length',
		defaultMessage: '3 to 16 characters',
	},
	ruleCharacters: {
		id: 'accounts.login.offline.rule-characters',
		defaultMessage: 'Letters, numbers, underscores',
	},
	offlineUsernameHint: {
		id: 'accounts.login.offline.username-hint',
		defaultMessage: 'Format: 3–16 Latin letters, digits, or underscores.',
	},
	offlineSkinNote: {
		id: 'accounts.login.offline.skin-note',
		defaultMessage: 'You can customize a local skin for this profile later in the Skins page.',
	},
	usernameLabel: {
		id: 'accounts.login.username-label',
		defaultMessage: 'Username',
	},
	usernamePlaceholder: {
		id: 'accounts.login.username-placeholder',
		defaultMessage: 'Enter your username',
	},
	createOffline: {
		id: 'accounts.login.create-offline',
		defaultMessage: 'Create Offline Account',
	},
	usernameTooShort: {
		id: 'accounts.login.username.too-short',
		defaultMessage: 'Username must be at least 3 characters long',
	},
	usernameTooLong: {
		id: 'accounts.login.username.too-long',
		defaultMessage: 'Username must be 16 characters or less',
	},
	usernameInvalid: {
		id: 'accounts.login.username.invalid',
		defaultMessage: 'Username can only contain letters, numbers, and underscores',
	},
	elybyFormTitle: {
		id: 'accounts.login.elyby-form.title',
		defaultMessage: 'Sign in with Ely.by',
	},
	elybyUsernameLabel: {
		id: 'accounts.login.elyby.username-label',
		defaultMessage: 'Username or email',
	},
	elybyUsernamePlaceholder: {
		id: 'accounts.login.elyby.username-placeholder',
		defaultMessage: 'Ely.by username or email',
	},
	elybyPasswordLabel: {
		id: 'accounts.login.elyby.password-label',
		defaultMessage: 'Password',
	},
	elybyPasswordPlaceholder: {
		id: 'accounts.login.elyby.password-placeholder',
		defaultMessage: 'Password',
	},
	elybyTokenLabel: {
		id: 'accounts.login.elyby.token-label',
		defaultMessage: 'Two-factor code',
	},
	elybyTokenPlaceholder: {
		id: 'accounts.login.elyby.token-placeholder',
		defaultMessage: 'Code from your authenticator app',
	},
	signIn: {
		id: 'accounts.login.sign-in',
		defaultMessage: 'Sign in',
	},
	elybyTokenError: {
		id: 'accounts.login.elyby.token-error',
		defaultMessage: 'Enter the code from your authenticator app.',
	},
	elybyError: {
		id: 'accounts.login.elyby.error',
		defaultMessage: 'Could not sign in with Ely.by. Check your username and password.',
	},
	openingMicrosoft: {
		id: 'accounts.login.opening-microsoft',
		defaultMessage: 'Opening Microsoft login...',
	},
	creatingOffline: {
		id: 'accounts.login.creating-offline',
		defaultMessage: 'Creating offline account...',
	},
	signingInElyby: {
		id: 'accounts.login.signing-in-elyby',
		defaultMessage: 'Signing in to Ely.by...',
	},
})

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const step = ref<LoginStep>('choose')
const isLoading = ref(false)
const loadingMessage = ref('')
let completedLogin = false

const offlineUsername = ref('')
const offlineTouched = ref(false)
const offlineSubmitted = ref(false)
const elyByUsername = ref('')
const elyByPassword = ref('')
const elyByToken = ref('')
const showElyByToken = ref(false)
const elyByError = ref('')

const modalHeader = computed(() => {
	if (step.value === 'offline') return formatMessage(messages.offlineFormTitle)
	if (step.value === 'elyby') return formatMessage(messages.elybyFormTitle)
	return formatMessage(messages.title)
})

const modalWidth = computed(() => (step.value === 'choose' ? '820px' : '680px'))

const usernameLengthOk = computed(() => {
	const len = offlineUsername.value.trim().length
	return len >= 3 && len <= 16
})

const usernameCharsOk = computed(() => {
	const value = offlineUsername.value.trim()
	return value.length > 0 && /^[A-Za-z0-9_]+$/.test(value)
})

const usernameError = computed(() => {
	const value = offlineUsername.value.trim()
	if (!value) return offlineSubmitted.value ? formatMessage(messages.usernameTooShort) : ''
	if (value.length < 3) return formatMessage(messages.usernameTooShort)
	if (value.length > 16) return formatMessage(messages.usernameTooLong)
	if (!/^[A-Za-z0-9_]+$/.test(value)) return formatMessage(messages.usernameInvalid)
	return ''
})

const showOfflineError = computed(
	() => (offlineTouched.value || offlineSubmitted.value) && usernameError.value.length > 0,
)

const isUsernameValid = computed(() => {
	const value = offlineUsername.value.trim()
	return (
		value.length >= 3 && value.length <= 16 && /^[A-Za-z0-9_]+$/.test(value) && !isLoading.value
	)
})

const elyByCanSubmit = computed(
	() => elyByUsername.value.trim().length > 0 && elyByPassword.value.length > 0 && !isLoading.value,
)

function resetState() {
	step.value = 'choose'
	isLoading.value = false
	loadingMessage.value = ''
	completedLogin = false
	offlineUsername.value = ''
	offlineTouched.value = false
	offlineSubmitted.value = false
	elyByUsername.value = ''
	elyByPassword.value = ''
	elyByToken.value = ''
	showElyByToken.value = false
	elyByError.value = ''
}

function show() {
	resetState()
	modal.value?.show()
}

function hide(cancelled = true) {
	completedLogin = !cancelled
	modal.value?.hide()
}

function handleModalHide() {
	if (!completedLogin) {
		emit('login-cancelled')
	}
	completedLogin = false
}

function goBack() {
	step.value = 'choose'
	elyByError.value = ''
	offlineTouched.value = false
	offlineSubmitted.value = false
}

function openOfflineStep() {
	if (isLoading.value) return
	step.value = 'offline'
	offlineTouched.value = false
	offlineSubmitted.value = false
}

function openElyByStep() {
	if (isLoading.value) return
	step.value = 'elyby'
	elyByError.value = ''
}

async function loginMicrosoft() {
	if (isLoading.value) return
	isLoading.value = true
	loadingMessage.value = formatMessage(messages.openingMicrosoft)

	try {
		const loggedIn = await login_flow().catch((err) => {
			handleSevereError(err)
			return null
		})

		if (loggedIn) {
			emit('login-success', loggedIn)
			hide(false)
		}
	} finally {
		isLoading.value = false
	}
}

async function createOfflineAccount() {
	offlineSubmitted.value = true
	if (!isUsernameValid.value) return

	isLoading.value = true
	loadingMessage.value = formatMessage(messages.creatingOffline)

	try {
		const account = await login_offline(offlineUsername.value.trim())
		if (account) {
			emit('login-success', account)
			hide(false)
		}
	} catch (error) {
		handleError(error as Error)
	} finally {
		isLoading.value = false
	}
}

async function submitElyBy() {
	if (!elyByCanSubmit.value) return

	elyByError.value = ''
	isLoading.value = true
	loadingMessage.value = formatMessage(messages.signingInElyby)

	const passwordWithToken =
		showElyByToken.value && elyByToken.value.trim().length > 0
			? `${elyByPassword.value}:${elyByToken.value.trim()}`
			: elyByPassword.value

	try {
		const account = await login_ely_by(elyByUsername.value.trim(), passwordWithToken)
		if (account) {
			emit('login-success', account)
			hide(false)
		}
	} catch (error) {
		const rawMessage = error instanceof Error ? error.message : String(error)
		if (
			rawMessage.toLowerCase().includes('two-factor') ||
			rawMessage.toLowerCase().includes('totp') ||
			rawMessage.toLowerCase().includes('2fa') ||
			rawMessage.toLowerCase().includes('protected')
		) {
			showElyByToken.value = true
			elyByError.value = formatMessage(messages.elybyTokenError)
		} else {
			elyByError.value = rawMessage || formatMessage(messages.elybyError)
		}
	} finally {
		isLoading.value = false
	}
}

defineExpose({ show, hide })
</script>

<style scoped>
.login-choice-card {
	display: grid;
	grid-template-rows: auto auto 1fr auto;
	gap: 0.875rem;
	width: 100%;
	padding: 1.25rem;
	text-align: left;
	cursor: pointer;
	border-radius: 1rem;
	border: 1px solid var(--surface-5);
	background: var(--surface-3);
	box-shadow:
		0 1px 2px rgba(0, 0, 0, 0.08),
		0 4px 12px rgba(0, 0, 0, 0.06);
	transition:
		background-color 150ms cubic-bezier(0.2, 0, 0, 1),
		border-color 150ms cubic-bezier(0.2, 0, 0, 1),
		box-shadow 150ms cubic-bezier(0.2, 0, 0, 1),
		transform 150ms cubic-bezier(0.2, 0, 0, 1);
}

@supports (grid-template-rows: subgrid) {
	@media (min-width: 768px) {
		.login-method-grid {
			grid-template-rows: auto auto 1fr auto;
		}
		.login-choice-card {
			grid-row: span 4;
			grid-template-rows: subgrid;
		}
	}
}

.login-choice-card:hover {
	background: var(--surface-4);
	transform: translateY(-2px);
	box-shadow:
		0 4px 10px rgba(0, 0, 0, 0.12),
		0 10px 24px rgba(0, 0, 0, 0.1);
}

.login-choice-card:active {
	transform: scale(0.98);
}

.login-choice-card:focus-visible {
	outline: 2px solid var(--color-brand);
	outline-offset: 2px;
}

.login-choice-microsoft:hover {
	border-color: var(--color-brand);
}

.login-choice-elyby:hover {
	border-color: var(--color-blue);
}

.login-choice-offline:hover {
	border-color: var(--color-purple);
}

@media (prefers-reduced-motion: reduce) {
	.login-choice-card {
		transition:
			background-color 150ms ease,
			border-color 150ms ease;
	}
	.login-choice-card:hover,
	.login-choice-card:active {
		transform: none;
	}
}
</style>
