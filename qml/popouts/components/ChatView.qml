import QtQuick
import QtQuick.Layouts
import Quickshell
import Caelestia.Config
import qs.components
import qs.components.controls
import qs.services

Item {
    id: root

    property alias messageModel: messageListView.model
    property alias fileMatches: mentionPopup.matches
    property bool isConnected: true
    property var attachments: []
    property bool mentionQueryActive: false
    property int mentionStartIndex: -1
    property string currentPlatform: "antigravity"
    property string currentMode: "turbo"
    property string currentModel: currentPlatform === "claude" ? "Claude 3.7 Sonnet" : "Gemini 3.8 Flash"
    property string currentThinkingLevel: currentPlatform === "claude" ? "" : "High"
    readonly property bool hasActivePopup: contextPopup.isOpen || modelPopup.isOpen || modePopup.isOpen || mentionPopup.visible

    signal sendRequested(string text, var attachments)
    signal fileSearchRequested(string query)
    signal toolApprovalRequested(string toolCallId, bool approved)
    signal modeSelected(string mode)
    signal platformSelected(string platform)
    signal modelSelected(string model, string thinking)
    signal filesRequested()
    signal folderRequested()

    onCurrentPlatformChanged: {
        if (root.currentPlatform === "claude") {
            root.currentModel = "Claude 3.7 Sonnet";
            root.currentThinkingLevel = "";
        } else {
            root.currentModel = "Gemini 3.8 Flash";
            root.currentThinkingLevel = "High";
        }
    }

    onVisibleChanged: {
        if (!root.visible) {
            root.closeAllPopups();
        }
    }

    function closeAllPopups() {
        contextPopup.close();
        modelPopup.close();
        modePopup.close();
        root.mentionQueryActive = false;
    }

    property int nowSecs: Math.floor(Date.now() / 1000)

    Timer {
        id: timestampTicker
        interval: 10000
        running: true
        repeat: true
        onTriggered: {
            root.nowSecs = Math.floor(Date.now() / 1000);
        }
    }

    function formatTimeAgo(epochSecs) {
        if (!epochSecs || epochSecs <= 0) return "";
        var diff = root.nowSecs - epochSecs;
        if (diff < 0) diff = 0;
        if (diff < 60) return "just now";
        var mins = Math.floor(diff / 60);
        if (mins < 60) return mins + "m ago";
        var hours = Math.floor(mins / 60);
        if (hours < 24) return hours + "h ago";
        var days = Math.floor(hours / 24);
        return days + "d ago";
    }

    function submitPrompt() {
        if (!root.isConnected)
            return;

        const trimmed = inputField.text.trim();
        if (trimmed.length > 0 || root.attachments.length > 0) {
            root.sendRequested(trimmed, root.attachments.slice());
            inputField.text = "";
            root.attachments = [];
            root.mentionQueryActive = false;
            root.mentionStartIndex = -1;
        }
    }

    function addAttachment(path) {
        if (!path)
            return;
        const list = root.attachments.slice();
        if (!list.includes(path)) {
            list.push(path);
            root.attachments = list;
        }
    }

    function removeAttachment(index) {
        const list = root.attachments.slice();
        list.splice(index, 1);
        root.attachments = list;
    }

    function checkMention() {
        const text = inputField.text;
        const atIndex = text.lastIndexOf("@");
        if (atIndex !== -1) {
            const isAtStartOrWhitespace = atIndex === 0 || text.charAt(atIndex - 1) === " " || text.charAt(atIndex - 1) === "\n" || text.charAt(atIndex - 1) === "\t";
            if (isAtStartOrWhitespace) {
                const candidate = text.substring(atIndex + 1);
                if (candidate.indexOf(" ") === -1 && candidate.indexOf("\n") === -1 && candidate.indexOf("\t") === -1) {
                    root.mentionStartIndex = atIndex;
                    root.mentionQueryActive = true;
                    root.fileSearchRequested(candidate);
                    return;
                }
            }
        }
        root.mentionQueryActive = false;
        root.mentionStartIndex = -1;
    }

    function insertMention(path) {
        if (root.mentionStartIndex >= 0) {
            const text = inputField.text;
            const prefix = text.substring(0, root.mentionStartIndex);
            const newText = prefix + "@" + path + " ";
            inputField.text = newText;
            inputField.cursorPosition = newText.length;
        }
        root.mentionQueryActive = false;
        root.mentionStartIndex = -1;
    }

    function focusInput() {
        inputField.forceActiveFocus();
    }

    FileDropArea {
        anchors.fill: parent
        onFilesDropped: function(paths) {
            for (let i = 0; i < paths.length; i++) {
                root.addAttachment(paths[i]);
            }
        }
    }

    MouseArea {
        id: popupDismisser

        anchors.fill: parent
        z: 90
        visible: contextPopup.isOpen || modelPopup.isOpen || modePopup.isOpen
        onClicked: {
            root.closeAllPopups();
        }
    }

    ColumnLayout {
        id: mainLayout

        spacing: Tokens.spacing.medium

        anchors {
            fill: parent
            margins: Tokens.padding.medium
        }

        // Messages list
        ListView {
            id: messageListView

            clip: true
            spacing: Tokens.spacing.small
            boundsBehavior: Flickable.StopAtBounds

            Layout.fillWidth: true
            Layout.fillHeight: true

            StyledScrollBar.vertical: StyledScrollBar {
                flickable: messageListView
            }

            onCountChanged: {
                Qt.callLater(() => {
                    messageListView.positionViewAtEnd();
                });
            }

            onContentHeightChanged: {
                if (atYEnd)
                    positionViewAtEnd();
            }

            delegate: Component {
                id: messageDelegate

                Item {
                    id: delegateRoot

                    required property string sender
                    required property string text
                    property string itemType: typeof model !== "undefined" && typeof model.itemType !== "undefined" ? model.itemType : ""
                    property string toolCallId: typeof model !== "undefined" && typeof model.toolCallId !== "undefined" ? model.toolCallId : ""
                    property string toolName: typeof model !== "undefined" && typeof model.toolName !== "undefined" ? model.toolName : ""
                    property string toolArgs: typeof model !== "undefined" && typeof model.toolArgs !== "undefined" ? model.toolArgs : ""
                    property bool requiresApproval: typeof model !== "undefined" && typeof model.requiresApproval !== "undefined" ? model.requiresApproval : false
                    property string status: typeof model !== "undefined" && typeof model.status !== "undefined" ? model.status : "completed"
                    property string subagentRole: typeof model !== "undefined" && typeof model.subagentRole !== "undefined" ? model.subagentRole : ""
                    property string diff: typeof model !== "undefined" && typeof model.diff !== "undefined" ? model.diff : ""
                    property var activitySteps: typeof model !== "undefined" && typeof model.activitySteps !== "undefined" ? model.activitySteps : []
                    property int filesChangedCount: typeof model !== "undefined" && typeof model.filesChangedCount !== "undefined" ? model.filesChangedCount : 0
                    property int diffAddTotal: typeof model !== "undefined" && typeof model.diffAddTotal !== "undefined" ? model.diffAddTotal : 0
                    property int diffDelTotal: typeof model !== "undefined" && typeof model.diffDelTotal !== "undefined" ? model.diffDelTotal : 0
                    property string timestampStr: typeof model !== "undefined" && typeof model.timestampStr !== "undefined" ? model.timestampStr : ""
                    property int timestampEpoch: typeof model !== "undefined" && typeof model.timestampEpoch !== "undefined" ? model.timestampEpoch : 0
                    property var runningTasks: typeof model !== "undefined" && typeof model.runningTasks !== "undefined" ? model.runningTasks : []

                    readonly property bool isActivity: sender === "activity" || itemType === "activity"
                    readonly property bool isThinking: sender === "thinking" || itemType === "thinking"
                    readonly property bool isSubagent: (sender === "subagent" || itemType === "subagent") && !isActivity
                    readonly property bool isTool: (sender === "tool" || itemType === "tool") && toolName.length > 0 && requiresApproval && status === "pending"
                    readonly property bool isTask: (sender === "task" || itemType === "task") && !isActivity
                    readonly property bool isUser: sender === "user"

                    width: messageListView.width
                    implicitHeight: isActivity ? activityGroup.implicitHeight + Tokens.spacing.extraSmall
                                  : isThinking ? thinkingRow.implicitHeight + Tokens.spacing.extraSmall
                                  : isSubagent ? subagentCard.implicitHeight + Tokens.spacing.extraSmall
                                  : isTool ? toolCard.implicitHeight + Tokens.spacing.extraSmall
                                  : isTask ? taskPill.implicitHeight + Tokens.spacing.extraSmall
                                  : isUser ? (bubbleRect.visible ? bubbleRect.implicitHeight + Tokens.spacing.extraSmall : 0)
                                  : (assistantCol.visible ? assistantCol.implicitHeight + Tokens.spacing.medium : 0)

                    // User Message Bubble
                    StyledRect {
                        id: bubbleRect

                        visible: delegateRoot.isUser && delegateRoot.text.length > 0
                        width: Math.min(messageText.implicitWidth + Tokens.padding.medium * 2, delegateRoot.width * 0.85)
                        implicitHeight: messageText.implicitHeight + Tokens.padding.medium * 2
                        radius: Tokens.rounding.large
                        color: Colours.palette.m3primaryContainer

                        anchors {
                            right: parent.right
                        }

                        StyledText {
                            id: messageText

                            text: delegateRoot.text
                            textFormat: Text.PlainText
                            color: Colours.palette.m3onPrimaryContainer
                            wrapMode: Text.Wrap
                            font: Tokens.font.body.medium

                            anchors {
                                fill: parent
                                margins: Tokens.padding.medium
                            }
                        }
                    }

                    // Assistant Message Section (Markdown content + ChangedFilesCard + Metadata toolbar)
                    ColumnLayout {
                        id: assistantCol

                        visible: !delegateRoot.isActivity && !delegateRoot.isThinking && !delegateRoot.isSubagent && !delegateRoot.isTool && !delegateRoot.isTask && !delegateRoot.isUser && delegateRoot.text.length > 0
                        width: delegateRoot.width
                        spacing: Tokens.spacing.small

                        StyledText {
                            text: delegateRoot.text
                            textFormat: Text.MarkdownText
                            color: Colours.palette.m3onSurface
                            wrapMode: Text.Wrap
                            font: Tokens.font.body.medium
                            Layout.fillWidth: true
                        }

                        ChangedFilesCard {
                            id: changedFilesCard

                            visible: delegateRoot.filesChangedCount > 0
                            fileCount: delegateRoot.filesChangedCount
                            diffAdd: delegateRoot.diffAddTotal
                            diffDel: delegateRoot.diffDelTotal
                            Layout.fillWidth: true
                            onReviewClicked: {
                                diffViewerItem.visible = !diffViewerItem.visible;
                            }
                        }

                        DiffViewer {
                            id: diffViewerItem

                            visible: false
                            diffText: delegateRoot.diff
                            fileLabel: delegateRoot.filesChangedCount + (delegateRoot.filesChangedCount === 1 ? " file changed" : " files changed")
                            Layout.fillWidth: true
                        }

                        RowLayout {
                            spacing: Tokens.spacing.small
                            Layout.fillWidth: true
                            Layout.topMargin: Tokens.spacing.extraSmall

                            // Running background tasks indicator (left)
                            Item {
                                id: runningTaskIndicator

                                visible: delegateRoot.runningTasks && delegateRoot.runningTasks.length > 0
                                implicitWidth: runningTaskRow.implicitWidth
                                implicitHeight: runningTaskRow.implicitHeight

                                // Floating Popover Card
                                StyledRect {
                                    id: taskPopoverCard

                                    visible: runningTaskMouse.containsMouse || runningTaskMouse.pinned
                                    anchors.bottom: parent.top
                                    anchors.bottomMargin: Tokens.spacing.small
                                    anchors.left: parent.left
                                    width: Math.max(240, popoverCol.implicitWidth + Tokens.padding.medium * 2)
                                    implicitHeight: popoverCol.implicitHeight + Tokens.padding.medium * 2
                                    radius: Tokens.rounding.medium
                                    color: Colours.palette.m3surfaceContainerHigh
                                    border.width: 1
                                    border.color: Colours.palette.m3outlineVariant
                                    z: 100

                                    ColumnLayout {
                                        id: popoverCol

                                        anchors.fill: parent
                                        anchors.margins: Tokens.padding.medium
                                        spacing: Tokens.spacing.small

                                        StyledText {
                                            text: "Background Tasks"
                                            font: Tokens.font.label.small
                                            color: Colours.palette.m3onSurfaceVariant
                                        }

                                        Repeater {
                                            model: delegateRoot.runningTasks

                                            delegate: RowLayout {
                                                id: taskRowDelegate

                                                required property var modelData

                                                spacing: Tokens.spacing.small
                                                Layout.fillWidth: true

                                                StyledText {
                                                    text: ">_"
                                                    font: Tokens.font.body.small
                                                    color: Colours.palette.m3outline
                                                }

                                                StyledText {
                                                    text: taskRowDelegate.modelData.summary ? taskRowDelegate.modelData.summary : taskRowDelegate.modelData.task_id
                                                    font: Tokens.font.body.small
                                                    color: Colours.palette.m3onSurface
                                                    elide: Text.ElideRight
                                                    Layout.fillWidth: true
                                                }
                                            }
                                        }
                                    }
                                }

                                RowLayout {
                                    id: runningTaskRow

                                    spacing: Tokens.spacing.extraSmall

                                    StyledText {
                                        text: {
                                            const count = delegateRoot.runningTasks ? delegateRoot.runningTasks.length : 0;
                                            return count + (count === 1 ? " task running" : " tasks running");
                                        }
                                        font: Tokens.font.label.small
                                        color: runningTaskMouse.containsMouse ? Colours.palette.m3onSurface : Colours.palette.m3onSurfaceVariant
                                    }
                                }

                                MouseArea {
                                    id: runningTaskMouse

                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    property bool pinned: false
                                    onClicked: {
                                        pinned = !pinned;
                                    }
                                }
                            }

                            Item {
                                Layout.fillWidth: true
                            }

                            // Dynamic relative timestamp (right)
                            StyledText {
                                text: {
                                    if (delegateRoot.timestampEpoch > 0) {
                                        return root.formatTimeAgo(delegateRoot.timestampEpoch);
                                    }
                                    return delegateRoot.timestampStr ? delegateRoot.timestampStr : "just now";
                                }
                                font: Tokens.font.label.small
                                color: Colours.palette.m3onSurfaceVariant
                            }

                            StyledRect {
                                id: copyBtnRect
                                implicitWidth: 28
                                implicitHeight: 28
                                radius: 14
                                color: copyMouse.containsMouse ? Colours.palette.m3surfaceContainerHigh : "transparent"

                                MaterialIcon {
                                    anchors.centerIn: parent
                                    text: copyMouse.copied ? "check" : "content_copy"
                                    color: Colours.palette.m3onSurfaceVariant
                                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                                }

                                MouseArea {
                                    id: copyMouse

                                    property bool copied: false
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        Quickshell.clipboardText = delegateRoot.text;
                                        copied = true;
                                        copyTimer.restart();
                                    }
                                }

                                Timer {
                                    id: copyTimer

                                    interval: 2000
                                    onTriggered: copyMouse.copied = false
                                }
                            }

                            MaterialIcon {
                                text: "thumb_up"
                                color: Colours.palette.m3onSurfaceVariant
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }

                            MaterialIcon {
                                text: "thumb_down"
                                color: Colours.palette.m3onSurfaceVariant
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }
                        }
                    }

                    ToolCard {
                        id: toolCard

                        visible: delegateRoot.isTool
                        width: delegateRoot.width
                        toolCallId: delegateRoot.toolCallId
                        toolName: delegateRoot.toolName
                        toolArgs: delegateRoot.toolArgs
                        requiresApproval: delegateRoot.requiresApproval
                        status: delegateRoot.status
                        diffText: delegateRoot.diff

                        onApprovalDecided: function(id, approved) {
                            root.toolApprovalRequested(id, approved);
                        }
                    }

                    SubagentCard {
                        id: subagentCard

                        visible: delegateRoot.isSubagent
                        width: delegateRoot.width
                        role: delegateRoot.subagentRole
                        status: delegateRoot.status
                        summary: delegateRoot.text
                    }

                    ActivityGroup {
                        id: activityGroup

                        visible: delegateRoot.isActivity
                        width: delegateRoot.width
                        headerText: delegateRoot.text
                        status: delegateRoot.status
                        activitySteps: delegateRoot.activitySteps
                    }

                    ThinkingRow {
                        id: thinkingRow

                        visible: delegateRoot.isThinking
                        width: delegateRoot.width
                        thinkingText: delegateRoot.text
                    }

                    StyledRect {
                        id: taskPill

                        visible: delegateRoot.isTask
                        implicitHeight: 28
                        implicitWidth: taskRow.implicitWidth + Tokens.padding.medium * 2
                        radius: Tokens.rounding.full
                        color: Colours.palette.m3surfaceContainerHigh
                        border.color: Colours.palette.m3outlineVariant
                        border.width: 1

                        anchors {
                            left: parent.left
                        }

                        RowLayout {
                            id: taskRow

                            anchors.centerIn: parent
                            spacing: Tokens.spacing.extraSmall

                            MaterialIcon {
                                text: "task_alt"
                                color: Colours.palette.m3primary
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }

                            StyledText {
                                text: delegateRoot.text.length > 0 ? delegateRoot.text : "Task completed"
                                font: Tokens.font.label.small
                                color: Colours.palette.m3onSurface
                            }
                        }
                    }
                }
            }
        }

        // Unified Input Card
        StyledRect {
            id: inputCard

            Layout.fillWidth: true
            implicitHeight: inputCardCol.implicitHeight + Tokens.padding.medium * 2
            radius: Tokens.rounding.extraLarge
            color: Colours.palette.m3surfaceContainer
            border.color: Colours.palette.m3outlineVariant
            border.width: 1

            FileMentionPopup {
                id: mentionPopup

                z: 100
                width: Math.min(360, root.width)
                visible: Boolean(mentionPopup.matches && mentionPopup.matches.length > 0 && root.mentionQueryActive)
                anchors {
                    bottom: parent.top
                    bottomMargin: Tokens.spacing.small
                    left: parent.left
                }

                onFileSelected: function(path) {
                    root.insertMention(path);
                }
                onDismissed: {
                    root.mentionQueryActive = false;
                }
            }

            ContextMenuPopup {
                id: contextPopup

                z: 100
                anchors {
                    bottom: parent.top
                    bottomMargin: Tokens.spacing.small
                    left: parent.left
                    leftMargin: Tokens.padding.medium
                }

                onFilesRequested: function() {
                    root.filesRequested();
                }
                onFolderRequested: function() {
                    root.folderRequested();
                }
                onMentionsRequested: function() {
                    inputField.text = inputField.text + "@";
                    inputField.cursorPosition = inputField.text.length;
                    root.checkMention();
                    root.focusInput();
                }
            }

            ModelSelectorPopup {
                id: modelPopup

                z: 100
                currentPlatform: root.currentPlatform
                currentModel: root.currentModel
                currentThinkingLevel: root.currentThinkingLevel
                anchors {
                    bottom: parent.top
                    bottomMargin: Tokens.spacing.small
                    left: parent.left
                    leftMargin: Tokens.padding.medium + 36
                }

                onModelSelected: function(model, thinking) {
                    root.currentModel = model;
                    root.currentThinkingLevel = thinking;
                    root.modelSelected(model, thinking);
                    root.focusInput();
                }
            }

            ModeSelectorPopup {
                id: modePopup

                z: 100
                currentMode: root.currentMode
                anchors {
                    bottom: parent.top
                    bottomMargin: Tokens.spacing.small
                    right: parent.right
                    rightMargin: Tokens.padding.medium + 40
                }

                onModeSelected: function(mode) {
                    root.currentMode = mode;
                    root.modeSelected(mode);
                    root.focusInput();
                }
            }

            // Back to Bottom Floating Button
            StyledRect {
                id: backToBottomButton

                z: 85
                visible: !messageListView.atYEnd && messageListView.count > 0
                opacity: visible ? 1.0 : 0.0
                implicitWidth: 36
                implicitHeight: 36
                radius: 18
                color: bottomBtnMouse.containsMouse ? Colours.palette.m3surfaceContainerHighest : Colours.palette.m3surfaceContainerHigh
                border.color: Colours.palette.m3outlineVariant
                border.width: 1

                anchors {
                    horizontalCenter: parent.horizontalCenter
                    bottom: parent.top
                    bottomMargin: Tokens.spacing.medium
                }

                Behavior on opacity {
                    NumberAnimation { duration: 150 }
                }

                MaterialIcon {
                    anchors.centerIn: parent
                    text: "arrow_downward"
                    color: Colours.palette.m3onSurface
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }

                MouseArea {
                    id: bottomBtnMouse

                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        messageListView.positionViewAtEnd();
                    }
                }
            }

            ColumnLayout {
                id: inputCardCol

                spacing: Tokens.spacing.small
                anchors {
                    left: parent.left
                    right: parent.right
                    top: parent.top
                    margins: Tokens.padding.medium
                }

                // Attachment chips (wrapping flow)
                Flow {
                    id: attachmentBar

                    visible: root.attachments.length > 0
                    spacing: Tokens.spacing.small
                    Layout.fillWidth: true

                    Repeater {
                        id: chipRepeater

                        model: root.attachments

                        delegate: StyledRect {
                            id: chipRect

                            required property string modelData
                            required property int index

                            implicitHeight: 28
                            implicitWidth: chipRow.implicitWidth + Tokens.padding.medium
                            radius: Tokens.rounding.full
                            color: Colours.palette.m3secondaryContainer

                            RowLayout {
                                id: chipRow

                                spacing: Tokens.spacing.extraSmall
                                anchors.centerIn: parent

                                MaterialIcon {
                                    text: "attachment"
                                    color: Colours.palette.m3onSecondaryContainer
                                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                                }

                                StyledText {
                                    text: {
                                        const clean = chipRect.modelData.replace(/\/+$/, "");
                                        return clean.substring(clean.lastIndexOf("/") + 1) || chipRect.modelData;
                                    }
                                    color: Colours.palette.m3onSecondaryContainer
                                    font: Tokens.font.label.small
                                    elide: Text.ElideMiddle
                                    Layout.maximumWidth: 140
                                }

                                MaterialIcon {
                                    text: "close"
                                    color: Colours.palette.m3onSecondaryContainer
                                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Bold).build()

                                    StateLayer {
                                        anchors.fill: parent
                                        radius: Tokens.rounding.full
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.removeAttachment(chipRect.index)
                                    }
                                }
                            }
                        }
                    }
                }

                // Text Input area (multiline auto-expanding)
                Item {
                    implicitHeight: Math.min(120, Math.max(28, inputField.implicitHeight))
                    Layout.fillWidth: true

                    Flickable {
                        id: inputFlickable

                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        contentWidth: width
                        contentHeight: inputField.implicitHeight
                        anchors {
                            fill: parent
                            leftMargin: Tokens.padding.small
                            rightMargin: Tokens.padding.small
                        }

                        TextEdit {
                            id: inputField

                            width: inputFlickable.width
                            wrapMode: TextEdit.Wrap
                            color: Colours.palette.m3onSurface
                            font: Tokens.font.body.medium
                            selectByMouse: true

                            onTextChanged: {
                                root.checkMention();
                            }

                            onCursorRectangleChanged: {
                                inputFlickable.contentY = Math.max(0, inputField.cursorRectangle.y + inputField.cursorRectangle.height - inputFlickable.height);
                            }

                            Keys.onPressed: function(event) {
                                if (event.key === Qt.Key_Escape) {
                                    if (contextPopup.isOpen || modelPopup.isOpen || modePopup.isOpen) {
                                        root.closeAllPopups();
                                        event.accepted = true;
                                        return;
                                    }
                                    if (mentionPopup.visible) {
                                        root.mentionQueryActive = false;
                                        event.accepted = true;
                                        return;
                                    }
                                }

                                if (mentionPopup.visible) {
                                    if (event.key === Qt.Key_Down) {
                                        mentionPopup.selectNext();
                                        event.accepted = true;
                                        return;
                                    }
                                    if (event.key === Qt.Key_Up) {
                                        mentionPopup.selectPrevious();
                                        event.accepted = true;
                                        return;
                                    }
                                    if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !(event.modifiers & Qt.ShiftModifier)) {
                                        if (mentionPopup.matches && mentionPopup.matches.length > 0) {
                                            mentionPopup.triggerSelection();
                                            event.accepted = true;
                                            return;
                                        }
                                    }
                                }

                                if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !(event.modifiers & Qt.ShiftModifier)) {
                                    root.submitPrompt();
                                    event.accepted = true;
                                    return;
                                }
                            }

                            StyledText {
                                anchors.fill: parent
                                text: root.isConnected ? "Ask anything, @ to mention, / for actions" : "Connecting to daemon..."
                                color: Colours.palette.m3onSurfaceVariant
                                font: parent.font
                                visible: !inputField.text
                            }
                        }
                    }
                }

                // Bottom Controls Row
                RowLayout {
                    spacing: Tokens.spacing.small
                    Layout.fillWidth: true

                    // "+" Add Context button
                    StyledRect {
                        id: addContextBtn

                        implicitWidth: 28
                        implicitHeight: 28
                        radius: Tokens.rounding.full
                        color: contextPopup.isOpen ? Colours.palette.m3surfaceContainerHighest : "transparent"
                        Accessible.role: Accessible.Button
                        Accessible.name: "Add Context"

                        MaterialIcon {
                            anchors.centerIn: parent
                            text: "add"
                            color: Colours.palette.m3onSurfaceVariant
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }

                        StateLayer {
                            anchors.fill: parent
                            radius: Tokens.rounding.full
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                modelPopup.close();
                                modePopup.close();
                                contextPopup.toggle();
                            }
                        }
                    }

                    // Model Selector Button
                    StyledRect {
                        id: modelBtn

                        implicitHeight: 28
                        implicitWidth: modelRow.implicitWidth + Tokens.padding.small * 2
                        radius: Tokens.rounding.full
                        color: modelPopup.isOpen ? Colours.palette.m3surfaceContainerHighest : "transparent"
                        Accessible.role: Accessible.Button
                        Accessible.name: "Select Model"

                        RowLayout {
                            id: modelRow

                            spacing: Tokens.spacing.extraSmall
                            anchors.centerIn: parent

                            MaterialIcon {
                                text: root.currentPlatform === "claude" ? "terminal"
                                    : root.currentPlatform === "direct" ? "api"
                                    : "smart_toy"
                                color: Colours.palette.m3onSurfaceVariant
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }

                            StyledText {
                                text: root.currentPlatform === "claude"
                                    ? root.currentModel
                                    : (root.currentModel + (root.currentThinkingLevel.length > 0 ? " " + root.currentThinkingLevel : ""))
                                font: Tokens.font.label.small
                                color: Colours.palette.m3onSurfaceVariant
                            }

                            MaterialIcon {
                                text: "expand_less"
                                color: Colours.palette.m3outline
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }
                        }

                        StateLayer {
                            anchors.fill: parent
                            radius: Tokens.rounding.full
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                contextPopup.close();
                                modePopup.close();
                                modelPopup.toggle();
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    // Mode Selector Button
                    StyledRect {
                        id: modeBtn

                        implicitHeight: 28
                        implicitWidth: modeRow.implicitWidth + Tokens.padding.small * 2
                        radius: Tokens.rounding.full
                        color: modePopup.isOpen ? Colours.palette.m3surfaceContainerHighest : "transparent"
                        Accessible.role: Accessible.Button
                        Accessible.name: "Select Execution Mode"

                        RowLayout {
                            id: modeRow

                            spacing: Tokens.spacing.extraSmall
                            anchors.centerIn: parent

                            MaterialIcon {
                                text: root.currentMode === "yolo" ? "bolt"
                                    : root.currentMode === "plan" ? "edit_note"
                                    : "shield"
                                color: root.currentMode === "yolo" ? Colours.palette.m3error
                                     : root.currentMode === "plan" ? Colours.palette.m3tertiary
                                     : Colours.palette.m3primary
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }

                            StyledText {
                                text: root.currentMode === "yolo" ? "YOLO"
                                    : root.currentMode === "plan" ? "Plan"
                                    : "Safe"
                                font: Tokens.font.label.small
                                color: Colours.palette.m3onSurface
                            }

                            MaterialIcon {
                                text: "expand_less"
                                color: Colours.palette.m3outline
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }
                        }

                        StateLayer {
                            anchors.fill: parent
                            radius: Tokens.rounding.full
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                contextPopup.close();
                                modelPopup.close();
                                modePopup.toggle();
                            }
                        }
                    }

                    // Circular Send Button
                    StyledRect {
                        id: sendButton

                        readonly property bool canSend: root.isConnected && (inputField.text.trim().length > 0 || root.attachments.length > 0)

                        implicitWidth: 32
                        implicitHeight: 32
                        radius: Tokens.rounding.full
                        color: canSend ? Colours.palette.m3primary : Colours.palette.m3surfaceContainerHighest
                        Accessible.role: Accessible.Button
                        Accessible.name: "Send Message"

                        MaterialIcon {
                            anchors.centerIn: parent
                            text: "arrow_forward"
                            color: sendButton.canSend ? Colours.palette.m3onPrimary : Colours.palette.m3onSurfaceVariant
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Bold).build()
                        }

                        StateLayer {
                            anchors.fill: parent
                            radius: Tokens.rounding.full
                            cursorShape: sendButton.canSend ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: root.submitPrompt()
                        }
                    }
                }
            }
        }
    }
}
