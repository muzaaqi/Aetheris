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

    readonly property var previewProjects: [
        {
            id: "/home/muzaaqi/Projects/Aetheris",
            name: "Aetheris",
            path: "/home/muzaaqi/Projects/Aetheris",
            sessions: [
                { id: "s1", title: "Aetheris Daemon Foundation Setup", time_ago: "1m", is_active: true, last_modified: 0 }
            ]
        },
        {
            id: "/home/muzaaqi/Learn/uts_fd",
            name: "uts_fd",
            path: "/home/muzaaqi/Learn/uts_fd",
            sessions: [
                { id: "s2", title: "Digital Forensics Exam Files Review", time_ago: "1d", is_active: false, last_modified: 0 }
            ]
        },
        {
            id: "/home/muzaaqi/Projects/MuMu",
            name: "MuMu - Multifunctional Discord Bot",
            path: "/home/muzaaqi/Projects/MuMu",
            sessions: [
                { id: "s3", title: "Inisialisasi Proyek Dan Aturan Kerja", time_ago: "2d", is_active: false, last_modified: 0 }
            ]
        },
        {
            id: "/home/muzaaqi/Projects/podo",
            name: "podo",
            path: "/home/muzaaqi/Projects/podo",
            sessions: [
                { id: "s4", title: "Reading Agents Documentation", time_ago: "3d", is_active: false, last_modified: 0 }
            ]
        },
        {
            id: "/home/muzaaqi/Projects/Mobile-Computing",
            name: "Mobile Computing",
            path: "/home/muzaaqi/Projects/Mobile-Computing",
            sessions: [
                { id: "s5", title: "Obsidian Journal Review Assignment", time_ago: "4d", is_active: false, last_modified: 0 }
            ]
        },
        {
            id: "/home/muzaaqi/Projects/ON-FIRE",
            name: "ON-FIRE",
            path: "/home/muzaaqi/Projects/ON-FIRE",
            sessions: [
                { id: "s6", title: "Analisis Project Baru", time_ago: "4d", is_active: false, last_modified: 0 }
            ]
        }
    ]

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
            itemType: "chat"
            toolCallId: ""
            toolName: ""
            toolArgs: ""
            requiresApproval: false
            status: "completed"
            subagentRole: ""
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
                                itemType: "chat",
                                toolCallId: "",
                                toolName: "",
                                toolArgs: "",
                                requiresApproval: false,
                                status: "completed",
                                subagentRole: "",
                                diff: "",
                                activitySteps: [],
                                timestampEpoch: Math.floor(Date.now() / 1000),
                                timestampStr: "just now"
                            });
                        }
                    }
                } else if (data.type === "tool_call_request") {
                    chatModel.append({
                        sender: "tool",
                        text: "",
                        itemType: "tool",
                        toolCallId: data.payload.tool_call_id || "",
                        toolName: data.payload.tool_name || "",
                        toolArgs: JSON.stringify(data.payload.args || {}),
                        requiresApproval: data.payload.requires_approval === true,
                        status: data.payload.requires_approval ? "pending" : "approved",
                        subagentRole: "",
                        diff: data.payload.diff || "",
                        activitySteps: []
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
                    if (!root.activeSessionId && root.projectList.length > 0) {
                        for (let p = 0; p < root.projectList.length; p++) {
                            const proj = root.projectList[p];
                            if (proj.sessions && proj.sessions.length > 0) {
                                root.switchSession(chatView.currentPlatform, proj.sessions[0].id);
                                break;
                            }
                        }
                    }
                } else if (data.type === "session_switched") {
                    root.activeSessionId = data.payload.session_id || "";
                    if (data.payload.platform) {
                        chatView.currentPlatform = data.payload.platform;
                    }
                    if (data.payload.workspace_path) {
                        root.currentWorkspacePath = data.payload.workspace_path;
                    }
                    chatModel.clear();
                    const history = data.payload.messages || [];
                    for (let i = 0; i < history.length; i++) {
                        chatModel.append({
                            sender: history[i].sender,
                            text: history[i].text,
                            itemType: history[i].item_type || "chat",
                            toolCallId: history[i].tool_call_id || "",
                            toolName: history[i].tool_name || "",
                            toolArgs: history[i].tool_args || "",
                            requiresApproval: false,
                            status: history[i].status || "completed",
                            subagentRole: history[i].subagent_role || "",
                            diff: history[i].diff || "",
                            activitySteps: history[i].activity_steps || [],
                            filesChangedCount: history[i].files_changed_count || 0,
                            diffAddTotal: history[i].diff_add_total || 0,
                            diffDelTotal: history[i].diff_del_total || 0,
                            timestampStr: history[i].timestamp_str || "",
                            timestampEpoch: history[i].timestamp_epoch || 0,
                            runningTasks: history[i].running_tasks || []
                        });
                    }
                    if (chatModel.count === 0) {
                        chatModel.append({
                            sender: "assistant",
                            text: "Switched to session: " + (data.payload.title || data.payload.session_id),
                            itemType: "chat",
                            toolCallId: "",
                            toolName: "",
                            toolArgs: "",
                            requiresApproval: false,
                            status: "completed",
                            subagentRole: "",
                            diff: "",
                            activitySteps: []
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
            itemType: "chat",
            toolCallId: "",
            toolName: "",
            toolArgs: "",
            requiresApproval: false,
            status: "completed",
            subagentRole: "",
            diff: "",
            timestampEpoch: Math.floor(Date.now() / 1000),
            timestampStr: "just now"
        });
        chatModel.append({
            sender: "assistant",
            text: "",
            itemType: "chat",
            toolCallId: "",
            toolName: "",
            toolArgs: "",
            requiresApproval: false,
            status: "completed",
            subagentRole: "",
            diff: "",
            timestampEpoch: Math.floor(Date.now() / 1000),
            timestampStr: "just now"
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

    function dispatchConfigUpdate(mode, thinking, platform, model) {
        if (ws.status === WebSocket.Open) {
            ws.sendTextMessage(JSON.stringify({
                type: "update_config",
                payload: {
                    platform: platform || chatView.currentPlatform,
                    mode: mode || chatView.currentMode,
                    thinking: thinking || (chatView.currentThinkingLevel ? chatView.currentThinkingLevel.toLowerCase() : "off"),
                    model: model || chatView.currentModel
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
        color: Colours.palette.m3surface
        border.color: Colours.palette.m3outlineVariant
        border.width: 1
        clip: true

        anchors.fill: parent

        ColumnLayout {
            spacing: 0
            anchors.fill: parent

            // Header bar (seamless top section)
            StyledRect {
                implicitHeight: 48
                color: Colours.palette.m3surfaceContainer
                Layout.fillWidth: true

                RowLayout {
                    anchors {
                        fill: parent
                        leftMargin: Tokens.padding.medium
                        rightMargin: Tokens.padding.medium
                    }
                    spacing: Tokens.spacing.small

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

                    // Active Project Pill
                    StyledRect {
                        visible: Boolean(root.currentWorkspacePath)
                        implicitHeight: 24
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
                        implicitHeight: 24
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

                    // Close Button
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
            }

            // 1px Horizontal Divider below Header
            StyledRect {
                Layout.fillWidth: true
                implicitHeight: 1
                color: Colours.palette.m3outlineVariant
            }

            // Body Row: Collapsible ProjectExplorer + 1px Divider + Main ChatView
            RowLayout {
                spacing: 0
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Left Collapsible Sidebar: Project & Session Explorer
                ProjectExplorer {
                    id: projectExplorer

                    Layout.preferredWidth: root.isSidebarOpen ? 260 : 0
                    visible: Layout.preferredWidth > 0
                    clip: true
                    projects: root.projectList.length > 0 ? root.projectList : (root.wsConnected ? [] : root.previewProjects)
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
                            itemType: "chat",
                            toolCallId: "",
                            toolName: "",
                            toolArgs: "",
                            requiresApproval: false,
                            status: "completed",
                            subagentRole: "",
                            diff: ""
                        });
                    }
                }

                // 1px Vertical Divider between Sidebar and ChatView
                StyledRect {
                    visible: root.isSidebarOpen
                    implicitWidth: 1
                    Layout.fillHeight: true
                    color: Colours.palette.m3outlineVariant
                }

                // Chat View
                ChatView {
                    id: chatView

                    messageModel: chatModel
                    isConnected: root.wsConnected

                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    onModeSelected: function(mode) {
                        root.dispatchConfigUpdate(mode, chatView.currentThinkingLevel.toLowerCase(), chatView.currentPlatform, chatView.currentModel);
                    }

                    onModelSelected: function(model, thinking) {
                        root.dispatchConfigUpdate(chatView.currentMode, thinking ? thinking.toLowerCase() : "off", chatView.currentPlatform, model);
                    }

                    onPlatformSelected: function(plat) {
                        root.dispatchConfigUpdate(chatView.currentMode, "off", plat, chatView.currentModel);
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
