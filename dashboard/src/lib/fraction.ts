import type {} from "react"

declare module "react" {
  interface CSSProperties {
    "--share"?: `${number}%`
    "--from"?: `${number}%`
  }
}

export function fraction(value: number): `${number}%` {
  return `${value * 100}%`
}
