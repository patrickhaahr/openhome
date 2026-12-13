'use strict';

var assert = require('assert');
var fs = require('fs');
var path = require('path');
var vm = require('vm');

var source = fs.readFileSync(path.join(__dirname, 'ui', 'HomeChooserLifecycle.js'), 'utf8');
var hc = vm.runInThisContext('(function () {' + source + '\nreturn {' +
  'APP_ID: APP_ID, STOCK_HOME_ID: STOCK_HOME_ID, HIDDEN_APPS: HIDDEN_APPS, MAX_ICON_BATCH: MAX_ICON_BATCH,' +
  'parseInfo: parseInfo, filterLaunchPoints: filterLaunchPoints, filterApps: filterApps,' +
  'planIconRequests: planIconRequests, applyIconsReply: applyIconsReply, launchPayload: launchPayload' +
  '}; })')();

assert.deepStrictEqual(
  hc.parseInfo(JSON.stringify({returnValue: true, apiVersion: 3, root: true, permitted: true, isSelectedHome: true})),
  {state: 'ready', apiVersion: 3, isSelectedHome: true}
);
assert.strictEqual(hc.parseInfo(JSON.stringify({returnValue: true, apiVersion: 3, root: false, permitted: true})).reason, 'not-root');
assert.strictEqual(hc.parseInfo(JSON.stringify({returnValue: true, apiVersion: 3, root: true, permitted: false})).reason, 'not-permitted');
assert.strictEqual(hc.parseInfo(JSON.stringify({returnValue: false, errorCode: 'forbidden'})).reason, 'service-error');
assert.strictEqual(hc.parseInfo('not-json').reason, 'service-error');

var filtered = hc.filterLaunchPoints([
  {id: 'youtube.leanback.v4', launchPointId: 'youtube.leanback.v4_default', title: 'YouTube', largeIcon: '/a/large.png', icon: '/a/icon.png'},
  {id: hc.APP_ID, launchPointId: hc.APP_ID + '_default', title: 'OpenHome'},
  {id: hc.STOCK_HOME_ID, launchPointId: hc.STOCK_HOME_ID + '_default', title: 'Home'},
  {id: 'amazon.alexa.view', launchPointId: 'amazon.alexa.view_default', title: 'Alexa'},
  {id: 'netflix', launchPointId: 'netflix_default', title: 'Netflix', icon: '/n/icon.png', params: {source: 'dock'}}
], hc.HIDDEN_APPS, hc.APP_ID, {});
assert.deepStrictEqual(filtered.map(function (e) { return e.id; }), ['youtube.leanback.v4', 'netflix']);

var fallbackApps = hc.filterApps([
  {id: 'netflix', title: 'Netflix', visible: true, icon: 'icon.png'},
  {id: 'hidden.app', title: 'Hidden', visible: false},
  {id: 'youtube.leanback.v4', title: 'aardvark', visible: true, icon: 'icon.png'}
], hc.HIDDEN_APPS, hc.APP_ID, {});
assert.deepStrictEqual(fallbackApps.map(function (e) { return e.id; }), ['youtube.leanback.v4', 'netflix']);

var cache = {};
var batch = hc.planIconRequests(filtered, cache, hc.MAX_ICON_BATCH);
assert.strictEqual(batch.length, 2);
assert.deepStrictEqual(batch[0].item, {launchPointId: 'youtube.leanback.v4_default', size: 'largeIcon'});
assert.deepStrictEqual(batch[1].item, {launchPointId: 'netflix_default', size: 'icon'});

var outcome = hc.applyIconsReply(batch, JSON.stringify({
  returnValue: true,
  icons: [
    {errorCode: 'noIcon', errorText: 'Missing'},
    {dataUrl: 'data:image/png;base64,AAAA'}
  ]
}), cache);
assert.strictEqual(outcome.changed, true);
assert.strictEqual(outcome.fallback.length, 1);
assert.deepStrictEqual(outcome.fallback[0].item, {launchPointId: 'youtube.leanback.v4_default', size: 'icon'});
assert.strictEqual(cache[filtered[1].iconKey], 'data:image/png;base64,AAAA');

var retryOutcome = hc.applyIconsReply(outcome.fallback, JSON.stringify({
  returnValue: true,
  icons: [{errorCode: 'overBudget', errorText: 'Retry'}]
}), cache);
assert.strictEqual(retryOutcome.retry.length, 1);
assert.strictEqual(retryOutcome.fallback.length, 0);

assert.deepStrictEqual(hc.launchPayload(filtered[1]), {
  id: 'netflix',
  launchPointId: 'netflix_default',
  params: {source: 'dock'}
});
assert.deepStrictEqual(hc.launchPayload({id: 'org.webosbrew.hbchannel'}), {id: 'org.webosbrew.hbchannel'});

console.log('TV Home Chooser launcher: getInfo, filtering, icon batching/fallback and launch payloads passed');

for (var response of [{returnValue: false}, {returnValue: true, icons: []}, 'invalid']) {
  var unavailable = {};
  hc.applyIconsReply(batch, response, unavailable);
  assert.strictEqual(hc.planIconRequests(filtered, unavailable, 64).length, 0);
}
