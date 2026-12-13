import { AtomIcon } from "@phosphor-icons/react/dist/csr/Atom"
import { BarbellIcon } from "@phosphor-icons/react/dist/csr/Barbell"
import { CardsIcon } from "@phosphor-icons/react/dist/csr/Cards"
import { CloudSunIcon } from "@phosphor-icons/react/dist/csr/CloudSun"
import { ListHeartIcon } from "@phosphor-icons/react/dist/csr/ListHeart"
import { ForkKnifeIcon } from "@phosphor-icons/react/dist/csr/ForkKnife"
import { ImagesIcon } from "@phosphor-icons/react/dist/csr/Images"
import { MoonIcon } from "@phosphor-icons/react/dist/csr/Moon"
import { PathIcon } from "@phosphor-icons/react/dist/csr/Path"
import { SlidersHorizontalIcon } from "@phosphor-icons/react/dist/csr/SlidersHorizontal"
import { HorseIcon } from "@phosphor-icons/react/dist/csr/Horse"
import { HardDrivesIcon } from "@phosphor-icons/react/dist/csr/HardDrives"

export const features = [
  {
    id: "weather",
    label: "Weather",
    title: "Weather",
    icon: CloudSunIcon,
  },
  {
    id: "controls",
    label: "Controls",
    title: "Home controls",
    icon: SlidersHorizontalIcon,
  },
  {
    id: "travel",
    label: "Travel",
    title: "Routes & transit",
    icon: PathIcon,
  },
  {
    id: "workout",
    label: "Workout",
    title: "Workout",
    icon: BarbellIcon,
  },
  {
    id: "recovery",
    label: "Recovery",
    title: "Recovery",
    icon: MoonIcon,
  },
  {
    id: "food",
    label: "Food",
    title: "Food",
    icon: ForkKnifeIcon,
  },
  {
    id: "lists",
    label: "Lists",
    title: "Lists",
    icon: ListHeartIcon,
  },
  {
    id: "binder",
    label: "Binder",
    title: "Binder",
    icon: CardsIcon,
  },
  {
    id: "photos",
    label: "Photos",
    title: "Photos",
    icon: ImagesIcon,
  },
  {
    id: "server",
    label: "Server",
    title: "Server",
    icon: HardDrivesIcon,
  },
  {
    id: "chess",
    label: "Chess",
    title: "Chess puzzles",
    icon: HorseIcon,
  },
  {
    id: "agent",
    label: "Agent",
    title: "Agent",
    icon: AtomIcon,
    unavailable:
      "Agent conversations and voice have not been added to this dashboard. The microphone is not active.",
  },
] as const

export type Feature = (typeof features)[number]
