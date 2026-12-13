export type ConnectionState =
  | "connected"
  | "missing-configuration"
  | "invalid-configuration"
  | "rejected-credential"
  | "unreachable"
  | "unavailable"

export type ConnectionHealth = {
  state: ConnectionState
  checkedAt: string
}

export type ConnectionFailure = Exclude<ConnectionState, "connected">

export type ResourceFailure =
  | ConnectionFailure
  | "invalid"
  | "not-found"
  | "conflict"

export type SaveResult<Failure extends string> =
  | { readonly state: "saved" }
  | { readonly state: "failed"; readonly reason: Failure }
