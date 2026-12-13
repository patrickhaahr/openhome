var APP_ID = "me.haahr.openhome.launcher";
var STOCK_HOME_ID = "com.webos.app.home";
var SERVICE = "luna://org.webosbrew.homechooser.service";
var MAX_ICON_BATCH = 64;
var HIDDEN_APPS = [
    APP_ID, STOCK_HOME_ID,
    "com.webos.app.mediadiscovery", "com.webos.app.discovery", "amazon.alexapr", "amazon.alexa.view",
    "lgchannels.uk", "com.webos.app.lgchannels", "com.webos.app.homeconnect",
    "com.webos.app.sportsteamsettings", "com.lgshop.app35", "com.lgtravel.app",
    "epoxyaisports", "com.lgtvod.app", "webos.day", "com.twin.app.audiochannel",
    "com.twin.app.gamingportal", "com.pirate.refresh",
    "org.aabytt.webos.custom-screensaver-aerial", "com.amazoff.patcher"
];

function parseJson(payload) {
    try { return JSON.parse(payload); } catch (e) { return null; }
}

function isHidden(id, hiddenApps, selfId) {
    if (!id || id === selfId || id === STOCK_HOME_ID) return true;
    return hiddenApps.indexOf(id) !== -1;
}

function iconKey(entry) {
    if (entry.launchPointId) return "lp:" + entry.launchPointId + "@" + (entry.largeIcon || entry.icon || "");
    return "app:" + entry.id + "@" + (entry.version || entry.largeIcon || entry.icon || "");
}

function filterLaunchPoints(launchPoints, hiddenApps, selfId, iconCache) {
    var list = Array.isArray(launchPoints) ? launchPoints : [];
    var hidden = hiddenApps || HIDDEN_APPS;
    var self = selfId || APP_ID;
    var cache = iconCache || {};
    var out = [];
    for (var i = 0; i < list.length; i++) {
        var lp = list[i];
        if (!lp || isHidden(lp.id, hidden, self)) continue;
        var entry = {
            id: lp.id,
            launchPointId: lp.launchPointId || "",
            title: lp.title || lp.id,
            icon: lp.icon || "",
            largeIcon: lp.largeIcon || "",
            extraLargeIcon: lp.extraLargeIcon || "",
            bgColor: lp.bgColor || "",
            iconColor: lp.iconColor || "",
            params: lp.params && typeof lp.params === "object" ? lp.params : {},
            iconUrl: ""
        };
        entry.iconKey = iconKey(entry);
        if (Object.prototype.hasOwnProperty.call(cache, entry.iconKey)) entry.iconUrl = cache[entry.iconKey] || "";
        out.push(entry);
    }
    return out;
}

function preferredIconSize(entry) {
    return entry.largeIcon ? "largeIcon" : "icon";
}

function iconRequestItem(entry, size) {
    var chosen = size || preferredIconSize(entry);
    if (entry.launchPointId) return {launchPointId: entry.launchPointId, size: chosen};
    return {id: entry.id, size: chosen};
}

function planIconRequests(entries, iconCache, limit) {
    var maxItems = Math.min(limit || MAX_ICON_BATCH, MAX_ICON_BATCH);
    var cache = iconCache || {};
    var batch = [];
    for (var i = 0; i < entries.length && batch.length < maxItems; i++) {
        var entry = entries[i];
        if (!Object.prototype.hasOwnProperty.call(cache, entry.iconKey)) {
            var size = preferredIconSize(entry);
            batch.push({entry: entry, size: size, item: iconRequestItem(entry, size)});
        }
    }
    return batch;
}

function applyIconsReply(batch, payload, iconCache) {
    var data = typeof payload === "string" ? parseJson(payload) : payload;
    var icons = data && data.returnValue === true && Array.isArray(data.icons) ? data.icons : [];
    var changed = false;
    var retry = [];
    var fallback = [];
    for (var i = 0; i < batch.length; i++) {
        var req = batch[i];
        var icon = icons[i] || {};
        if (icon.dataUrl) {
            iconCache[req.entry.iconKey] = icon.dataUrl;
            changed = true;
        } else if (icon.errorCode === "overBudget") {
            retry.push(req);
        } else if (icon.errorCode === "noIcon" && req.size === "largeIcon" && req.entry.icon) {
            fallback.push({entry: req.entry, size: "icon", item: iconRequestItem(req.entry, "icon")});
        } else {
            iconCache[req.entry.iconKey] = "";
        }
    }
    return {changed: changed, retry: retry, fallback: fallback};
}

function applyCachedIcons(entries, iconCache) {
    var cache = iconCache || {};
    var out = [];
    for (var i = 0; i < entries.length; i++) {
        var entry = entries[i];
        var url = cache[entry.iconKey] || "";
        if (entry.iconUrl === url) {
            out.push(entry);
            continue;
        }
        var copy = {};
        for (var k in entry) copy[k] = entry[k];
        copy.iconUrl = url;
        out.push(copy);
    }
    return out;
}

function launchPayload(entry) {
    if (!entry || !entry.id) return null;
    var payload = {id: entry.id};
    if (entry.launchPointId) payload.launchPointId = entry.launchPointId;
    if (entry.params && typeof entry.params === "object") payload.params = entry.params;
    return payload;
}

module.exports = {APP_ID, STOCK_HOME_ID, HIDDEN_APPS, MAX_ICON_BATCH, filterLaunchPoints, planIconRequests, applyIconsReply, launchPayload};

var installed = [];
var refreshing = null;

function call(uri, payload) {
    return new Promise(function (resolve, reject) {
        require("child_process").execFile("/var/lib/pearwebos/luna-send-n",
            ["-n", "1", "-a", APP_ID, uri, JSON.stringify(payload)],
            {timeout: 4000, maxBuffer: 2 * 1024 * 1024}, function (error, output) {
                var result = !error && parseJson(output);
                if (result && result.returnValue) resolve(result);
                else reject(new Error("TV service unavailable"));
            });
    });
}

async function catalogue() {
    var reply = await call(SERVICE + "/listLaunchPoints", {});
    var apps = filterLaunchPoints(reply.launchPoints);
    var cache = {};
    var todo = planIconRequests(apps, cache);
    while (todo.length) {
        var icons = await call(SERVICE + "/getIcons", {items: todo.map(function (req) { return req.item; })}).catch(function () { return null; });
        var result = applyIconsReply(todo, icons, cache);
        if (result.retry.length === todo.length) break;
        todo = result.fallback.concat(result.retry);
    }
    installed = apps;
    return applyCachedIcons(apps, cache).map(function (app) {
        return {id: app.id, launchPointId: app.launchPointId, title: app.title, iconUrl: app.iconUrl, iconColor: app.iconColor};
    });
}

module.exports.list = function () {
    if (!refreshing) {
        refreshing = catalogue();
        function clear() { refreshing = null; }
        refreshing.then(clear, clear);
    }
    return refreshing;
};

module.exports.launch = async function (target) {
    var app = installed.find(function (item) { return (item.launchPointId || item.id) === target; });
    if (!app) return false;
    await call("luna://com.webos.applicationManager/launch", launchPayload(app));
    return true;
};
