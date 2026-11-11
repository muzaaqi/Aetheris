import QtQuick
import QtQuick.Layouts
import QtWebSockets
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Hyprland
import Caelestia.Config
import qs.components
import qs.services
import "components"

// qmllint disable uncreatable-type
PanelWindow {
    id: root

    property alias isConnected: root.wsConnected
    readonly property bool wsConnected: ws.status === WebSocket.Open
    property bool isThinking: false
    property string currentWorkspacePath: ""
    property string currentGitBranch: ""
    property int skillsCount: 0
    property bool isSidebarOpen: false
    property var projectList: []
    property string activeSessionId: ""

    implicitWidth: root.isSidebarOpen ? 760 : 480
    Behavior on implicitWidth {
        NumberAnimation {
            duration: 180
            easing.type: Easing.OutCubic
        }
    }
    implicitHeight: 640
    color: "transparent"

    WlrLayershell.namespace: "caelestia-aetheris-hud"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: root.visible ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

    anchors {
        top: true
    }

    margins {
        top: 64
    }

    Shortcut {
        sequence: "Escape"
        onActivated: {
            if (chatView.hasActivePopup) {
                chatView.closeAllPopups();
            } else {
                root.visible = false;
            }
        }
    }

    HyprlandFocusGrab {
        active: root.visible && !filePickerProc.running && !folderPickerProc.running
        windows: [root]
        onCleared: root.visible = false
    }

    onVisibleChanged: {
        if (root.visible) {
            chatView.focusInput();
        } else {
            chatView.closeAllPopups();
        }
    }

    ListModel {
        id: chatModel

        ListElement {
            sender: "assistant"
            text: "Hello! I am Aetheris, your OS-level AI agent. How can I assist you in this workspace?"
            toolCallId: ""
            toolName: ""
            toolArgs: ""
            requiresApproval: false
            status: "completed"
            diff: ""
        }
    }

    WebSocket {
        id: ws

        url: "ws://127.0.0.1:21420"
        active: true

        onStatusChanged: {
            if (ws.status !== WebSocket.Open) {
                root.isThinking = false;
            } else if (ws.status === WebSocket.Open) {
                root.dispatchConfigUpdate(chatView.currentMode, "off", chatView.currentPlatform);
                root.requestProjectList(chatView.currentPlatform);
            }
        }

        onTextMessageReceived: function(message) {
            try {
                const data = JSON.parse(message);
                if (data.type === "token_stream") {
                    const payload = data.payload;
                    if (payload.done === true) {
                        root.isThinking = false;
                    }
                    if (payload.token) {
                        if (chatModel.count > 0 && chatModel.get(chatModel.count - 1).sender === "assistant") {
                            const last = chatModel.get(chatModel.count - 1);
                            chatModel.setProperty(chatModel.count - 1, "text", last.text + payload.token);
                        } else {
                            chatModel.append({
                                sender: "assistant",
                                text: payload.token,
                                toolCallId: "",
                                toolName: "",
                                toolArgs: "",
                                requiresApproval: false,
                                status: "completed",
                                diff: ""
                            });
                        }
                    }
                } else if (data.type === "tool_call_request") {
                    chatModel.append({
                        sender: "tool",
                        text: "",
                        toolCallId: data.payload.tool_call_id || "",
                        toolName: data.payload.tool_name || "",
                        toolArgs: JSON.stringify(data.payload.args || {}),
                        requiresApproval: data.payload.requires_approval === true,
                        status: data.payload.requires_approval ? "pending" : "approved",
                        diff: data.payload.diff || ""
                    });
                } else if (data.type === "tool_call_result") {
                    for (let i = 0; i < chatModel.count; i++) {
                        const item = chatModel.get(i);
                        if (item.toolCallId === data.payload.tool_call_id) {
                            chatModel.setProperty(i, "status", data.payload.success ? "completed" : "rejected");
                            break;
                        }
                    }
                } else if (data.type === "workspace_sync") {
                    root.currentWorkspacePath = data.payload.path || "";
                    root.currentGitBranch = data.payload.git_branch || "";
                    root.skillsCount = data.payload.skills_count || 0;
                } else if (data.type === "file_results") {
                    chatView.fileMatches = data.payload.matches || [];
                } else if (data.type === "project_list") {
                    root.projectList = data.payload.projects || [];
                } else if (data.type === "session_switched") {
                    root.activeSessionId = data.payload.session_id || "";
                    if (data.payload.workspace_path) {
                        root.currentWorkspacePath = data.payload.workspace_path;
                    }
                    chatModel.clear();
                    const history = data.payload.messages || [];
                    for (let i = 0; i < history.length; i++) {
                        chatModel.append({
                            sender: history[i].sender,
                            text: history[i].text,
                            toolCallId: "",
                            toolName: "",
                            toolArgs: "",
                            requiresApproval: false,
                            status: "completed",
                            diff: ""
                        });
                    }
                    if (chatModel.count === 0) {
                        chatModel.append({
                            sender: "assistant",
                            text: "Switched to session: " + (data.payload.title || data.payload.session_id),
                            toolCallId: "",
                            toolName: "",
                            toolArgs: "",
                            requiresApproval: false,
                            status: "completed",
                            diff: ""
                        });
                    }
                }
            } catch (e) {
                console.warn("Failed to parse Aetheris message:", e);
            }
        }
    }

    Timer {
        id: reconnectTimer

        interval: 2000
        repeat: true
        running: ws.status !== WebSocket.Open

        onTriggered: {
            ws.active = false;
            ws.active = true;
        }
    }

    function dispatchPrompt(text, attachments) {
        if ((!text && (!attachments || attachments.length === 0)) || ws.status !== WebSocket.Open)
            return;

        root.isThinking = true;
        chatModel.append({
            sender: "user",
            text: text,
            toolCallId: "",
            toolName: "",
            toolArgs: "",
            requiresApproval: false,
            status: "completed",
            diff: ""
        });
        chatModel.append({
            sender: "assistant",
            text: "",
            toolCallId: "",
            toolName: "",
            toolArgs: "",
            requiresApproval: false,
            status: "completed",
            diff: ""
        });

        const req = {
            type: "send_message",
            payload: {
                text: text,
                attachments: attachments || [],
                quote: null
            }
        };
        ws.sendTextMessage(JSON.stringify(req));
    }

    function dispatchConfigUpdate(mode, thinking, platform) {
        if (ws.status === WebSocket.Open) {
            ws.sendTextMessage(JSON.stringify({
                type: "update_config",
                payload: {
                    platform: platform || chatView.currentPlatform,
                    mode: mode || chatView.currentMode,
                    thinking: thinking || "off"
                }
            }));
        }
    }

    function requestProjectList(platform) {
        if (ws.status === WebSocket.Open) {
            ws.sendTextMessage(JSON.stringify({
                type: "list_projects",
                payload: {
                    platform: platform || chatView.currentPlatform
                }
            }));
        }
    }

    function switchSession(platform, sessionId) {
        if (ws.status === WebSocket.Open) {
            ws.sendTextMessage(JSON.stringify({
                type: "switch_session",
                payload: {
                    platform: platform || chatView.currentPlatform,
                    session_id: sessionId
                }
            }));
        }
    }

    Process {
        id: filePickerProc

        command: {
            const cmd = ["zenity", "--file-selection", "--multiple", "--separator=\n"];
            if (root.currentWorkspacePath) {
                cmd.push("--filename=" + root.currentWorkspacePath + "/");
            }
            return cmd;
        }
        stdout: StdioCollector {
            onStreamFinished: {
                if (!text) return;
                const lines = text.trim().split("\n");
                for (let i = 0; i < lines.length; i++) {
                    const clean = lines[i].trim();
                    if (clean) chatView.addAttachment(clean);
                }
                chatView.focusInput();
            }
        }
    }

    Process {
        id: folderPickerProc

        command: {
            const cmd = ["zenity", "--file-selection", "--directory"];
            if (root.currentWorkspacePath) {
                cmd.push("--filename=" + root.currentWorkspacePath + "/");
            }
            return cmd;
        }
        stdout: StdioCollector {
            onStreamFinished: {
                if (!text) return;
                const clean = text.trim();
                if (clean) chatView.addAttachment(clean);
                chatView.focusInput();
            }
        }
    }

    StyledRect {
        id: surfaceRect

        radius: Tokens.rounding.extraLarge
        color: Colours.tPalette.m3surfaceContainerHigh

        anchors.fill: parent

        ColumnLayout {
            spacing: 0
            anchors.fill: parent

            // Header bar
            StyledRect {
                implicitHeight: 68
                radius: Tokens.rounding.extraLarge
                color: Colours.palette.m3surfaceContainer

                Layout.fillWidth: true

                ColumnLayout {
                    anchors {
                        fill: parent
                        leftMargin: Tokens.padding.large
                        rightMargin: Tokens.padding.medium
                        topMargin: Tokens.padding.small
                        bottomMargin: Tokens.padding.small
                    }
                    spacing: Tokens.spacing.extraSmall

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Tokens.spacing.small

                        MaterialIcon {
                            text: "smart_toy"
                            color: root.wsConnected ? Colours.palette.m3primary : Colours.palette.m3outline
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }

                        StyledText {
                            text: "Aetheris HUD"
                            font: Tokens.font.title.small
                            color: Colours.palette.m3onSurface
                        }

                        // Project Explorer sidebar toggle button
                        StyledRect {
                            implicitWidth: 28
                            implicitHeight: 28
                            radius: Tokens.rounding.full
                            color: root.isSidebarOpen ? Colours.palette.m3surfaceContainerHighest : "transparent"
                            Accessible.role: Accessible.Button
                            Accessible.name: "Toggle Project Explorer"

                            MaterialIcon {
                                anchors.centerIn: parent
                                text: root.isSidebarOpen ? "dock_to_right" : "view_sidebar"
                                color: root.isSidebarOpen ? Colours.palette.m3primary : Colours.palette.m3onSurfaceVariant
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }

                            StateLayer {
                                anchors.fill: parent
                                radius: Tokens.rounding.full
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.isSidebarOpen = !root.isSidebarOpen
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                        }

                        StyledRect {
                            implicitWidth: 28
                            implicitHeight: 28
                            radius: Tokens.rounding.full
                            color: "transparent"

                            StateLayer {
                                anchors.fill: parent
                                radius: Tokens.rounding.full
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.visible = false
                            }

                            MaterialIcon {
                                anchors.centerIn: parent
                                text: "close"
                                color: Colours.palette.m3onSurfaceVariant
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }
                        }
                    }

                    // Context badges row
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Tokens.spacing.small

                        // Active Project Pill
                        StyledRect {
                            visible: Boolean(root.currentWorkspacePath)
                            implicitHeight: 22
                            implicitWidth: projRow.implicitWidth + Tokens.padding.medium
                            radius: Tokens.rounding.full
                            color: Colours.palette.m3surfaceContainerHigh

                            RowLayout {
                                id: projRow
                                anchors.centerIn: parent
                                spacing: Tokens.spacing.extraSmall

                                MaterialIcon {
                                    text: "folder"
                                    color: Colours.palette.m3onSurfaceVariant
                                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                                }

                                StyledText {
                                    text: {
                                        if (!root.currentWorkspacePath)
                                            return "";
                                        const clean = root.currentWorkspacePath.replace(/\/+$/, "");
                                        return clean.substring(clean.lastIndexOf("/") + 1) || root.currentWorkspacePath;
                                    }
                                    color: Colours.palette.m3onSurfaceVariant
                                    font: Tokens.font.label.small
                                    elide: Text.ElideMiddle
                                    Layout.maximumWidth: 120
                                }
                            }
                        }

                        // Git Branch Badge
                        StyledRect {
                            visible: Boolean(root.currentGitBranch)
                            implicitHeight: 22
                            implicitWidth: branchRow.implicitWidth + Tokens.padding.medium
                            radius: Tokens.rounding.full
                            color: Colours.palette.m3secondaryContainer

                            RowLayout {
                                id: branchRow
                                anchors.centerIn: parent
                                spacing: Tokens.spacing.extraSmall

                                MaterialIcon {
                                    text: "fork_right"
                                    color: Colours.palette.m3onSecondaryContainer
                                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                                }

                                StyledText {
                                    text: root.currentGitBranch
                                    color: Colours.palette.m3onSecondaryContainer
                                    font: Tokens.font.label.small
                                    elide: Text.ElideMiddle
                                    Layout.maximumWidth: 110
                                }
                            }
                        }

                        // Skills Count Badge
                        StyledRect {
                            visible: root.skillsCount > 0
                            implicitHeight: 22
                            implicitWidth: skillsRow.implicitWidth + Tokens.padding.medium
                            radius: Tokens.rounding.full
                            color: Colours.palette.m3tertiaryContainer

                            RowLayout {
                                id: skillsRow
                                anchors.centerIn: parent
                                spacing: Tokens.spacing.extraSmall

                                MaterialIcon {
                                    text: "bolt"
                                    color: Colours.palette.m3onTertiaryContainer
                                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                                }

                                StyledText {
                                    text: root.skillsCount + (root.skillsCount === 1 ? " skill" : " skills")
                                    color: Colours.palette.m3onTertiaryContainer
                                    font: Tokens.font.label.small
                                }
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                        }

                        // Connection status
                        StyledText {
                            visible: !root.wsConnected
                            text: "Connecting..."
                            font: Tokens.font.label.small
                            color: Colours.palette.m3outline
                        }
                    }
                }
            }

            // Body Row: Collapsible ProjectExplorer + Main ChatView
            RowLayout {
                spacing: Tokens.spacing.small
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Left Collapsible Sidebar: Project & Session Explorer
                ProjectExplorer {
                    id: projectExplorer

                    Layout.preferredWidth: root.isSidebarOpen ? 260 : 0
                    visible: Layout.preferredWidth > 0
                    clip: true
                    projects: root.projectList
                    activeSessionId: root.activeSessionId
                    currentPlatform: chatView.currentPlatform
                    Layout.fillHeight: true

                    Behavior on Layout.preferredWidth {
                        NumberAnimation {
                            duration: 180
                            easing.type: Easing.OutCubic
                        }
                    }

                    onPlatformChanged: function(plat) {
                        chatView.currentPlatform = plat;
                        root.dispatchConfigUpdate(chatView.currentMode, "off", plat);
                        root.requestProjectList(plat);
                    }

                    onSessionSelected: function(plat, projId, sessId) {
                        root.switchSession(plat, sessId);
                    }

                    onNewSessionRequested: function() {
                        root.activeSessionId = "";
                        chatModel.clear();
                        chatModel.append({
                            sender: "assistant",
                            text: "Started new conversation. How can I assist you?",
                            toolCallId: "",
                            toolName: "",
                            toolArgs: "",
                            requiresApproval: false,
                            status: "completed",
                            diff: ""
                        });
                    }
                }

                // Chat View
                ChatView {
                    id: chatView

                    messageModel: chatModel
                    isConnected: root.wsConnected

                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    onModeSelected: function(mode) {
                        root.dispatchConfigUpdate(mode, "off", chatView.currentPlatform);
                    }

                    onPlatformSelected: function(plat) {
                        root.dispatchConfigUpdate(chatView.currentMode, "off", plat);
                        root.requestProjectList(plat);
                    }

                    onFilesRequested: function() {
                        filePickerProc.running = true;
                    }

                    onFolderRequested: function() {
                        folderPickerProc.running = true;
                    }

                    onSendRequested: function(text, attachments) {
                        root.dispatchPrompt(text, attachments);
                    }

                    onToolApprovalRequested: function(toolCallId, approved) {
                        for (let i = 0; i < chatModel.count; i++) {
                            const item = chatModel.get(i);
                            if (item.toolCallId === toolCallId) {
                                chatModel.setProperty(i, "status", approved ? "approved" : "rejected");
                                break;
                            }
                        }
                        if (ws.status === WebSocket.Open) {
                            ws.sendTextMessage(JSON.stringify({
                                type: "tool_approval",
                                payload: {
                                    tool_call_id: toolCallId,
                                    approved: approved
                                }
                            }));
                        }
                    }

                    onFileSearchRequested: function(query) {
                        if (ws.status === WebSocket.Open) {
                            ws.sendTextMessage(JSON.stringify({
                                type: "search_files",
                                payload: {
                                    query: query,
                                    limit: 8
                                }
                            }));
                        }
                    }
                }
            }
        }
    }
}
