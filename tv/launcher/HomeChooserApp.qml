import QtQuick 2.12
import Eos.Window 0.1
import WebOSServices 1.0
import "ui" as OH
import "ui/LauncherLifecycles.js" as Lifecycles
import "ui/HomeChooserLifecycle.js" as HC

WebOSWindow {
    id: window
    width: 1920
    height: 1080
    visible: true
    color: "#000000"
    appId: HC.APP_ID
    title: "OpenHome"

    onVisibleChanged: {
        home.now = new Date();
        if (visible) {
            home.takeFocus();
            home.refresh();
            home.ensureHomeChooser();
        } else {
            home.agentOpen = false;
        }
    }

    FocusScope {
        id: home
        anchors.fill: parent
        focus: true
        readonly property real s: width / 1920
        function r(v) { return Math.round(v * s); }
        readonly property string family: face.status === FontLoader.Ready ? face.name : "sans-serif"
        FontLoader { id: face; source: Qt.resolvedUrl("fonts/FamiljenGrotesk-Regular.ttf") }
        FontLoader { source: Qt.resolvedUrl("fonts/FamiljenGrotesk-SemiBold.ttf") }
        readonly property int columns: 6
        readonly property int tileW: r(262)
        readonly property int gapX: r(30)
        property var apps: []
        property var dockApps: []
        property var iconCache: ({})
        property var iconQueue: []
        property var activeIconBatch: []
        property int hcApiVersion: 0
        property var appsSubToken: null
        property bool drawer: false
        property bool agentOpen: false
        property bool reducedMotion: false
        property string region: "apps"
        property int appIndex: 0
        property int controlIndex: 0
        property var now: new Date()
        property var reader: Lifecycles.UNREAD
        readonly property var live: reader.live
        readonly property bool reading: reader.state === "reading"
        property var sender: Lifecycles.UNSENT
        readonly property string pending: sender.state === "sending" ? sender.command : ""
        readonly property string acknowledged: sender.state === "accepted" ? sender.command : ""
        readonly property string failed: sender.state === "uncertain" ? sender.command : ""
        readonly property var commands: ["lights-on", "lights-off", "speaker-bluetooth", "speaker-optical"]
        readonly property var labels: ["Tænd lys", "Sluk lys", "Bluetooth", "Optisk indgang"]
        readonly property var glyphs: ["bulb", "bulb-off", "bluetooth", "optical"]
        readonly property bool today: live.day === Qt.formatDateTime(now, "yyyy-MM-dd")
        readonly property var weather: today && (!live.weather.fetchedAt || now.getTime() - Date.parse(live.weather.fetchedAt) < 21600000) ? live.weather : ({state: "unavailable", temperature: null, code: null, high: null, low: null, rain: null, wind: null})
        readonly property bool weatherStale: weather.state === "stale" || (weather.validUntil && Date.parse(weather.validUntil) <= now.getTime())
        readonly property var recovery: today ? live.recovery : ({state: "unavailable", charge: null, rest: null, effort: null, freshness: "unknown"})

        function takeFocus() { forceActiveFocus(); }
        function danishDate(date) {
            var weekdays = ["søndag", "mandag", "tirsdag", "onsdag", "torsdag", "fredag", "lørdag"];
            var months = ["januar", "februar", "marts", "april", "maj", "juni", "juli", "august", "september", "oktober", "november", "december"];
            return weekdays[date.getDay()] + " " + date.getDate() + ". " + months[date.getMonth()];
        }
        function applyEntries(next) {
            apps = next;
            dockApps = next.slice(0, columns);
            appIndex = Math.max(0, Math.min(appIndex, (drawer ? apps : dockApps).length - 1));
            queueMissingIcons();
        }
        function repaintIcons() {
            var updated = HC.applyCachedIcons(apps, iconCache);
            apps = updated;
            dockApps = updated.slice(0, columns);
        }
        function queueMissingIcons() {
            if (hcApiVersion < 2 || activeIconBatch.length > 0) return;
            var batch = HC.planIconRequests(apps, iconCache, HC.MAX_ICON_BATCH);
            if (!batch.length) return;
            activeIconBatch = batch;
            hcIconsService.call(HC.SERVICE, "/getIcons", JSON.stringify({
                items: batch.map(function (req) { return req.item; })
            }));
        }
        function flushIconQueue() {
            if (activeIconBatch.length > 0 || !iconQueue.length) {
                queueMissingIcons();
                return;
            }
            var batch = iconQueue.splice(0, HC.MAX_ICON_BATCH);
            activeIconBatch = batch;
            hcIconsService.call(HC.SERVICE, "/getIcons", JSON.stringify({
                items: batch.map(function (req) { return req.item; })
            }));
        }
        function ensureHomeChooser() {
            hcInfoService.call(HC.SERVICE, "/getInfo", "{}");
        }
        function subscribeApps() {
            if (appsSubToken !== null) return;
            var method = hcApiVersion >= 2 ? "/listLaunchPoints" : "/listApps";
            appsSubToken = hcAppsService.call(HC.SERVICE, method, JSON.stringify({subscribe: hcApiVersion >= 2}));
        }
        function launch(e) {
            var payload = HC.launchPayload(e);
            if (payload) launchService.call("luna://com.webos.applicationManager", "/launch", JSON.stringify(payload));
        }
        function openDrawer() { drawer = true; region = "apps"; takeFocus(); }
        function closeDrawer() { drawer = false; appIndex = Math.min(appIndex, dockApps.length - 1); region = "apps"; takeFocus(); }
        function selectApp(i) { appIndex = i; region = "apps"; takeFocus(); }
        function selectControl(i) { controlIndex = i; region = "controls"; takeFocus(); }
        function activate() {
            if (agentOpen) { agent.speaking = !agent.speaking; return; }
            if (region === "controls") {
                if (controlIndex === 4) agentOpen = true;
                else if (controlIndex === 5) pictureProfile.toggle();
                else send(commands[controlIndex]);
            } else launch((drawer ? apps : dockApps)[appIndex]);
        }
        function navigate(key) {
            if (agentOpen) return;
            if (region === "controls") {
                if (controlIndex === 4) {
                    if (key === Qt.Key_Right) controlIndex = 2;
                    if (key === Qt.Key_Up) controlIndex = 1;
                    if (key === Qt.Key_Down || key === Qt.Key_Left) { region = "apps"; appIndex = Math.min(3, dockApps.length - 1); }
                } else {
                    if (key === Qt.Key_Left) controlIndex = 4;
                    if (key === Qt.Key_Up) controlIndex = controlIndex === 5 ? 3 : Math.max(0, controlIndex - 1);
                    if (key === Qt.Key_Down) {
                        if (controlIndex < 3) controlIndex++;
                        else if (controlIndex === 3) controlIndex = 5;
                        else { region = "apps"; appIndex = dockApps.length - 1; }
                    }
                }
            } else if (drawer) {
                if (key === Qt.Key_Left) appIndex = Math.max(0, appIndex - 1);
                if (key === Qt.Key_Right) appIndex = Math.min(apps.length - 1, appIndex + 1);
                if (key === Qt.Key_Up) { if (appIndex < columns) closeDrawer(); else appIndex -= columns; }
                if (key === Qt.Key_Down) appIndex = Math.min(apps.length - 1, appIndex + columns);
            } else {
                if (key === Qt.Key_Left) appIndex = Math.max(0, appIndex - 1);
                if (key === Qt.Key_Right) appIndex = Math.min(dockApps.length - 1, appIndex + 1);
                if (key === Qt.Key_Up) { region = "controls"; controlIndex = appIndex === 5 ? 5 : 4; }
                if (key === Qt.Key_Down) openDrawer();
            }
        }
        function readEvent(event) {
            var next = Lifecycles.read(reader, event);
            if (next === reader) return false;
            reader = next;
            if (next.state === "idle") readTimeout.stop();
            return true;
        }
        function parseState(req) {
            try {
                if (req.status !== 200) return null;
                var data = JSON.parse(req.responseText);
                return data.day && data.weather && data.recovery ? data : null;
            } catch (e) { return null; }
        }
        function refresh() {
            var req = new XMLHttpRequest();
            if (!readEvent({type: "start", flight: req})) return;
            req.open("GET", "http://127.0.0.1:39479/state");
            req.setRequestHeader("X-OpenHome-TV", "1");
            req.onreadystatechange = function() {
                if (req.readyState === XMLHttpRequest.DONE) readEvent({type: "settle", flight: req, data: parseState(req)});
            };
            readTimeout.restart(); req.send();
        }
        function sendEvent(event) {
            var next = Lifecycles.send(sender, event);
            if (next === sender) return false;
            sender = next;
            if (next.state === "sending") feedbackTimer.stop();
            else if (next.state !== "idle") { commandTimeout.stop(); feedbackTimer.restart(); }
            return true;
        }
        function send(command) {
            var req = new XMLHttpRequest();
            if (!sendEvent({type: "start", flight: req, command: command})) return;
            req.open("POST", "http://127.0.0.1:39479/command/" + command);
            req.setRequestHeader("X-OpenHome-TV", "1");
            req.onreadystatechange = function() {
                if (req.readyState !== XMLHttpRequest.DONE) return;
                var ok = false;
                try { ok = req.status === 200 && JSON.parse(req.responseText).state === "accepted"; } catch (e) {}
                sendEvent({type: "settle", flight: req, accepted: ok});
            };
            commandTimeout.restart(); req.send();
        }
        function temperature(v) { return v === null || v === undefined ? "–" : Math.round(v) + "°"; }
        function weatherGlyph(code) {
            if (code === 0 || code === 1) return "sun";
            if (code === 2) return "cloud-sun";
            if (code === 3) return "cloud";
            if (code === 45 || code === 48) return "fog";
            if ([51,53,55,56,57,61,63,65,66,67,80,81,82].indexOf(code) !== -1) return "rain";
            if ([71,73,75,77,85,86].indexOf(code) !== -1) return "snow";
            if ([95,96,99].indexOf(code) !== -1) return "storm";
            return "unknown";
        }
        function isBackKey(key) {
            return key === Qt.Key_Back || key === Qt.Key_Escape || key === 0x01000061 || key === 16777313;
        }

        Component.onCompleted: { takeFocus(); refresh(); ensureHomeChooser(); }

        Service {
            id: hcInfoService
            appId: HC.APP_ID
            onResponse: {
                var info = HC.parseInfo(payload);
                if (info.state !== "ready") return;
                home.hcApiVersion = info.apiVersion;
                home.subscribeApps();
            }
        }
        Service {
            id: hcAppsService
            appId: HC.APP_ID
            onResponse: {
                var data = HC.parseJson(payload);
                if (!data || data.returnValue !== true) {
                    home.appsSubToken = null;
                    return;
                }
                if (Array.isArray(data.launchPoints)) {
                    home.applyEntries(HC.filterLaunchPoints(data.launchPoints, HC.HIDDEN_APPS, HC.APP_ID, home.iconCache));
                } else if (Array.isArray(data.apps)) {
                    home.applyEntries(HC.filterApps(data.apps, HC.HIDDEN_APPS, HC.APP_ID, home.iconCache));
                }
            }
        }
        Service {
            id: hcIconsService
            appId: HC.APP_ID
            onResponse: {
                var batch = home.activeIconBatch;
                home.activeIconBatch = [];
                var outcome = HC.applyIconsReply(batch, payload, home.iconCache);
                if (outcome.changed) home.repaintIcons();
                if (outcome.fallback.length) home.iconQueue = home.iconQueue.concat(outcome.fallback);
                if (outcome.retry.length) home.iconQueue = home.iconQueue.concat(outcome.retry);
                home.flushIconQueue();
            }
        }
        Service {
            id: launchService
            appId: HC.APP_ID
        }

        Timer { interval: 5000; running: window.visible; repeat: true; triggeredOnStart: true; onTriggered: home.now = new Date() }
        Timer { interval: 60000; running: window.visible; repeat: true; onTriggered: home.refresh() }
        Timer {
            id: readTimeout; interval: 10000
            onTriggered: {
                var flight = home.reader.flight;
                if (home.readEvent({type: "timeout"})) flight.abort();
            }
        }
        Timer {
            id: commandTimeout; interval: 14000
            onTriggered: {
                var flight = home.sender.flight;
                if (home.sendEvent({type: "timeout"})) flight.abort();
            }
        }
        Timer { id: feedbackTimer; interval: 4500; onTriggered: home.sendEvent({type: "feedbackElapsed"}) }

        Keys.onPressed: {
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                activate();
                event.accepted = true;
            } else if ([Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down].indexOf(event.key) !== -1) {
                navigate(event.key);
                event.accepted = true;
            } else if (isBackKey(event.key)) {
                event.accepted = true;
            }
        }
        Keys.onReleased: {
            if (isBackKey(event.key)) {
                if (agentOpen) agentOpen = false;
                else if (drawer) closeDrawer();
                event.accepted = true;
            }
        }

        OH.PictureProfile { id: pictureProfile; appId: HC.APP_ID; active: window.visible }
        Rectangle { anchors.fill: parent; color: "#000000" }
        MouseArea {
            anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.AllButtons
            onWheel: { home.navigate(wheel.angleDelta.y < 0 ? Qt.Key_Down : Qt.Key_Up); wheel.accepted = true; }
            onClicked: home.takeFocus()
        }
        OH.HomeDashboard { host: home; profile: pictureProfile; tiles: appTile }
        Item {
            anchors.fill: parent; visible: home.drawer
            GridView {
                id: grid; x: r(89); y: r(175); width: cellWidth * 6 + leftMargin; height: r(825)
                cellWidth: r(292); cellHeight: r(240); leftMargin: r(10); topMargin: r(12); bottomMargin: r(30)
                clip: true; interactive: false; model: home.apps; delegate: appTile
                currentIndex: home.appIndex
                highlight: Item {}
                highlightMoveDuration: 0
                preferredHighlightBegin: r(12); preferredHighlightEnd: height - r(220); highlightRangeMode: GridView.ApplyRange
            }
        }
        Component {
            id: appTile
            Item {
                id: tile
                property var app: modelData
                readonly property bool selected: home.region === "apps" && home.appIndex === index
                width: home.tileW; height: r(188)
                Accessible.role: Accessible.Button
                Accessible.name: app ? app.title : "App"
                Accessible.onPressAction: home.launch(tile.app)
                OH.AppArtwork {
                    anchors.fill: parent; cornerRadius: r(22); iconSize: r(154)
                    source: tile.app ? tile.app.iconUrl || "" : ""
                    ground: tile.app && (tile.app.bgColor || tile.app.iconColor) ? (tile.app.bgColor || tile.app.iconColor) : "#111213"
                }
                Rectangle {
                    anchors.fill: parent; radius: r(22); color: "transparent"
                    border.color: "#ecece6"; border.width: tile.selected ? r(4) : 0
                }
                MouseArea {
                    anchors.fill: parent; hoverEnabled: true
                    onEntered: home.selectApp(index)
                    onClicked: home.launch(tile.app)
                }
            }
        }
        OH.AgentScreen { id: agent; anchors.fill: parent; visible: home.agentOpen && window.visible; reducedMotion: home.reducedMotion; onDismissed: { home.agentOpen = false; home.takeFocus(); } }
    }
}
