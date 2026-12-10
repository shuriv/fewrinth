export interface MinecraftAuthError {
	whatHappened: string
	stepsToFix: string[]
}

const networkError: MinecraftAuthError = {
	whatHappened:
		'Fewrinth could not connect to a Microsoft, Xbox, or Minecraft service needed for sign-in. This is usually caused by a local network, DNS, proxy, firewall, hosts file, VPN, or antivirus issue.',
	stepsToFix: [
		'Restart Fewrinth and try signing in again',
		'Check that your internet connection is working',
		'Allow Fewrinth through your firewall, antivirus, proxy, VPN, and hosts file rules',
		'Try a different network or temporarily disable VPN/proxy software if you use one',
		'If routing or DNS is the issue, a service like Cloudflare WARP can sometimes help',
	],
}

export const minecraftAuthErrors: Record<string, MinecraftAuthError> = {
	minecraft_auth_token_expired: {
		whatHappened:
			'Your saved Microsoft sign-in token has expired or was revoked, so Fewrinth cannot refresh your Minecraft session.',
		stepsToFix: [
			'Sign out of the affected Minecraft account in Fewrinth',
			'Sign in to the account again',
			'Once the new sign-in finishes, try launching Minecraft again',
		],
	},
	minecraft_auth_clock_out_of_sync: {
		whatHappened:
			'Xbox services rejected the first sign-in response. This is most often caused by your system clock or time zone being out of sync.',
		stepsToFix: [
			'Open your system date and time settings',
			'Turn on automatic time zone and automatic time, if available',
			'Use the sync option in your system settings to synchronize the clock',
			'Restart Fewrinth',
			'Try signing in again',
		],
	},
	minecraft_auth_rate_limited: {
		whatHappened:
			'Microsoft or Minecraft temporarily blocked the sign-in request because there were too many recent attempts.',
		stepsToFix: [
			'Wait about an hour before trying again',
			'Restart Fewrinth after waiting',
			'Try signing in once more',
			'If the same message appears, wait longer before retrying so the temporary limit can clear',
		],
	},
	minecraft_auth_service_unavailable: {
		whatHappened:
			"Minecraft's authentication service is returning a server error, so Fewrinth cannot finish signing you in right now.",
		stepsToFix: [
			'Wait a few minutes and try signing in again',
			'Check <a href="https://support.xbox.com/xbox-live-status">Xbox Status</a> for current service issues',
			'Try signing in with the <a href="https://www.minecraft.net/en-us/download">official Minecraft Launcher</a> to confirm whether Minecraft sign-in is also affected there',
			'If the service is healthy and this keeps happening, contact support with the debug information below',
		],
	},
	minecraft_auth_no_profile: {
		whatHappened:
			'Minecraft services could not return a Java Edition profile for this account. This most often happens when the game was purchased recently, the Java profile has not finished being created, or the wrong Microsoft account is being used.',
		stepsToFix: [
			'Sign in with the <a href="https://www.minecraft.net/en-us/download">official Minecraft Launcher</a>',
			'Launch Minecraft: Java Edition once from the official launcher',
			'Wait up to an hour if the purchase or profile setup was recent',
			'Make sure you are using the Microsoft account that owns Minecraft. See <a href="https://support.modrinth.com/en/articles/9409136-finding-the-right-xbox-account">Finding the right Xbox account</a> for help',
			'Try signing in to Fewrinth again',
		],
	},
	minecraft_auth_network: networkError,
	minecraft_auth_connection_refused: networkError,
	minecraft_auth_age_verification: {
		whatHappened:
			'Your Minecraft/Xbox Live account requires age verification to comply with UK regulations. You must complete this before signing in.',
		stepsToFix: [
			'Go to the <a href="https://www.minecraft.net/en-us/login">Minecraft Login</a> page and sign in',
			'Follow the instructions to verify your age',
			'Once verified, try signing in again',
			'For additional help, visit <a href="https://support.xbox.com/en-GB/help/family-online-safety/online-safety/UK-age-verification">UK age verification on Xbox</a>',
		],
	},
	minecraft_auth_no_xbox_profile: {
		whatHappened: "This account doesn't have an Xbox profile set up or doesn't own Minecraft.",
		stepsToFix: [
			'Make sure Minecraft is purchased on this account',
			'Visit <a href="https://www.minecraft.net/en-us/login">Minecraft Login</a> and sign in',
			'Complete Xbox profile setup if prompted',
			'Once finished, try signing in again',
		],
	},
	minecraft_auth_region_unavailable: {
		whatHappened: "Xbox Live isn't available in your region, so sign-in is blocked.",
		stepsToFix: [
			'Xbox services must be supported in your country before you can sign in',
			'Check <a href="https://www.xbox.com/en-US/regions">Xbox Availability</a> for supported regions',
		],
	},
	minecraft_auth_adult_verification: {
		whatHappened: 'This account requires adult verification under South Korean regulations.',
		stepsToFix: [
			'Visit <a href="https://www.xbox.com">Xbox</a> and sign in',
			'Complete the identity verification process',
			'Once finished, try signing in again',
		],
	},
	minecraft_auth_underage: {
		whatHappened: 'This account is underage and not linked to a Microsoft family group.',
		stepsToFix: [
			'Review the <a href="https://help.minecraft.net/hc/en-us/articles/4408968616077">Family Setup Guide</a>',
			'Join or create a family group as instructed',
			'Once finished, try signing in again',
		],
	},
	minecraft_auth_banned: {
		whatHappened: 'This account was suspended for violating Xbox Community Standards.',
		stepsToFix: [
			'Visit <a href="https://support.xbox.com">Xbox Support</a> and review the enforcement details',
			'Submit an appeal if one is available',
		],
	},
	minecraft_auth_restricted: {
		whatHappened: "This account is restricted and doesn't have permission to play online.",
		stepsToFix: [
			'Have a guardian sign in to <a href="https://account.microsoft.com/family/">Microsoft Family</a>',
			'Update online play permissions',
			'Once finished, try signing in again',
		],
	},
	minecraft_auth_terms_not_accepted: {
		whatHappened: "This account hasn't accepted Xbox's Terms of Service.",
		stepsToFix: [
			'Visit <a href="https://www.xbox.com">Xbox</a> and sign in',
			'Accept the Terms if prompted',
			'Once finished, try signing in again',
		],
	},
	minecraft_auth_xsts_rejected: {
		whatHappened:
			'Xbox services rejected the request to authorize this account for Minecraft services, but did not return a specific account restriction that Fewrinth recognizes.',
		stepsToFix: [
			'Sign in with the <a href="https://www.minecraft.net/en-us/download">official Minecraft Launcher</a>',
			'Complete any prompts shown by Microsoft, Xbox, or Minecraft',
			'Try signing in to Fewrinth again',
			'If the official launcher also fails, follow the error shown there or contact Xbox Support',
		],
	},
}

