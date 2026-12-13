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

function parseInfo(payload) {
    var data = typeof payload === "string" ? parseJson(payload) : payload;
    if (!data || data.returnValue !== true) return {state: "unavailable", reason: "service-error"};
    if (!(data.apiVersion >= 1)) return {state: "unavailable", reason: "old-api"};
    if (!data.root) return {state: "unavailable", reason: "not-root"};
    if (!data.permitted) return {state: "unavailable", reason: "not-permitted"};
    return {
        state: "ready",
        apiVersion: data.apiVersion,
        isSelectedHome: !!data.isSelectedHome
    };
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

function asciiLower(text) {
    return String(text || "").replace(/[A-Z]/g, function (c) { return c.toLowerCase(); });
}

function filterApps(apps, hiddenApps, selfId, iconCache) {
    var list = Array.isArray(apps) ? apps : [];
    var hidden = hiddenApps || HIDDEN_APPS;
    var self = selfId || APP_ID;
    var cache = iconCache || {};
    var out = [];
    for (var i = 0; i < list.length; i++) {
        var app = list[i];
        if (!app || app.visible === false || isHidden(app.id, hidden, self)) continue;
        var entry = {
            id: app.id,
            launchPointId: "",
            title: app.title || app.id,
            version: app.version || "",
            icon: app.icon || "",
            largeIcon: app.largeIcon || "",
            extraLargeIcon: app.extraLargeIcon || "",
            bgColor: app.bgColor || "",
            iconColor: app.iconColor || "",
            params: {},
            iconUrl: ""
        };
        entry.iconKey = iconKey(entry);
        if (Object.prototype.hasOwnProperty.call(cache, entry.iconKey)) entry.iconUrl = cache[entry.iconKey] || "";
        out.push(entry);
    }
    out.sort(function (a, b) {
        var ta = asciiLower(a.title), tb = asciiLower(b.title);
        if (ta !== tb) return ta < tb ? -1 : 1;
        return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
    });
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
