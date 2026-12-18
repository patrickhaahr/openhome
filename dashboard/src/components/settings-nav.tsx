import { Link } from "@tanstack/react-router"
import { PlugIcon } from "@phosphor-icons/react/dist/csr/Plug"
import { PlugsConnectedIcon } from "@phosphor-icons/react/dist/csr/PlugsConnected"
import { ViewTabs, viewTab } from "@/components/view-tabs"

export function SettingsNav() {
  return (
    <div className="flex flex-wrap items-center justify-between gap-4">
      <span className="text-name font-medium tracking-title">Settings</span>
      <ViewTabs as="nav" aria-label="Settings">
        <Link to="/connection" {...viewTab()}>
          <PlugIcon size={20} aria-hidden="true" />
          Connection
        </Link>
        <Link to="/settings/integrations" {...viewTab()}>
          <PlugsConnectedIcon size={20} aria-hidden="true" />
          Integrations
        </Link>
      </ViewTabs>
    </div>
  )
}
