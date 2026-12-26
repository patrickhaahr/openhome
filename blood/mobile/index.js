import { services } from 'blood-native'
import 'blood-native/entry'

const LANES = ['setup', 'fitness', 'tv', 'speaker', 'lights', 'backlight']

const phone = () => globalThis.expo.modules.OpenHome

services.add('store', {
  read: () => phone().read(),
  write: (batch) => phone().write(JSON.stringify(batch)),
  rest: (hasWork) => phone().rest(hasWork),
})
for (const lane of LANES) services.add(lane, { request: (ask) => phone().request(JSON.stringify(ask)) })
services.add('alarm', {
  ring_at: (time) => phone().ringAt(time),
  silence: () => phone().silence(),
})
services.add('wifi', {
  addListener(event, run) {
    const subscription = phone().addListener('wifi', ({ connected }) => run(connected))
    run(phone().isOnWifi())
    return subscription
  },
})
