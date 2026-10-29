import 'floating-vue/dist/style.css'

import { VueQueryPlugin } from '@tanstack/vue-query'
import FloatingVue from 'floating-vue'
import { createPinia } from 'pinia'
import { createApp } from 'vue'

import App from '@/App.vue'
import i18nPlugin from '@/plugins/i18n'
import router from '@/routes'

const pinia = createPinia()

const app = createApp(App)

app.use(VueQueryPlugin)
app.use(router)
app.use(pinia)
app.use(FloatingVue, {
	themes: {
		'ribbit-popout': {
			$extend: 'dropdown',
			placement: 'bottom-end',
			instantMove: true,
			distance: 8,
		},
	},
})
app.use(i18nPlugin)

// eslint-disable-next-line turbo/no-undeclared-env-vars
if (import.meta.env.DEV) {
	// Keep the render tracker out of production bundles. It is only useful while
	// developing, and pulling it in dynamically lets Vite drop it from release builds.
	import('@taijased/vue-render-tracker')
		.then(({ VueScanPlugin }) => {
			app.use(
				new VueScanPlugin({
					enabled: false, // Enable or disable the tracker
					showOverlay: true, // Show overlay to visualize renders
					log: false, // Log render events to the console
					playSound: false, // Play sound on each render
				}),
			)
		})
		.finally(() => app.mount('#app'))
} else {
	app.mount('#app')
}