const networkErrorRu: MinecraftAuthError = {
	whatHappened:
		'Fewrinth не смог подключиться к серверам Microsoft, Xbox или Minecraft. Обычно это связано с сетью, DNS, прокси, VPN, файлом hosts, брандмауэром или антивирусом.',
	stepsToFix: [
		'Перезапустите Fewrinth и попробуйте войти снова',
		'Проверьте подключение к интернету',
		'Разрешите Fewrinth в брандмауэре, антивирусе, прокси, VPN и проверьте файл hosts',
		'Попробуйте другую сеть или временно отключите/переключите VPN',
	],
}

const minecraftAuthErrorsRu: Record<string, MinecraftAuthError> = {
	minecraft_auth_token_expired: {
		whatHappened:
			'Сохранённый токен входа Microsoft истёк или был отозван, поэтому Fewrinth не может обновить сессию Minecraft.',
		stepsToFix: [
			'Удалите этот аккаунт Minecraft из Fewrinth',
			'Войдите в аккаунт заново',
			'После успешного входа запустите Minecraft ещё раз',
		],
	},
	minecraft_auth_clock_out_of_sync: {
		whatHappened:
			'Службы Xbox отклонили ответ авторизации. Чаще всего причина в неточном системном времени или часовом поясе.',
		stepsToFix: [
			'Откройте системные настройки даты и времени',
			'Включите автоматическую синхронизацию времени и часового пояса',
			'Синхронизируйте часы вручную и перезапустите Fewrinth',
			'Попробуйте войти снова',
		],
	},
	minecraft_auth_rate_limited: {
		whatHappened:
			'Microsoft или Minecraft временно ограничили вход из-за слишком большого количества попыток.',
		stepsToFix: [
			'Подождите около часа перед следующей попыткой',
			'Перезапустите Fewrinth и попробуйте войти снова',
		],
	},
	minecraft_auth_service_unavailable: {
		whatHappened:
			'Сервер авторизации Minecraft сейчас возвращает ошибку, поэтому Fewrinth не может завершить вход.',
		stepsToFix: [
			'Подождите несколько минут и попробуйте войти снова',
			'Проверьте <a href="https://support.xbox.com/xbox-live-status">статус служб Xbox</a>',
			'Проверьте вход в официальном лаунчере Minecraft',
		],
	},
	minecraft_auth_no_profile: {
		whatHappened:
			'Службы Minecraft не вернули профиль Java Edition для этого аккаунта. Возможно, игра куплена на другом аккаунте Microsoft или профиль ещё не создан.',
		stepsToFix: [
			'Войдите в <a href="https://www.minecraft.net/en-us/download">официальный лаунчер Minecraft</a> и запустите Java Edition один раз',
			'Убедитесь, что используете аккаунт Microsoft, на котором куплен Minecraft',
			'Попробуйте снова войти в Fewrinth (или используйте Ely.by / офлайн-аккаунт)',
		],
	},
	minecraft_auth_network: networkErrorRu,
	minecraft_auth_connection_refused: networkErrorRu,
	minecraft_auth_age_verification: {
		whatHappened: 'Для этого аккаунта Minecraft / Xbox Live требуется подтверждение возраста.',
		stepsToFix: [
			'Перейдите на <a href="https://www.minecraft.net/en-us/login">страницу входа Minecraft</a> и войдите',
			'Пройдите подтверждение возраста по инструкции',
			'После завершения попробуйте войти снова',
		],
	},
	minecraft_auth_no_xbox_profile: {
		whatHappened: 'У этого аккаунта не настроен профиль Xbox или не куплен Minecraft.',
		stepsToFix: [
			'Убедитесь, что Minecraft куплен на этом аккаунте',
			'Войдите на <a href="https://www.minecraft.net/en-us/login">minecraft.net</a> и завершите настройку профиля Xbox',
			'Попробуйте войти в Fewrinth снова',
		],
	},
	minecraft_auth_region_unavailable: {
		whatHappened: 'Службы Xbox Live недоступны в вашем регионе, поэтому вход заблокирован.',
		stepsToFix: [
			'Проверьте региональную доступность Xbox Live или используйте аккаунт Ely.by / офлайн-профиль',
		],
	},
	minecraft_auth_adult_verification: {
		whatHappened: 'Для этого аккаунта требуется подтверждение личности в Xbox.',
		stepsToFix: [
			'Перейдите на <a href="https://www.xbox.com">Xbox</a>, войдите и пройдите подтверждение',
			'После завершения попробуйте войти снова',
		],
	},
	minecraft_auth_underage: {
		whatHappened: 'Аккаунт несовершеннолетнего не добавлен в семейную группу Microsoft.',
		stepsToFix: [
			'Добавьте аккаунт в семейную группу Microsoft и разрешите вход в игры',
			'После настройки попробуйте войти снова',
		],
	},
	minecraft_auth_banned: {
		whatHappened: 'Этот аккаунт заблокирован за нарушение правил сообщества Xbox.',
		stepsToFix: [
			'Проверьте подробности на <a href="https://support.xbox.com">сайте поддержки Xbox</a>',
		],
	},
	minecraft_auth_restricted: {
		whatHappened: 'На этом аккаунте ограничена сетевая игра.',
		stepsToFix: [
			'Разрешите сетевую игру в настройках <a href="https://account.microsoft.com/family/">Microsoft Family</a>',
			'После изменения настроек попробуйте войти снова',
		],
	},
	minecraft_auth_terms_not_accepted: {
		whatHappened: 'На этом аккаунте не принято пользовательское соглашение Xbox.',
		stepsToFix: [
			'Войдите на <a href="https://www.xbox.com">xbox.com</a> и примите соглашение',
			'Попробуйте войти в Fewrinth снова',
		],
	},
	minecraft_auth_xsts_rejected: {
		whatHappened: 'Службы Xbox отклонили запрос на авторизацию этого аккаунта для Minecraft.',
		stepsToFix: [
			'Войдите в <a href="https://www.minecraft.net/en-us/download">официальный лаунчер Minecraft</a> и выполните все подсказки',
			'Попробуйте войти в Fewrinth снова',
		],
	},
}

export function getMinecraftAuthError(code: string, locale?: string): MinecraftAuthError | null {
	if (locale?.toLowerCase().startsWith('ru')) {
		return minecraftAuthErrorsRu[code] ?? minecraftAuthErrors[code] ?? null
	}
	return minecraftAuthErrors[code] ?? null
}
