<template>
	<NewModal ref="modal" :header="modalHeader" width="520px" :on-hide="handleModalHide">
		<div class="flex flex-col gap-4">
			<div v-if="isLoading" class="flex flex-col items-center justify-center gap-3 py-10">
				<SpinnerIcon class="size-7 animate-spin text-brand" aria-hidden="true" />
				<p class="m-0 text-sm font-medium text-secondary">{{ loadingMessage }}</p>
			</div>

			<template v-else-if="step === 'choose'">
				<p class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.subtitle) }}
				</p>

				<div class="flex flex-col gap-2.5">
					<button
						type="button"
						class="group flex w-full cursor-pointer items-start gap-3.5 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-left transition-colors hover:border-brand hover:bg-surface-4 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
						@click="loginMicrosoft"
					>
						<div
							class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-brand-highlight text-brand"
						>
							<LogInIcon class="size-5" aria-hidden="true" />
						</div>
						<div class="flex min-w-0 flex-1 flex-col gap-1.5">
							<div class="flex items-center justify-between gap-2">
								<span class="text-base font-semibold text-contrast">
									{{ formatMessage(messages.microsoftTitle) }}
								</span>
								<ChevronRightIcon
									class="size-4 shrink-0 text-secondary transition-transform group-hover:translate-x-0.5 group-hover:text-brand"
									aria-hidden="true"
								/>
							</div>
							<p class="m-0 text-xs leading-relaxed text-secondary">
								{{ formatMessage(messages.microsoftDescription) }}
							</p>
							<ul class="m-0 mt-1 flex list-none flex-col gap-1 p-0 text-xs text-primary">
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.microsoftFeaturePremiumServers) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.microsoftFeatureRealms) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.microsoftFeatureSkins) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.microsoftFeatureCrossPlatform) }}</span>
								</li>
							</ul>
						</div>
					</button>

					<button
						type="button"
						class="group flex w-full cursor-pointer items-start gap-3.5 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-left transition-colors hover:border-blue hover:bg-surface-4 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
						@click="openElyByStep"
					>
						<div
							class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-highlight-blue text-blue"
						>
							<GlobeIcon class="size-5" aria-hidden="true" />
						</div>
						<div class="flex min-w-0 flex-1 flex-col gap-1.5">
							<div class="flex items-center justify-between gap-2">
								<span class="text-base font-semibold text-contrast">
									{{ formatMessage(messages.elybyTitle) }}
								</span>
								<ChevronRightIcon
									class="size-4 shrink-0 text-secondary transition-transform group-hover:translate-x-0.5 group-hover:text-blue"
									aria-hidden="true"
								/>
							</div>
							<p class="m-0 text-xs leading-relaxed text-secondary">
								{{ formatMessage(messages.elybyDescription) }}
							</p>
							<ul class="m-0 mt-1 flex list-none flex-col gap-1 p-0 text-xs text-primary">
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.elybyFeatureSkins) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.elybyFeatureElybyServers) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.elybyFeatureNoMicrosoft) }}</span>
								</li>
								<li class="flex items-center gap-1.5 text-orange">
									<IssuesIcon class="size-3.5 shrink-0" aria-hidden="true" />
									<span>{{ formatMessage(messages.elybyFeatureSomePremium) }}</span>
								</li>
							</ul>
						</div>
					</button>

					<button
						type="button"
						class="group flex w-full cursor-pointer items-start gap-3.5 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-left transition-colors hover:border-purple hover:bg-surface-4 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
						@click="openOfflineStep"
					>
						<div
							class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-highlight-purple text-purple"
						>
							<UserIcon class="size-5" aria-hidden="true" />
						</div>
						<div class="flex min-w-0 flex-1 flex-col gap-1.5">
							<div class="flex items-center justify-between gap-2">
								<span class="text-base font-semibold text-contrast">
									{{ formatMessage(messages.offlineTitle) }}
								</span>
								<ChevronRightIcon
									class="size-4 shrink-0 text-secondary transition-transform group-hover:translate-x-0.5 group-hover:text-purple"
									aria-hidden="true"
								/>
							</div>
							<p class="m-0 text-xs leading-relaxed text-secondary">
								{{ formatMessage(messages.offlineDescription) }}
							</p>
							<ul class="m-0 mt-1 flex list-none flex-col gap-1 p-0 text-xs text-primary">
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.offlineFeatureSingleplayer) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.offlineFeatureLan) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.offlineFeatureCrackedServers) }}</span>
								</li>
								<li class="flex items-center gap-1.5">
									<CheckIcon class="size-3.5 shrink-0 text-green" aria-hidden="true" />
									<span>{{ formatMessage(messages.offlineFeatureMods) }}</span>
								</li>
								<li class="flex items-center gap-1.5 text-orange">
									<IssuesIcon class="size-3.5 shrink-0" aria-hidden="true" />
									<span>{{ formatMessage(messages.offlineFeatureNoPremium) }}</span>
								</li>
							</ul>
						</div>
					</button>
				</div>
			</template>

			<form
				v-else-if="step === 'offline'"
				class="flex flex-col gap-4"
				@submit.prevent="createOfflineAccount"
			>
				<div class="flex flex-col gap-1.5">
					<label for="offline-username" class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.usernameLabel) }}
					</label>
					<Input
						id="offline-username"
						v-model="offlineUsername"
						type="text"
						maxlength="16"
						:placeholder="formatMessage(messages.usernamePlaceholder)"
						:icon="UserIcon"
						autocomplete="off"
					/>
					<span v-if="usernameError" class="text-xs font-medium text-red">{{ usernameError }}</span>
				</div>

				<div class="flex items-center justify-between gap-2 pt-1">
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

			<form v-else-if="step === 'elyby'" class="flex flex-col gap-4" @submit.prevent="submitElyBy">
				<div class="flex flex-col gap-1.5">
					<label for="elyby-username" class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.elybyUsernameLabel) }}
					</label>
					<Input
						id="elyby-username"
						v-model="elyByUsername"
						type="text"
						:placeholder="formatMessage(messages.elybyUsernamePlaceholder)"
						:icon="GlobeIcon"
						autocomplete="username"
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

				<span v-if="elyByError" class="text-xs font-medium text-red">{{ elyByError }}</span>

				<div class="flex items-center justify-between gap-2 pt-1">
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
	</NewModal>
</template>

<script setup lang="ts">
import {
	CheckIcon,
	ChevronLeftIcon,
	ChevronRightIcon,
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
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import { handleSevereError } from '@/composables/use-error.js'
import { login as login_flow, login_ely_by, login_offline } from '@/helpers/auth'

type LoginStep = 'choose' | 'offline' | 'elyby'

const emit = defineEmits<{
	'login-success': [account: unknown]
	'login-cancelled': []
}>()

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()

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
	back: {
		id: 'accounts.login.back',
		defaultMessage: 'Back',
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
	offlineFormTitle: {
		id: 'accounts.login.offline-form.title',
		defaultMessage: 'Create Offline Profile',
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

const usernameError = computed(() => {
	const value = offlineUsername.value.trim()
	if (!value) return ''
	if (value.length < 3) return formatMessage(messages.usernameTooShort)
	if (value.length > 16) return formatMessage(messages.usernameTooLong)
	if (!/^[A-Za-z0-9_]+$/.test(value)) return formatMessage(messages.usernameInvalid)
	return ''
})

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
}

function openOfflineStep() {
	if (isLoading.value) return
	step.value = 'offline'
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
