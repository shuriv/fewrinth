// Fewrinth does not collect telemetry. These helpers are intentionally no-ops so
// that the inherited UI code can keep calling them without sending any data.
export const initAnalytics = () => {}

export const debugAnalytics = () => {}

export const optOutAnalytics = () => {}

export const optInAnalytics = () => {}

export const trackEvent = () => {}
