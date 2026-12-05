# Server Operations

Part of the OpenHome domain language; see [CONTEXT.md](../../CONTEXT.md).

**Container**:
One Docker workload reported by the Axum API with name, image, run state, and health status.
_Avoid_: Service, pod, stack

**AdGuard Protection**:
The network-level ad blocking managed through the Axum API.
_Avoid_: DNS filter, firewall setting

**Protection Pause**:
A time-boxed suspension of AdGuard Protection that resumes automatically when it ends.
_Avoid_: Disable, timeout

**Feed**:
A subscribed RSS source whose items appear in the Compact Timeline.
_Avoid_: Channel, subscription URL list

**Compact Timeline**:
The compact view of Feed items served by the Axum API that the Mobile Client paginates through newest-first.
_Avoid_: Article reader, full-content feed
